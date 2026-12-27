//! The video engine: libmpv renders each frame into an OpenGL texture that
//! the UI then draws like any other image. No separate player window.

use glow::HasContext as _;
use libmpv2::{Mpv, MpvInitializer};
use libmpv2_sys as sys;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub type GlLoader<'a> = &'a dyn Fn(&CStr) -> *const c_void;

thread_local! {
    /// The window's OpenGL function loader, available only while mpv's render
    /// context is being created (mpv resolves all GL functions at that point).
    static GL_LOADER: Cell<Option<GlLoader<'static>>> = const { Cell::new(None) };
}

unsafe extern "C" fn get_proc_address(_: *mut c_void, name: *const c_char) -> *mut c_void {
    let name = unsafe { CStr::from_ptr(name) };
    GL_LOADER.with(|l| match l.get() {
        Some(load) => load(name) as *mut c_void,
        None => std::ptr::null_mut(),
    })
}

unsafe extern "C" fn on_update(callback: *mut c_void) {
    let callback = unsafe { &*(callback as *const Box<dyn Fn() + Send + Sync>) };
    callback();
}

fn param<T>(type_: sys::mpv_render_param_type, data: *mut T) -> sys::mpv_render_param {
    sys::mpv_render_param { type_, data: data as *mut c_void }
}

fn end() -> sys::mpv_render_param {
    sys::mpv_render_param { type_: 0, data: std::ptr::null_mut() }
}

/// The movie being fetched from friends, if the player is reading one.
static FETCHING: std::sync::Mutex<Option<Arc<crate::fetch::Download>>> = std::sync::Mutex::new(None);

/// One open read of the fetched movie by mpv.
struct Reader {
    download: Arc<crate::fetch::Download>,
    position: std::sync::atomic::AtomicU64,
    cancel: AtomicBool,
}

// mpv reads a "lamma://" address through these functions instead of from a
// plain file, so a read can wait for bytes that are still on their way.
unsafe extern "C" fn stream_open(_: *mut c_void, _: *mut c_char, info: *mut sys::mpv_stream_cb_info) -> c_int {
    let Some(download) = FETCHING.lock().unwrap().clone() else {
        return sys::mpv_error_MPV_ERROR_LOADING_FAILED;
    };
    let reader = Box::new(Reader { download, position: 0.into(), cancel: AtomicBool::new(false) });
    unsafe {
        (*info).cookie = Box::into_raw(reader) as *mut c_void;
        (*info).read_fn = Some(stream_read);
        (*info).seek_fn = Some(stream_seek);
        (*info).size_fn = Some(stream_size);
        (*info).close_fn = Some(stream_close);
        (*info).cancel_fn = Some(stream_cancel);
    }
    0
}

unsafe extern "C" fn stream_read(cookie: *mut c_void, buffer: *mut c_char, bytes: u64) -> i64 {
    let reader = unsafe { &*(cookie as *const Reader) };
    let buffer = unsafe { std::slice::from_raw_parts_mut(buffer as *mut u8, bytes as usize) };
    let position = reader.position.load(Ordering::Acquire);
    let read = reader.download.read_at(position, buffer, &reader.cancel);
    if read > 0 {
        reader.position.store(position + read as u64, Ordering::Release);
    }
    read
}

unsafe extern "C" fn stream_seek(cookie: *mut c_void, offset: i64) -> i64 {
    let reader = unsafe { &*(cookie as *const Reader) };
    reader.position.store(offset.max(0) as u64, Ordering::Release);
    offset
}

unsafe extern "C" fn stream_size(cookie: *mut c_void) -> i64 {
    unsafe { &*(cookie as *const Reader) }.download.size as i64
}

unsafe extern "C" fn stream_close(cookie: *mut c_void) {
    drop(unsafe { Box::from_raw(cookie as *mut Reader) });
}

unsafe extern "C" fn stream_cancel(cookie: *mut c_void) {
    let reader = unsafe { &*(cookie as *const Reader) };
    reader.cancel.store(true, Ordering::Release);
    reader.download.wake();
}

