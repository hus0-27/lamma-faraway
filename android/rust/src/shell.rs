//! Between Android and the app. Android owns the window, the touches, the keyboard and the
//! clock: it calls the functions here, and `ask` calls it back. The app itself lives on the
//! drawing thread; touches and typing come from Android's main thread and wait in `INPUT`,
//! so neither thread ever waits for the other's work.

use crate::app::{App, Ask, News};
use crate::behind::{Card, Outside, Press};
use crate::evening::Notice;
use crate::field::Typed;
use crate::room::Phone;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, ViewportId, pos2, vec2};
use glow::HasContext as _;
use crate::veil;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{JNIEnv, JavaVM};
use lamma_core::player::Player;
use lamma_core::tonight::words::MISSED;
use lamma_design::glass::GlassBlur;
use lamma_design::mobile::insets::Insets;
use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(level: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}
#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *mut c_void;
}
#[link(name = "avcodec")]
unsafe extern "C" {
    fn av_jni_set_java_vm(vm: *mut c_void, log: *mut c_void) -> c_int;
    fn av_jni_set_android_app_ctx(ctx: *mut c_void, log: *mut c_void) -> c_int;
}

/// A line in Android's log. Never anything private: no names, codes, messages or keys.
pub fn log(text: &str) {
    if let Ok(text) = CString::new(text.replace('\0', "")) {
        unsafe { __android_log_write(4, c"Lamma".as_ptr(), text.as_ptr()) };
    }
}

/// Set once, when the app's process starts.
struct Setup {
    vm: JavaVM,
    /// Java's `Native` class, found while its class loader is at hand.
    native: GlobalRef,
    _context: GlobalRef,
    files: PathBuf,
}
static SETUP: OnceLock<Setup> = OnceLock::new();

struct Input {
    /// Pixels.
    size: [u32; 2],
    /// Pixels per point.
    density: f32,
    /// Left, top, right, bottom and the keyboard, in pixels.
    edges: [f32; 5],
    reduced_motion: bool,
    events: Vec<Event>,
    typed: Vec<Typed>,
    back: bool,
    pasted: Option<String>,
    invite: Option<String>,
    film: Option<String>,
    shared: Option<String>,
    file: Option<String>,
    offered: Option<String>,
    outside: Outside,
    called: Option<String>,
}
static INPUT: Mutex<Input> = Mutex::new(Input { size: [1, 1], density: 1.0, edges: [0.0; 5], reduced_motion: false, events: Vec::new(), typed: Vec::new(), back: false, pasted: None, invite: None, film: None, shared: None, file: None, offered: None, outside: Outside { presses: Vec::new(), quiet: None, swiped: false, phone: None, evening: Vec::new() }, called: None });

/// Change what the next frame will see, and have it drawn.
fn input(change: impl FnOnce(&mut Input)) {
    change(&mut INPUT.lock().unwrap());
    wake();
}

/// The drawing thread's own things.
struct Stage {
    ctx: Context,
    gl: Arc<glow::Context>,
    painter: egui_glow::Painter,
    app: App,
    started: Instant,
    /// Counts drawing surfaces: a new one starts with no pictures on it.
    surfaces: usize,
    /// Changed pictures egui handed over while nothing was drawn. The next frame takes them along.
    missed: egui::TexturesDelta,
}
/// Android may make a new drawing thread; only one ever runs at a time.
struct OnDrawingThread(Stage);
unsafe impl Send for OnDrawingThread {}
static STAGE: Mutex<Option<OnDrawingThread>> = Mutex::new(None);

static WOKEN: AtomicBool = AtomicBool::new(false);
/// Nothing of Lamma is on the screen: no frames are drawn, `tick` keeps the room going.
static AWAY: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// This thread is inside `tick`, and whether something there asked for another look.
    static TICKING: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
}