/// A film between two drawing surfaces: see [`Player::detach`].
pub struct Detached {
    mpv: &'static Mpv,
    /// The picture's track, if the film had one.
    picture: Option<String>,
}

pub struct Player {
    pub mpv: &'static Mpv,
    /// mpv's render context. We talk to mpv's C API directly here: the Rust
    /// wrapper's render call leaves the framebuffer's pixel format unset, which
    /// made mpv guess a wrong colour depth and distort the picture.
    render: *mut sys::mpv_render_context,
    gl: Arc<glow::Context>,
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    pub texture_id: egui::TextureId,
    size: [i32; 2],
    frame_ready: Arc<AtomicBool>,
    /// Questions asked of mpv since [`Player::take_asked`], and the time they took.
    asked: Cell<(u32, Duration)>,
    /// Answers that hardly ever change, kept for a moment: see [`Player::recent_f64`].
    kept: RefCell<HashMap<&'static str, (Instant, Kept)>>,
    /// When the open film was opened: its answers are still settling for a while after that.
    opened: Cell<Instant>,
}

#[derive(Clone)]
enum Kept {
    Number(f64),
    Words(String),
}

/// How long an answer that hardly ever changes is good for.
const KEEP: Duration = Duration::from_millis(500);
/// A film that was just opened is asked about afresh every time.
const SETTLING: Duration = Duration::from_secs(4);

/// How Lamma sets mpv up: its own settings, then any extra ones (`LAMMA_MPV`, for
/// troubleshooting and for the phone's fonts), and last of all the guard, so that nothing
/// set before it can undo it.
fn set_up(init: &MpvInitializer, extra: Option<&str>) -> libmpv2::Result<()> {
    init.set_property("vo", "libmpv")?;
    // Hardware decoding, with frames copied back to normal memory.
    init.set_property("hwdec", "auto-copy-safe")?;
    init.set_property("keep-open", "yes")?;
    init.set_property("osc", "no")?;
    init.set_property("input-default-bindings", "no")?;
    init.set_property("video-timing-offset", "0")?;
    // Extra mpv options: LAMMA_MPV="name=value,name=value"
    for (name, value) in extra.unwrap_or_default().split(',').filter_map(|kv| kv.split_once('=')) {
        init.set_property(name.trim(), value.trim())?;
    }
    only_the_film(init)
}

/// The player plays the one film it is given, and nothing else. A film can be written so
/// that it names other things to open (a list of files or web addresses, parts kept in
/// other files); mpv follows none of that here. If mpv cannot promise it, Lamma has no player.
fn only_the_film(init: &MpvInitializer) -> libmpv2::Result<()> {
    // Follow nothing written inside a file.
    init.set_property("access-references", "no")?;
    // And reach for nothing over the network because a file says so: the part of mpv that
    // reads film files may open files, and no kind of network connection.
    init.set_property("demuxer-lavf-o", "protocol_whitelist=file")?;
    // Hand no address to a download helper on this computer, and run no script from the
    // folders of an mpv that may be installed here.
    init.set_property("ytdl", "no")?;
    init.set_property("load-scripts", "no")?;
    // The rest is off already in an mpv that lives inside an app; say so all the same. These
    // and mpv's own helpers (its menus and statistics, never shown in Lamma) have names
    // that differ between versions of mpv: one that this mpv does not know is skipped.
    for (name, value) in [("config", "no"), ("resume-playback", "no"), ("input-ipc-server", "")] {
        let _ = init.set_property(name, value);
    }
    for helper in ["load-stats-overlay", "load-osd-console", "load-console", "load-auto-profiles", "load-select", "load-positioning", "load-commands", "load-context-menu"] {
        let _ = init.set_property(helper, "no");
    }
    Ok(())
}