/// Ask Android for a frame. Any thread may call this, as often as it likes.
fn wake() {
    // Our own wish during a tick is no news from outside: a look in a second will do.
    if TICKING.get() {
        AGAIN.set(true);
        return;
    }
    if WOKEN.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(setup) = SETUP.get() else { return };
    if let Ok(mut env) = setup.vm.attach_current_thread_permanently() {
        let class: &JClass = setup.native.as_obj().into();
        if env.call_static_method(class, "wake", "()V", &[]).is_err() {
            let _ = env.exception_clear();
        }
    }
}

fn ask(env: &mut JNIEnv, density: f32, ask: Ask) {
    let Some(setup) = SETUP.get() else { return };
    let (mut turn, mut how, mut words, mut hint, mut at) = (0, 0, String::new(), String::new(), Rect::ZERO);
    let what = match ask {
        Ask::Type { turn: t, rect, text, hint: h, writing } => {
            (turn, how, at, words, hint) = (t, writing.number(), rect, text, h);
            1
        }
        Ask::MoveTyping { rect } => {
            at = rect;
            2
        }
        Ask::StopTyping => 3,
        Ask::Back(holds) => {
            how = holds.into();
            4
        }
        Ask::PickFilm { folder } => {
            words = folder;
            5
        }
        Ask::Paste => 6,
        Ask::Copy(text) => {
            // An invite link is marked private (`MainActivity.copy`).
            how = i32::from(crate::join::holds_invite(&text));
            words = text;
            7
        }
        Ask::Share(text) => {
            words = text;
            8
        }
        Ask::PickFile => 10,
        Ask::Install(file) => {
            words = file.to_string_lossy().into_owned();
            16
        }
        Ask::Open(link) => {
            words = link;
            12
        }
        Ask::Awake(on) => {
            how = on.into();
            11
        }
        Ask::Full(on) => {
            how = on.into();
            13
        }
        Ask::Turn(way) => {
            how = way as i32;
            14
        }
        Ask::Hush(end) => {
            how = end as i32;
            15
        }
        // These reach Android without a window as well.
        Ask::Room(card) => return tell_room(env, setup, &card),
        Ask::RoomOver => return tell(env, setup, "roomOver", "()V", &[]),
        Ask::Phone => return tell(env, setup, "look", "()V", &[]),
        Ask::Evening(notice) => return tell_evening(env, setup, &notice),
        Ask::Say(say) => return tell_words(env, setup, "say", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V", &[&say.key, &say.title, &say.words], JValue::Bool(say.loud.into())),
        Ask::Alarm(alarm) => {
            let (from, title, words, at) = alarm.map_or_else(Default::default, |a| (a.from, a.title, a.words, a.at));
            return tell_words(env, setup, "alarm", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V", &[&from, &title, &words, MISSED], JValue::Long(at * 1000));
        }
        Ask::Reach(on) => return tell(env, setup, "reach", "(Z)V", &[JValue::Bool(on.into())]),
        Ask::Ring(ring) => {
            let made = (|| Ok::<_, jni::errors::Error>((env.new_string(&ring.from)?, env.new_string(&ring.title)?, env.new_string(&ring.words)?, env.new_string(&ring.missed)?)))();
            if let Ok((from, title, words, missed)) = made {
                tell(env, setup, "ring", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V", &[JValue::Object(&from), JValue::Object(&title), JValue::Object(&words), JValue::Object(&missed), JValue::Bool(ring.scene.into())]);
            }
            return;
        }
    };
    let px = |v: f32| JValue::Int((v * density).round() as i32);
    let class: &JClass = setup.native.as_obj().into();
    let sent = (|| {
        let (words, hint) = (env.new_string(words)?, env.new_string(hint)?);
        env.call_static_method(class, "ask", "(IIILjava/lang/String;Ljava/lang/String;IIII)V", &[JValue::Int(what), JValue::Int(turn), JValue::Int(how), JValue::Object(&words), JValue::Object(&hint), px(at.left()), px(at.top()), px(at.width()), px(at.height())])
    })();
    if let Err(error) = sent {
        log(&format!("Android did not take request {what}: {error}"));
        let _ = env.exception_clear();
    }
}

/// Call one of `Native`'s functions that need no window.
fn tell(env: &mut JNIEnv, setup: &Setup, name: &str, kind: &str, with: &[JValue]) {
    let class: &JClass = setup.native.as_obj().into();
    if env.call_static_method(class, name, kind, with).is_err() {
        log(&format!("Android did not take {name}"));
        let _ = env.exception_clear();
    }
}

/// [`tell`], with texts and one thing more.
fn tell_words(env: &mut JNIEnv, setup: &Setup, name: &str, kind: &str, texts: &[&str], last: JValue) {
    if let Ok(made) = texts.iter().map(|text| env.new_string(text)).collect::<Result<Vec<_>, _>>() {
        let with: Vec<JValue> = made.iter().map(|text| JValue::Object(text)).chain([last]).collect();
        tell(env, setup, name, kind, &with);
    }
}

/// What the notification of an evening's film says from now on: at most two buttons.
fn tell_evening(env: &mut JNIEnv, setup: &Setup, notice: &Notice) {
    let class: &JClass = setup.native.as_obj().into();
    let sent = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
        let (title, words) = (env.new_string(&notice.title)?, env.new_string(&notice.words)?);
        let button = |i: usize| notice.buttons.get(i).copied().unwrap_or_default();
        let (first, second) = (env.new_string(button(0).0)?, env.new_string(button(1).0)?);
        let part = notice.part.map_or(-1, i32::from);
        env.call_static_method(class, "evening", "(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;ILjava/lang/String;I)V", &[JValue::Object(&title), JValue::Object(&words), JValue::Int(part), JValue::Object(&first), JValue::Int(button(0).1), JValue::Object(&second), JValue::Int(button(1).1)])?;
        Ok(())
    });
    if sent.is_err() {
        log("Android did not take the evening's notification");
        let _ = env.exception_clear();
    }
}

/// What the room's notification says from now on.
fn tell_room(env: &mut JNIEnv, setup: &Setup, card: &Card) {
    let class: &JClass = setup.native.as_obj().into();
    let sent = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
        let poster = card.poster.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let (title, with, poster) = (env.new_string(&card.title)?, env.new_string(&card.with)?, env.new_string(poster)?);
        let ms = |s: f64| JValue::Long((s * 1000.0) as i64);
        env.call_static_method(class, "room", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZJJ)V", &[JValue::Object(&title), JValue::Object(&with), JValue::Object(&poster), JValue::Bool(card.on.into()), JValue::Bool(card.playing.into()), ms(card.at), ms(card.long)])?;
        Ok(())
    });
    if sent.is_err() {
        log("Android did not take the room's card");
        let _ = env.exception_clear();
    }
}