impl Player {
    /// `loader` finds OpenGL's functions by name; `ctx` is asked to draw again for each new frame.
    pub fn new(gl: Arc<glow::Context>, loader: GlLoader<'_>, ctx: egui::Context, frame_tex: &mut dyn FnMut(glow::Texture) -> egui::TextureId) -> Result<Self, String> {
        let extra = std::env::var("LAMMA_MPV").ok();
        let mpv = Mpv::with_initializer(|init| set_up(&init, extra.as_deref())).map_err(|e| format!("could not start mpv: {e}"))?;
        // The render context borrows mpv; both live for the whole app.
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));
        unsafe { sys::mpv_stream_cb_add_ro(mpv.ctx.as_ptr(), c"lamma".as_ptr(), std::ptr::null_mut(), Some(stream_open)) };
        Self::on_surface(mpv, gl, loader, ctx, frame_tex)
    }

    /// Let go of a drawing surface that is gone, keeping mpv with its film, place and tracks.
    /// Android may throw a window's surface away; Mac and Windows never do. Call this with the
    /// new surface current and before anything is made on it: mpv tidies up by number, and the
    /// new surface hands out the same numbers again.
    pub fn detach(self) -> Detached {
        // mpv drops the picture's track along with the surface, so note which one it was.
        let picture = self.get_string("vid").filter(|track| track != "no");
        unsafe {
            sys::mpv_render_context_set_update_callback(self.render, None, std::ptr::null_mut());
            sys::mpv_render_context_free(self.render);
        }
        Detached { mpv: self.mpv, picture }
    }

    /// Go on showing a [`Player::detach`]ed film, on a new surface.
    pub fn reattach(film: Detached, gl: Arc<glow::Context>, loader: GlLoader<'_>, ctx: egui::Context, frame_tex: &mut dyn FnMut(glow::Texture) -> egui::TextureId) -> Result<Self, String> {
        let player = Self::on_surface(film.mpv, gl, loader, ctx, frame_tex)?;
        if let Some(track) = film.picture {
            let _ = player.mpv.set_property("vid", track.as_str());
        }
        Ok(player)
    }

    /// Everything that belongs to one drawing surface.
    fn on_surface(mpv: &'static Mpv, gl: Arc<glow::Context>, loader: GlLoader<'_>, ctx: egui::Context, frame_tex: &mut dyn FnMut(glow::Texture) -> egui::TextureId) -> Result<Self, String> {
        // SAFETY: the loader reference is only used inside create_render_context
        // below and cleared right after, while the caller still holds it.
        let loader: GlLoader<'static> = unsafe { std::mem::transmute(loader) };
        GL_LOADER.with(|l| l.set(Some(loader)));
        let mut init = sys::mpv_opengl_init_params {
            get_proc_address: Some(get_proc_address),
            get_proc_address_ctx: std::ptr::null_mut(),
        };
        let mut params = [
            param(sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE, sys::MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut u8),
            param(sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, &mut init),
            end(),
        ];
        let mut render = std::ptr::null_mut();
        let status = unsafe { sys::mpv_render_context_create(&mut render, mpv.ctx.as_ptr(), params.as_mut_ptr()) };
        GL_LOADER.with(|l| l.set(None));
        if status < 0 || render.is_null() {
            return Err(format!("could not attach mpv to the window (mpv error {status})"));
        }

        let frame_ready = Arc::new(AtomicBool::new(true));
        let flag = frame_ready.clone();
        let callback: Box<dyn Fn() + Send + Sync> = Box::new(move || {
            flag.store(true, Ordering::Release);
            // "In a moment" rather than "now": egui answers "now" with two window frames, and
            // the second one would only show the same film frame again.
            ctx.request_repaint_after(Duration::from_micros(1));
        });
        // Lives as long as the app, like the render context itself.
        let callback = Box::into_raw(Box::new(callback));
        unsafe { sys::mpv_render_context_set_update_callback(render, Some(on_update), callback as *mut c_void) };

        let (fbo, texture) = unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            let fbo = gl.create_framebuffer()?;
            (fbo, texture)
        };
        let texture_id = frame_tex(texture);

        let mut player = Self { mpv, render, gl, fbo, texture, texture_id, size: [0, 0], frame_ready, asked: Cell::new((0, Duration::ZERO)), kept: RefCell::default(), opened: Cell::new(Instant::now()) };
        player.resize([16, 16]);
        Ok(player)
    }

    fn resize(&mut self, size: [i32; 2]) {
        let gl = &self.gl;
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                // sRGB-tagged, because the UI's shader assumes its textures are:
                // with a plain RGBA8 texture it brightened the picture a second
                // time (grey-purple blacks, washed-out colours).
                glow::SRGB8_ALPHA8 as i32,
                size[0],
                size[1],
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.texture), 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.size = size;
    }

    /// Draw the current video frame into our texture, at `size` physical pixels.
    /// Call once per UI frame, before the UI is painted. True if the picture changed.
    pub fn render(&mut self, size: [i32; 2]) -> bool {
        let size = [size[0].max(16), size[1].max(16)];
        let resized = size != self.size;
        if resized {
            self.resize(size);
        }
        let mut new_frame = false;
        if self.frame_ready.swap(false, Ordering::AcqRel) {
            let flags = unsafe { sys::mpv_render_context_update(self.render) };
            new_frame = flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0;
        }
        if !(new_frame || resized) {
            return false;
        }
        // mpv expects a clean OpenGL state; the UI sets its own again before
        // it paints.
        unsafe {
            let gl = &self.gl;
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::FRAMEBUFFER_SRGB);
            gl.color_mask(true, true, true, true);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.use_program(None);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        let mut target = sys::mpv_opengl_fbo {
            fbo: self.fbo.0.get() as c_int,
            w: size[0],
            h: size[1],
            internal_format: glow::RGBA8 as c_int,
        };
        // No flip: row 0 of the texture is the top of the picture, which is
        // how the UI samples it.
        let mut flip: c_int = 0;
        let mut params = [
            param(sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO, &mut target),
            param(sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y, &mut flip),
            end(),
        ];
        unsafe {
            sys::mpv_render_context_render(self.render, params.as_mut_ptr());
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        true
    }

    pub fn load(&self, path: &str, play: bool) {
        self.opened.set(Instant::now());
        self.kept.borrow_mut().clear();
        *FETCHING.lock().unwrap() = None;
        let _ = self.mpv.set_property("cache", "auto");
        let _ = self.mpv.set_property("force-media-title", "");
        let _ = self.mpv.set_property("pause", !play);
        // mpv cannot open an address itself: it gets the open file, and closes it when done.
        #[cfg(unix)]
        if crate::media::is_address(path) {
            use std::os::fd::IntoRawFd;
            if let Ok(film) = crate::media::open_film(path) {
                let _ = self.mpv.command("loadfile", &[&format!("fdclose://{}", film.into_raw_fd()), "replace"]);
                return;
            }
        }
        let _ = self.mpv.command("loadfile", &[path, "replace"]);
    }

    /// Play a movie that is still being fetched from friends. mpv buffers
    /// ahead and waits by itself whenever playback catches up with what has
    /// arrived.
    pub fn load_fetching(&self, download: Arc<crate::fetch::Download>, play: bool) {
        self.opened.set(Instant::now());
        self.kept.borrow_mut().clear();
        let _ = self.mpv.set_property("force-media-title", download.name.as_str());
        *FETCHING.lock().unwrap() = Some(download);
        let _ = self.mpv.set_property("cache", "yes");
        // Everything that has arrived is on this disk already, so mpv needs only a little of
        // it in memory: some seconds ahead, and enough behind for a short step back. (Left to
        // itself it keeps 150 MB ahead and 50 MB behind.)
        let _ = self.mpv.set_property("demuxer-max-bytes", 32 * 1024 * 1024_i64);
        let _ = self.mpv.set_property("demuxer-max-back-bytes", 8 * 1024 * 1024_i64);
        let _ = self.mpv.set_property("pause", !play);
        let _ = self.mpv.command("loadfile", &["lamma://movie", "replace"]);
    }

    /// True while playback is stopped waiting for more of the movie to arrive.
    pub fn buffering(&self) -> bool {
        self.get_bool("paused-for-cache")
    }

    /// Ask mpv something, keeping count: every question waits for mpv's own thread.
    fn ask<T: libmpv2::GetData>(&self, name: &str) -> Option<T> {
        let started = Instant::now();
        let answer = self.mpv.get_property::<T>(name).ok();
        let (count, time) = self.asked.get();
        self.asked.set((count + 1, time + started.elapsed()));
        answer
    }

    /// How many questions were asked since the last call, and the time they took.
    pub fn take_asked(&self) -> (u32, Duration) {
        self.asked.replace((0, Duration::ZERO))
    }

    /// A number from the player. One that is not a number counts as not known.
    pub fn get_f64(&self, name: &str) -> Option<f64> {
        self.ask(name).filter(|n: &f64| n.is_finite())
    }

    fn recent<T: libmpv2::GetData>(&self, name: &'static str, pack: impl Fn(T) -> Kept) -> Option<Kept> {
        if let Some((at, answer)) = self.kept.borrow().get(name) {
            if at.elapsed() < KEEP && self.opened.get().elapsed() > SETTLING {
                return Some(answer.clone());
            }
        }
        let answer = self.ask::<T>(name).map(pack)?;
        self.kept.borrow_mut().insert(name, (Instant::now(), answer.clone()));
        Some(answer)
    }

    /// Like [`Player::get_f64`], for drawing things that hardly ever change (the film's length,
    /// its shape): the answer may be half a second old. A question waits for mpv's own thread,
    /// on the thread that draws. Never for the place in the film or for whether it is paused.
    pub fn recent_f64(&self, name: &'static str) -> Option<f64> {
        match self.recent::<f64>(name, Kept::Number)? {
            Kept::Number(n) => Some(n).filter(|n| n.is_finite()),
            Kept::Words(_) => None,
        }
    }

    /// Like [`Player::recent_f64`], for words (the title, the file).
    pub fn recent_string(&self, name: &'static str) -> Option<String> {
        match self.recent::<String>(name, Kept::Words)? {
            Kept::Words(words) => Some(words),
            Kept::Number(_) => None,
        }
    }

    pub fn get_i64(&self, name: &str) -> Option<i64> {
        self.ask(name)
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.ask(name).unwrap_or(false)
    }

    /// The subtitle tracks of the open video: (id, label, selected).
    pub fn sub_tracks(&self) -> Vec<(i64, String, bool)> {
        let count = self.get_i64("track-list/count").unwrap_or(0);
        let mut tracks = Vec::new();
        for n in 0..count {
            let field = |name: &str| self.get_string(&format!("track-list/{n}/{name}"));
            if field("type").as_deref() != Some("sub") {
                continue;
            }
            let Some(id) = self.get_i64(&format!("track-list/{n}/id")) else { continue };
            let lang = field("lang").map(|code| language(&code).map_or(code, str::to_string));
            let label = match (field("title"), lang) {
                (Some(title), Some(lang)) if title.eq_ignore_ascii_case(&lang) => lang,
                (Some(title), Some(lang)) => format!("{lang} · {title}"),
                (Some(one), None) | (None, Some(one)) => one,
                (None, None) => format!("Track {id}"),
            };
            let selected = self.get_bool(&format!("track-list/{n}/selected"));
            tracks.push((id, label, selected));
        }
        tracks
    }

    /// Add a subtitle file to the open video and switch to it.
    pub fn add_subtitle(&self, path: &str, title: &str) -> bool {
        self.mpv.command("sub-add", &[path, "select", title]).is_ok()
    }

    /// Show the subtitle track with this id, or none.
    pub fn select_subtitle(&self, id: Option<i64>) {
        let _ = match id {
            Some(id) => self.mpv.set_property("sid", id),
            None => self.mpv.set_property("sid", "no"),
        };
    }

    /// The film's own texture, for the frosted glass to blur.
    pub fn gl_texture(&self) -> glow::Texture {
        self.texture
    }

    /// The size the film was last drawn at, in pixels.
    pub fn size(&self) -> [i32; 2] {
        self.size
    }

    /// The audio tracks of the open video: (id, label, selected).
    pub fn audio_tracks(&self) -> Vec<(i64, String, bool)> {
        let count = self.get_i64("track-list/count").unwrap_or(0);
        let mut tracks = Vec::new();
        for n in 0..count {
            let field = |name: &str| self.get_string(&format!("track-list/{n}/{name}"));
            if field("type").as_deref() != Some("audio") {
                continue;
            }
            let Some(id) = self.get_i64(&format!("track-list/{n}/id")) else { continue };
            let channels = self.get_i64(&format!("track-list/{n}/demux-channel-count")).map(|c| match c {
                1 => "mono".to_string(),
                2 => "stereo".to_string(),
                6 => "5.1".to_string(),
                8 => "7.1".to_string(),
                c => format!("{c} ch"),
            });
            let lang = field("lang").map(|code| language(&code).map_or(code, str::to_string));
            let name = match (lang, field("title")) {
                (Some(lang), Some(title)) if !title.eq_ignore_ascii_case(&lang) => format!("{lang} · {title}"),
                (Some(lang), _) => lang,
                (None, Some(title)) => title,
                (None, None) => format!("Track {id}"),
            };
            let label = match channels {
                Some(c) => format!("{name} · {c}"),
                None => name,
            };
            let selected = self.get_bool(&format!("track-list/{n}/selected"));
            tracks.push((id, label, selected));
        }
        tracks
    }

    pub fn select_audio(&self, id: i64) {
        let _ = self.mpv.set_property("aid", id);
    }

    /// Raise the subtitles (0 = where the file puts them, 100 = top) so
    /// they clear the controls floating over the film.
    pub fn set_sub_lift(&self, percent: i64) {
        let _ = self.mpv.set_property("sub-pos", 100 - percent.clamp(0, 60));
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        self.ask(name)
    }

    pub fn seek_to(&self, seconds: f64) {
        let _ = self.mpv.command("seek", &[&seconds.to_string(), "absolute"]);
    }
}

/// The name of a language from the three-letter code a file gives it.
fn language(code: &str) -> Option<&'static str> {
    Some(match code.to_ascii_lowercase().as_str() {
        "eng" | "en" => "English",
        "ara" | "ar" => "Arabic",
        "fre" | "fra" | "fr" => "French",
        "spa" | "es" => "Spanish",
        "ger" | "deu" | "de" => "German",
        "ita" | "it" => "Italian",
        "por" | "pt" => "Portuguese",
        "rus" | "ru" => "Russian",
        "jpn" | "ja" => "Japanese",
        "kor" | "ko" => "Korean",
        "chi" | "zho" | "zh" => "Chinese",
        "tur" | "tr" => "Turkish",
        "may" | "msa" | "ms" => "Malay",
        "ind" | "id" => "Indonesian",
        "hin" | "hi" => "Hindi",
        "dut" | "nld" | "nl" => "Dutch",
        "pol" | "pl" => "Polish",
        "swe" | "sv" => "Swedish",
        "nor" | "nob" | "no" => "Norwegian",
        "dan" | "da" => "Danish",
        "fin" | "fi" => "Finnish",
        "gre" | "ell" | "el" => "Greek",
        "heb" | "he" => "Hebrew",
        "hun" | "hu" => "Hungarian",
        "cze" | "ces" | "cs" => "Czech",
        "rum" | "ron" | "ro" => "Romanian",
        "tha" | "th" => "Thai",
        "vie" | "vi" => "Vietnamese",
        "ukr" | "uk" => "Ukrainian",
        "per" | "fas" | "fa" => "Persian",
        "ben" | "bn" => "Bengali",
        "tam" | "ta" => "Tamil",
        "tel" | "te" => "Telugu",
        "kan" | "kn" => "Kannada",
        "mal" | "ml" => "Malayalam",
        "urd" | "ur" => "Urdu",
        "fil" | "tgl" => "Filipino",
        "cat" | "ca" => "Catalan",
        "baq" | "eus" => "Basque",
        "glg" | "gl" => "Galician",
        "hrv" | "hr" => "Croatian",
        "srp" | "sr" => "Serbian",
        "bul" | "bg" => "Bulgarian",
        "slo" | "slk" | "sk" => "Slovak",
        "slv" | "sl" => "Slovenian",
        "est" | "et" => "Estonian",
        "lav" | "lv" => "Latvian",
        "lit" | "lt" => "Lithuanian",
        "ice" | "isl" | "is" => "Icelandic",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use libmpv2::events::Event;

    /// mpv as `Player::new` sets it up, without a picture or sound.
    fn player() -> Mpv {
        let mpv = Mpv::with_initializer(|init| set_up(&init, Some("vo=null,ao=null"))).unwrap();
        unsafe { sys::mpv_stream_cb_add_ro(mpv.ctx.as_ptr(), c"lamma".as_ptr(), std::ptr::null_mut(), Some(stream_open)) };
        mpv
    }

    /// "Films" that are in fact lists of other things to open, each naming `address`; the
    /// last one asks the player to listen on `port` for a film sent over the network.
    fn lists(address: &str, port: u16) -> Vec<(&'static str, String)> {
        vec![
            ("a list", format!("#EXTM3U\n{address}\n")),
            ("a list that starts with one of the player's own sources", format!("#EXTM3U\nav://lavfi:testsrc=duration=2\n{address}\n")),
            ("a list, the other kind", format!("[playlist]\nFile1={address}\nNumberOfEntries=1\n")),
            ("a cutting list", format!("# mpv EDL v0\n{address}\n")),
            ("a list of stream parts", format!("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:10\n#EXT-X-MEDIA-SEQUENCE:0\n#EXTINF:10.0,\n{address}.ts\n#EXT-X-ENDLIST\n")),
            ("a list of files to join", format!("ffconcat version 1.0\nfile '{address}'\n")),
            ("a disc's track sheet", format!("FILE \"{address}\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n")),
            (
                "a list of stream parts, the other kind",
                format!("<?xml version=\"1.0\"?>\n<MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" profiles=\"urn:mpeg:dash:profile:isoff-on-demand:2011\" type=\"static\" mediaPresentationDuration=\"PT2S\"><Period><AdaptationSet mimeType=\"video/mp4\"><Representation id=\"1\" bandwidth=\"1000\"><BaseURL>{address}.mp4</BaseURL><SegmentBase indexRange=\"0-100\"/></Representation></AdaptationSet></Period></MPD>\n"),
            ),
            ("a note of a film sent over the network", format!("v=0\no=- 0 0 IN IP4 127.0.0.1\ns=film\nc=IN IP4 127.0.0.1\nt=0 0\nm=video {port} RTP/AVP 96\na=rtpmap:96 H264/90000\n")),
        ]
    }

    /// A port nothing on this computer listens on, outside the ones a computer hands out by itself.
    fn quiet_port() -> u16 {
        (0..200u16).map(|n| 21_000 + (std::process::id() as u16 % 5000) + n * 2).find(|port| std::net::UdpSocket::bind(("0.0.0.0", *port)).is_ok() && std::net::UdpSocket::bind(("0.0.0.0", *port + 1)).is_ok()).expect("a free port")
    }

    /// What the player did with a "film" beyond playing it.
    #[derive(Default, Debug, PartialEq)]
    struct Done {
        /// It visited the address written inside.
        visited: bool,
        /// It started to listen on the network.
        listening: bool,
        /// It opened something else.
        opened: Vec<String>,
    }

    /// Give something to the player and wait until it has made up its mind about it.
    fn open(mpv: &Mpv, given: &str, door: &std::net::TcpListener, port: u16) -> Done {
        let name = given.rsplit(['/', '\\']).next().unwrap_or(given);
        mpv.command("loadfile", &[given, "replace"]).unwrap();
        let (start, mut started, mut over, mut done) = (Instant::now(), false, None::<Instant>, Done::default());
        while start.elapsed() < Duration::from_secs(4) && !done.visited && !done.listening && over.is_none_or(|at| at.elapsed() < Duration::from_millis(300)) {
            match mpv.wait_event(0.05) {
                Some(Ok(Event::StartFile)) => started = true,
                // The end of this file. (One that ends with an error arrives here as an error.)
                Some(Ok(Event::EndFile(_))) | Some(Err(_)) if started => {
                    over.get_or_insert_with(Instant::now);
                }
                _ => {}
            }
            done.visited = door.accept().is_ok();
            done.listening = start.elapsed() > Duration::from_millis(200) && std::net::UdpSocket::bind(("0.0.0.0", port)).is_err_and(|e| e.kind() == std::io::ErrorKind::AddrInUse);
            if let Ok(path) = mpv.get_property::<String>("path") {
                if !path.ends_with(name) && !done.opened.contains(&path) {
                    done.opened.push(path);
                }
            }
        }
        done
    }

    /// A "film" that is in fact a list of other things to open: by all three ways a film
    /// reaches the player, it plays the one file it is given and follows nothing written
    /// inside it. No address is visited, no other file or source is opened, and the
    /// player does not start to listen on the network.
    #[test]
    fn a_film_that_is_a_list_opens_nothing_else() {
        let folder = std::env::temp_dir().join(format!("lamma-player-list-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // Something on this computer that notices a visit.
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        door.set_nonblocking(true).unwrap();
        let address = format!("http://127.0.0.1:{}/visit", door.local_addr().unwrap().port());
        let port = quiet_port();
        let mpv = player();
        let mut followed = Vec::new();
        for (n, (kind, list)) in lists(&address, port).into_iter().enumerate() {
            let film = folder.join(format!("Film {n}.mkv"));
            std::fs::write(&film, &list).unwrap();
            // 1. Opened from this computer's disk.
            let from_disk = open(&mpv, film.to_str().unwrap(), &door, port);
            // 2. Still arriving from a friend, read through Lamma's own door. (The fetch
            //    itself refuses a film that is text; here the player is on its own.)
            let download = crate::fetch::Download::create(&folder, &format!("Fetched {n}.mkv"), list.len() as u64, "ab12-cd34").unwrap();
            let mut file = std::fs::OpenOptions::new().write(true).open(&download.path).unwrap();
            std::io::Write::write_all(&mut file, list.as_bytes()).unwrap();
            download.arrived_unchecked(0);
            *FETCHING.lock().unwrap() = Some(download);
            let from_a_friend = open(&mpv, "lamma://movie", &door, port);
            *FETCHING.lock().unwrap() = None;
            // 3. Handed over as an open file, as a phone's picker does.
            #[cfg(unix)]
            let picked = {
                use std::os::fd::IntoRawFd;
                open(&mpv, &format!("fdclose://{}", std::fs::File::open(&film).unwrap().into_raw_fd()), &door, port)
            };
            #[cfg(not(unix))]
            let picked = Done::default();
            for (way, done) in [("from disk", from_disk), ("from a friend", from_a_friend), ("from the picker", picked)] {
                if done != Done::default() {
                    followed.push(format!("{kind}, {way}: {done:?}"));
                }
            }
        }
        drop(mpv);
        let _ = std::fs::remove_dir_all(&folder);
        assert!(followed.is_empty(), "the player did more than play the film it was given:\n{}", followed.join("\n"));
    }

    /// The guard does not stop a plain file from playing: here a second of silence.
    #[test]
    fn a_plain_file_still_plays() {
        let folder = std::env::temp_dir().join(format!("lamma-player-plain-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (rate, seconds) = (8000u32, 2u32);
        let mut sound = Vec::new();
        sound.extend_from_slice(b"RIFF");
        sound.extend_from_slice(&(36 + rate * seconds * 2).to_le_bytes());
        sound.extend_from_slice(b"WAVEfmt ");
        for field in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), rate.to_le_bytes().to_vec(), (rate * 2).to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
            sound.extend_from_slice(&field);
        }
        sound.extend_from_slice(b"data");
        sound.extend_from_slice(&(rate * seconds * 2).to_le_bytes());
        sound.resize(sound.len() + (rate * seconds * 2) as usize, 0);
        assert!(crate::media::can_be_a_film(&sound));
        let file = folder.join("Silence.wav");
        std::fs::write(&file, &sound).unwrap();

        let mpv = player();
        mpv.set_property("pause", true).unwrap();
        mpv.command("loadfile", &[file.to_str().unwrap(), "replace"]).unwrap();
        let start = Instant::now();
        let mut length = None;
        while start.elapsed() < Duration::from_secs(8) && length.is_none() {
            let _ = mpv.wait_event(0.05);
            length = mpv.get_property::<f64>("duration").ok();
        }
        drop(mpv);
        let _ = std::fs::remove_dir_all(&folder);
        assert!(length.is_some_and(|l| (l - 2.0).abs() < 0.1), "a plain file did not open: {length:?}");
    }
}