/// Lamma's own fonts as files: Android's text box and the subtitles both need them.
fn write_fonts(files: &Path) -> std::io::Result<PathBuf> {
    let folder = files.join("fonts");
    std::fs::create_dir_all(&folder)?;
    for (name, bytes) in [
        ("IBMPlexSans-Regular.ttf", include_bytes!("../../../design/assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
        ("IBMPlexMono-Medium.ttf", include_bytes!("../../../design/assets/fonts/IBMPlexMono-Medium.ttf").as_slice()),
        ("IBMPlexSansArabic-Regular.ttf", include_bytes!("../../../design/assets/fonts/IBMPlexSansArabic-Regular.ttf").as_slice()),
    ] {
        let file = folder.join(name);
        if std::fs::metadata(&file).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
            std::fs::write(file, bytes)?;
        }
    }
    Ok(folder)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_init(mut env: JNIEnv, class: JClass, context: JObject, files: JString) {
    if SETUP.get().is_some() {
        return;
    }
    std::panic::set_hook(Box::new(|panic| log(&format!("stopped: {panic}"))));
    let files: String = env.get_string(&files).expect("the files folder").into();
    let files = PathBuf::from(files);
    let vm = env.get_java_vm().expect("the Java machine");
    let context = env.new_global_ref(context).expect("the app's context");
    let native = env.new_global_ref(class).expect("the Native class");
    let (vm_ptr, context_ptr) = (vm.get_java_vm_pointer() as *mut c_void, context.as_raw() as *mut c_void);
    unsafe {
        // The network asks Android for its name servers; the decoder asks it for its chips.
        iroh::dns::install_android_jni_context(vm_ptr, context_ptr);
        av_jni_set_java_vm(vm_ptr, std::ptr::null_mut());
        av_jni_set_android_app_ctx(context_ptr, std::ptr::null_mut());
    }
    // mpv finds no fonts by itself here: without these, subtitles never show.
    match write_fonts(&files) {
        Ok(fonts) => unsafe { std::env::set_var("LAMMA_MPV", format!("sub-font-provider=none,sub-fonts-dir={},sub-font=IBM Plex Sans Arabic", fonts.display())) },
        Err(error) => log(&format!("could not write the fonts: {error}")),
    }
    // Where a new version of Lamma waits to be installed (res/xml/update.xml names the same place).
    unsafe { std::env::set_var("XDG_CACHE_HOME", files.with_file_name("cache")) };
    #[cfg(feature = "check")]
    unsafe { std::env::set_var("LAMMA_UPDATES", "http://127.0.0.1:8899") }; // scripts/pretend-site.py
    lamma_core::media::open_addresses_with(open_film);
    let _ = SETUP.set(Setup { vm, native, _context: context, files });
}

fn gl_function(name: &CStr) -> *const c_void {
    unsafe { eglGetProcAddress(name.as_ptr()) }
}

/// A new drawing surface: the first one, or after Android threw the old one away.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_surface(_: JNIEnv, _: JClass) {
    let Some(setup) = SETUP.get() else { return };
    let mut stage = STAGE.lock().unwrap();
    let gl = Arc::new(unsafe { glow::Context::from_loader_function_cstr(gl_function) });
    // First of all: the film lets go of the old surface before anything is made on this one.
    let film = stage.as_mut().and_then(|s| s.0.app.session.player.take()).map(Player::detach);
    let mut painter = match egui_glow::Painter::new(gl.clone(), "", None, true) {
        Ok(painter) => painter,
        Err(error) => return log(&format!("cannot draw: {error}")),
    };
    let ctx = stage.as_ref().map_or_else(Context::default, |s| s.0.ctx.clone());
    let mut register = |texture| painter.register_native_texture(texture);
    let player = match film {
        Some(film) => Player::reattach(film, gl.clone(), &gl_function, ctx.clone(), &mut register),
        None => Player::new(gl.clone(), &gl_function, ctx.clone(), &mut register),
    };
    if let Err(error) = &player {
        log(&format!("no player: {error}"));
    }
    let blur = GlassBlur::new(gl.clone()).map(|mut blur| {
        blur.texture_id = Some(painter.register_native_texture(blur.output()));
        blur
    });
    if let Err(error) = &blur {
        log(&format!("no frosted glass: {error}"));
    }
    if let Some(OnDrawingThread(stage)) = stage.as_mut() {
        log("new drawing surface, loading the pictures again");
        stage.app.pictures_lost(player);
        stage.app.watch.blur = blur.ok();
        stage.gl = gl;
        // The old painter's pictures went with the old surface: there is nothing to delete.
        std::mem::forget(std::mem::replace(&mut stage.painter, painter));
        stage.surfaces += 1;
        return;
    }
    unsafe { log(&format!("{} on {}", gl.get_parameter_string(glow::VERSION), gl.get_parameter_string(glow::RENDERER))) };
    ctx.set_request_repaint_callback(|info| {
        // Later wishes come back from the frame itself, as its answer.
        if info.delay.is_zero() {
            wake();
        }
    });
    let mut app = App::new(&ctx, player, setup.files.clone());
    app.watch.blur = blur.ok();
    *stage = Some(OnDrawingThread(Stage { ctx, gl, painter, app, started: Instant::now(), surfaces: 0, missed: Default::default() }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_resize(_: JNIEnv, _: JClass, width: jint, height: jint, density: jfloat) {
    input(|i| (i.size, i.density) = ([width.max(1) as u32, height.max(1) as u32], density.max(0.5)));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_edges(_: JNIEnv, _: JClass, left: jint, top: jint, right: jint, bottom: jint, keyboard: jint) {
    input(|i| i.edges = [left, top, right, bottom, keyboard].map(|v| v as f32));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_reducedMotion(_: JNIEnv, _: JClass, on: jboolean) {
    input(|i| i.reduced_motion = on != 0);
}

/// `phase`: 0 down, 1 up, 2 moved, 3 taken away by Android (a system gesture, say).
/// `first` is the finger that also acts as the pointer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_touch(_: JNIEnv, _: JClass, phase: jint, finger: jint, first: jboolean, x: jfloat, y: jfloat) {
    input(|i| {
        let pos = pos2(x / i.density, y / i.density);
        let touch = match phase {
            0 => TouchPhase::Start,
            1 => TouchPhase::End,
            2 => TouchPhase::Move,
            _ => TouchPhase::Cancel,
        };
        i.events.push(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(finger as u64), phase: touch, pos, force: None });
        if first == 0 {
            return;
        }
        let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        match phase {
            0 => i.events.extend([Event::PointerMoved(pos), press(true)]),
            1 => i.events.extend([Event::PointerMoved(pos), press(false), Event::PointerGone]),
            2 => i.events.push(Event::PointerMoved(pos)),
            _ => i.events.push(Event::PointerGone),
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_typed(mut env: JNIEnv, _: JClass, turn: jint, text: JString, done: jboolean, sent: jboolean) {
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    input(|i| i.typed.push(Typed { turn, text, done: done != 0, sent: sent != 0 }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_back(_: JNIEnv, _: JClass) {
    input(|i| i.back = true);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_pasted(mut env: JNIEnv, _: JClass, text: JString) {
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    input(|i| i.pasted = Some(text));
}

/// An invite link was tapped, here or in another app.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_invite(mut env: JNIEnv, _: JClass, link: JString) {
    let link: String = env.get_string(&link).map(Into::into).unwrap_or_default();
    input(|i| i.invite = Some(link));
}

/// The notification of a friend's invitation was pressed, or took the screen by itself.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_called(mut env: JNIEnv, _: JClass, from: JString) {
    let from: String = env.get_string(&from).map(Into::into).unwrap_or_default();
    input(|i| i.called = Some(from));
}

/// Another app shared words with us, or a picture with words on it. Empty: none could be read.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_shared(mut env: JNIEnv, _: JClass, words: JString) {
    let words: String = env.get_string(&words).map(Into::into).unwrap_or_default();
    input(|i| i.shared = Some(words));
}

/// A film was picked: its address, ending in "#/" and its name.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_film(mut env: JNIEnv, _: JClass, address: JString) {
    let address: String = env.get_string(&address).map(Into::into).unwrap_or_default();
    input(|i| i.film = Some(address));
}

/// Android opens a film by its address, anew each time. Any thread may ask.
fn open_film(address: &str) -> std::io::Result<std::fs::File> {
    let gone = || std::io::Error::from(std::io::ErrorKind::NotFound);
    let setup = SETUP.get().ok_or_else(gone)?;
    let mut env = setup.vm.attach_current_thread_permanently().map_err(|_| gone())?;
    // A thread that never returns to Java keeps what it was handed unless told to let go.
    let file = env.with_local_frame(4, |env| -> jni::errors::Result<i32> {
        let class: &JClass = setup.native.as_obj().into();
        let address = env.new_string(address)?;
        env.call_static_method(class, "openFilm", "(Ljava/lang/String;)I", &[JValue::Object(&address)])?.i()
    });
    match file {
        Ok(file) if file >= 0 => Ok(unsafe { std::os::fd::FromRawFd::from_raw_fd(file) }),
        Ok(_) => Err(gone()),
        Err(_) => {
            let _ = env.exception_clear();
            Err(gone())
        }
    }
}

/// The answer to `Ask::Phone`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_phone(_: JNIEnv, _: JClass, free: jlong, metered: jboolean) {
    input(|i| i.outside.phone = Some(Phone { free: free.max(0) as u64, metered: metered != 0 }));
}

/// A small file was picked in Lamma's own picker, and copied here.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_file(mut env: JNIEnv, _: JClass, path: JString) {
    let path: String = env.get_string(&path).map(Into::into).unwrap_or_default();
    input(|i| i.file = Some(path));
}

/// Another app sent a small file, and it was copied here. It is asked about first (`offer.rs`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_offered(mut env: JNIEnv, _: JClass, path: JString) {
    let path: String = env.get_string(&path).map(Into::into).unwrap_or_default();
    input(|i| i.offered = Some(path));
}

/// A button on the room's notification, the lock screen or the headphones (`Press`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_press(_: JNIEnv, _: JClass, what: jint, ms: jlong) {
    if let Some(press) = Press::from_number(what, ms as f64 / 1000.0) {
        input(|i| i.outside.presses.push(press));
    }
}

/// A button on the notification of an evening's film (`App::noticed`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_noticed(_: JNIEnv, _: JClass, what: jint) {
    input(|i| i.outside.evening.push(what));
}

/// Another app needs the speaker (a call, say), or gave it back.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_quiet(_: JNIEnv, _: JClass, on: jboolean) {
    input(|i| i.outside.quiet = Some(on != 0));
}

/// Lamma was swiped away from the recent apps.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_swiped(_: JNIEnv, _: JClass) {
    input(|i| i.outside.swiped = true);
}

/// Lamma left the screen, or is back on it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_away(_: JNIEnv, _: JClass, away: jboolean) {
    AWAY.store(away != 0, Ordering::Release);
}

impl Stage {
    fn raw(&self, size: [u32; 2], density: f32, events: Vec<Event>) -> RawInput {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32) / density)),
            time: Some(self.started.elapsed().as_secs_f64()),
            // One less on every second surface: a changed size makes egui send its letters
            // again, which a new surface needs.
            max_texture_side: Some(self.painter.max_texture_side() - self.surfaces % 2),
            events,
            ..Default::default()
        };
        raw.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(density);
        raw
    }

    /// egui passes on the first wish for a frame and keeps quiet about the rest until one is
    /// drawn, so off the screen only the first invitation would be heard. An empty frame has it
    /// listen again; what it remembers about the screen is kept for the real one.
    fn listen_again(&mut self, size: [u32; 2], density: f32) {
        let memory = self.ctx.memory(|m| m.clone());
        let out = self.ctx.run(self.raw(size, density, Vec::new()), |_| {});
        self.ctx.memory_mut(|m| *m = memory);
        self.missed.append(out.textures_delta);
    }
}

/// In place of a frame while Lamma is off the screen. Answers 1 while the phone has to stay
/// awake (a film plays, or is being fetched), plus 2 to be called again in a moment, plus 4
/// while an evening's film is on its way and needs looking after.
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_tick(mut env: JNIEnv, _: JClass) -> jint {
    WOKEN.store(false, Ordering::Release);
    let mut stage = STAGE.lock().unwrap();
    // Back on the screen while this waited its turn: frames have taken over.
    if !AWAY.load(Ordering::Acquire) {
        return 0;
    }
    let Some(OnDrawingThread(stage)) = stage.as_mut() else { return 0 };
    let (outside, size, density) = {
        let mut i = INPUT.lock().unwrap();
        (std::mem::take(&mut i.outside), i.size, i.density)
    };
    TICKING.set(true);
    stage.app.leave_screen();
    stage.app.unseen(&stage.ctx, outside);
    stage.listen_again(size, density);
    TICKING.set(false);
    for wish in std::mem::take(&mut stage.app.asks) {
        ask(&mut env, density, wish);
    }
    jint::from(stage.app.busy()) + if AGAIN.take() { 2 } else { 0 } + if stage.app.evening_on() { 4 } else { 0 }
}

/// What is on the screen right now, small and blurred, to lie behind a sheet. Without it (an
/// odd phone) the sheet just darkens the screen.
fn behind(gl: &glow::Context, ctx: &Context, size: [u32; 2], density: f32) -> Option<egui::TextureHandle> {
    let full = size.map(|v| v as i32);
    let small = full.map(|v| (v / veil::SMALLER).max(1));
    let mut pixels = vec![0u8; (small[0] * small[1] * 4) as usize];
    let read = unsafe {
        let store = gl.create_renderbuffer().ok()?;
        let target = gl.create_framebuffer().ok()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(store));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, small[0], small[1]);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(store));
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.disable(glow::SCISSOR_TEST);
        gl.blit_framebuffer(0, 0, full[0], full[1], 0, 0, small[0], small[1], glow::COLOR_BUFFER_BIT, glow::LINEAR);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
        gl.read_pixels(0, 0, small[0], small[1], glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)));
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        gl.delete_framebuffer(target);
        gl.delete_renderbuffer(store);
        gl.get_error() == glow::NO_ERROR
    };
    if !read {
        log("no blurred picture for the sheet");
        return None;
    }
    let reach = (4.5 * density / veil::SMALLER as f32 - 0.5).round().max(1.0) as usize;
    Some(ctx.load_texture("lamma-veil", veil::soften(&pixels, small.map(|v| v as usize), reach), egui::TextureOptions::LINEAR))
}

/// Draw one frame. Answers in how many milliseconds the next is wanted, or -1 for "when
/// something happens".
#[unsafe(no_mangle)]
pub extern "system" fn Java_faraway_lamma_Native_draw(mut env: JNIEnv, _: JClass) -> jint {
    // Cleared first: anything from here on deserves another frame.
    WOKEN.store(false, Ordering::Release);
    let mut stage = STAGE.lock().unwrap();
    let Some(OnDrawingThread(stage)) = stage.as_mut() else { return -1 };
    let (size, density, raw, news) = {
        let mut i = INPUT.lock().unwrap();
        let density = i.density;
        let [left, top, right, bottom, keyboard] = i.edges;
        let events = std::mem::take(&mut i.events);
        let raw = stage.raw(i.size, density, events);
        let news = News {
            insets: Insets::from_pixels(top, bottom, left, right, density),
            keyboard: keyboard / density,
            reduced_motion: i.reduced_motion,
            typed: std::mem::take(&mut i.typed),
            back: std::mem::take(&mut i.back),
            pasted: i.pasted.take(),
            invite: i.invite.take(),
            film: i.film.take(),
            shared: i.shared.take(),
            file: i.file.take(),
            offered: i.offered.take(),
            outside: std::mem::take(&mut i.outside),
            called: i.called.take(),
        };
        (i.size, density, raw, news)
    };
    let mut news = Some(news);
    crate::glide::catch(&stage.ctx, &raw.events);
    let app = &mut stage.app;
    let out = stage.ctx.run(raw, |ctx| app.frame(ctx, news.take().unwrap_or_default()));

    for command in out.platform_output.commands {
        if let egui::OutputCommand::CopyText(text) = command {
            app.asks.push(Ask::Copy(text));
        }
    }
    for wish in std::mem::take(&mut app.asks) {
        ask(&mut env, density, wish);
    }

    let shapes = stage.ctx.tessellate(out.shapes, out.pixels_per_point);
    unsafe { stage.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
    stage.painter.clear(size, lamma_design::tokens::color::NIGHT.to_normalized_gamma_f32());
    let mut pictures = std::mem::take(&mut stage.missed);
    pictures.append(out.textures_delta);
    stage.painter.paint_and_update_textures(size, out.pixels_per_point, &shapes, &pictures);

    if std::mem::take(&mut app.veil_wanted) {
        app.veil = behind(&stage.gl, &stage.ctx, size, density);
        stage.ctx.request_repaint();
        return 0;
    }

    let next = out.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
    if next > Duration::from_secs(3600) { -1 } else { next.as_millis() as jint }
}
