//! Lamma Faraway: watch movies together from far away.
//!
//! One native window: mpv plays the video inside it, with our own control
//! bar, chat and reactions. Rooms connect friends directly, with no server
//! of our own. Synced play/pause and the ready check come next.

// On Windows, a release build is a window with no black console behind it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod art;
mod curtain;
mod emoji;
mod room_check;
mod awake;
mod ui_common;
mod ui_diag;
mod ui_friends;
mod ui_lists;
mod ui_home;
mod ui_invite;
mod ui_lobby;
mod ui_player;
mod ui_tonight;
mod ui_settings;
mod ui_updates;
mod ui_waits;

use eframe::egui;
use lamma_core::session::{Act, Link, Message, Page, Session, Stage, clock};
use lamma_core::{diag, emoji_sets, history, media, net, player, report, settings, shows, subs, tmdb};
use lamma_design as ld;
use ld::identity::Identity;
use net::Cmd;
use player::Player;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The window's first size. `LAMMA_WINDOW=1280x800` pins it (for tests); otherwise it starts
/// here and is fitted to the monitor on the first frame.
fn opening_size() -> [f32; 2] {
    std::env::var("LAMMA_WINDOW").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1360.0, 880.0])
}

fn main() -> eframe::Result {
    // Enough to know that the app and its video library load (the build asks).
    if std::env::args().any(|a| a == "--version") {
        println!("Lamma {}", build_name());
        return Ok(());
    }
    if let Some(code) = ui_updates::update_now() {
        std::process::exit(code);
    }
    let check_folder = room_check::prepare();
    let opened = Instant::now();
    let folder = check_folder.clone().or_else(|| history::data_folder(profile_asked().as_deref()));
    if let Some(folder) = &folder {
        report::start(folder, &build_name());
    }
    let splash = ui_waits::Splash::begin(folder.as_deref());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lamma Faraway")
            .with_inner_size(opening_size())
            .with_min_inner_size([980.0, 620.0])
            .with_drag_and_drop(true)
            .with_icon(ld::logo::window_icon()),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let run = std::panic::AssertUnwindSafe(|| eframe::run_native("Lamma Faraway", options, Box::new(|cc| Ok(Box::new(App::new(cc, check_folder, splash))))));
    let ended = std::panic::catch_unwind(run);
    match &ended {
        Ok(Ok(())) => {
            report::closed();
            return Ok(());
        }
        Ok(Err(error)) => report::note(&format!("CRASH: the window was lost: {}", report::clean(&error.to_string()))),
        Err(_) => {} // the crash itself is already in the log
    }
    // Rather than vanish, come back in the library. Not when it fails right after opening:
    // that would only go round and round. (The Mac keeps its own way of handling a crash.)
    if !cfg!(target_os = "macos") && room_check::asked().is_none() && opened.elapsed() > Duration::from_secs(20) && open_again() {
        report::note("opened again after the problem");
        std::process::exit(1);
    }
    match ended {
        Ok(result) => result,
        Err(crash) => std::panic::resume_unwind(crash),
    }
}

/// `--profile NAME`: a separate name, history and saved chat.
fn profile_asked() -> Option<String> {
    std::env::args().skip_while(|a| a != "--profile").nth(1)
}

/// Which Lamma this is: the version, and the exact code it was built from when GitHub built it.
pub(crate) fn build_name() -> String {
    let code = option_env!("GITHUB_SHA").and_then(|sha| sha.get(..7)).unwrap_or("own build");
    format!("{} ({code})", env!("CARGO_PKG_VERSION"))
}

/// Set for the Lamma that opens after one that crashed.
const REOPENED: &str = "LAMMA_REOPENED";

/// Start Lamma afresh, as the same person, in the library.
fn open_again() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let mut fresh = std::process::Command::new(me);
    if let Some(profile) = profile_asked() {
        fresh.args(["--profile", &profile]);
    }
    fresh.env(REOPENED, "1").spawn().is_ok()
}

/// Ask for a film on this computer.
pub(crate) fn pick_film() -> Option<String> {
    let picked = report::waiting(|| rfd::FileDialog::new().add_filter("Video", &["mkv", "mp4", "avi", "mov", "webm", "m4v"]).pick_file());
    picked.map(|path| path.to_string_lossy().into_owned())
}

struct App {
    /// The room and everything that happens in it, shared with the phone app.
    session: Session,
    /// Closing the window in a room asks first; then we leave, say goodbye and close.
    quit_ask: Option<Instant>,
    /// The invitation the window has already asked attention for.
    calling_shown: Option<Instant>,
    quit_at: Option<Instant>,
    evening_ui: ui_tonight::TonightUi,
    pending_texture: Option<eframe::glow::Texture>,
    error: Option<String>,
    first_file: Option<String>,
    first_subtitle: Option<String>,
    seeking: Option<f64>,
    show_info: bool,
    /// The title's menu while it is on screen (opening, open or closing).
    room_menu: Option<ui_player::RoomMenu>,
    /// How visible the player's controls are (0 hidden, 1 shown), for what lines up with them.
    controls_alpha: f32,
    /// Home's library filter: films (0), series (1) or anime (2); `None` shows everything.
    library_tab: Option<usize>,
    /// The show open in the library, its season, and its episode files found on this computer.
    open_show: Option<(String, u32, std::collections::BTreeMap<(u32, u32), std::path::PathBuf>)>,
    /// The window has been given its opening size.
    sized: bool,
    /// The film was on screen last frame, and whether we enlarged the window for it.
    film_window: (bool, bool),
    /// When the first frame was drawn: the opening moment plays from here.
    first_frame: Option<Instant>,
    splash: Option<ui_waits::Splash>,
    /// Where Home draws its logo, so the opening mark can walk to it.
    home_logo: Option<egui::Rect>,
    connect_shown: f32,
    connect_exit: Option<Instant>,
    /// When the room answered; whether it is a room of our own; when each friend was first shown.
    connect_joined: Option<Instant>,
    connect_created: bool,
    arrive_seen: std::collections::HashMap<String, Instant>,
    /// Where each person's face sits in the lobby, so arrivals can walk there.
    seat_spots: std::collections::HashMap<String, egui::Rect>,
    /// The three colours the identity page's doodles are showing now, gliding to the chosen ones.
    doodle_tint: Option<[[f32; 3]; 3]>,
    /// Where the lobby's poster sits, and where the Next episode button sat, for the film to
    /// grow out of and shrink back into.
    poster_spot: Option<egui::Rect>,
    /// The film shrinking back into the poster on the way to the lobby.
    film_return: Option<Instant>,
    confirm_clear: bool,
    /// Settings → Sharing: a fetched film (or all of them, `None`) waiting for "Yes, delete".
    confirm_fetched: Option<Option<std::path::PathBuf>>,
    /// Settings → Sharing: the relay address being typed, and the last check's answer.
    relay_draft: Option<String>,
    relay_check: Option<(bool, String)>,
    history_posters: HashMap<String, Option<egui::TextureHandle>>,
    lists_ui: ui_lists::ListsUi,
    /// How many moments each film in the history has.
    moment_counts: HashMap<String, usize>,
    /// For automated tests: files to open at set times after launch, from
    /// LAMMA_AUTO_OPEN="seconds=path;seconds=path".
    auto_open: Vec<(f64, String)>,
    started: Instant,

    // --- the design system ---
    blur: Option<ld::glass::GlassBlur>,
    avatars: ld::avatar::AvatarKit,
    logo: ld::logo::Logo,
    emoji: emoji::EmojiKit,
    /// The emoji panel in the chat is open, and on this tab.
    emoji_panel: bool,
    emoji_tab: usize,
    motion: ld::motion::Motion,
    settings_section: usize,
    show_keys: bool,
    focus_chat: bool,
    /// Where the dock, room pill and chat button were last drawn.
    dock_rect: egui::Rect,
    pill_rect: egui::Rect,
    /// Nothing smaller was open over the screen when the mouse went down: this click may close
    /// the chat. A click that closed a menu or the reactions closes only that.
    press_free: bool,
    chat_button: egui::Rect,
    sub_lift: i64,
    /// Which screen is showing, and since when (for the fade between screens).
    screen_key: u8,
    screen_since: Instant,
    art: art::Art,
    /// The chat box in the dock has the keyboard.
    dock_typing: bool,
    /// Put the keyboard in the dock's chat box as soon as it shows (Enter on the film).
    focus_dock: bool,
    /// A reaction in the tray being held down: (which, since when, already pinned).
    tray_hold: Option<(usize, Instant, bool)>,
    /// How the app is running: frames, costs, memory.
    diag: diag::Diag,
    /// What the window's title says now.
    window_title: String,
    /// The graphics card and its driver, by name.
    graphics: String,
    /// The hidden panel that shows those numbers.
    panel: ui_diag::Panel,
    /// Whether there is a newer Lamma, and how far getting it is.
    updates: ui_updates::Updates,
    /// `--check-rooms`: a test that enters and leaves rooms by itself.
    room_check: Option<room_check::RoomCheck>,
}

/// The room's state and actions read as the app's own: `self.members`, `self.act(...)`.
impl std::ops::Deref for App {
    type Target = Session;
    fn deref(&self) -> &Session {
        &self.session
    }
}

impl std::ops::DerefMut for App {
    fn deref_mut(&mut self) -> &mut Session {
        &mut self.session
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, check_folder: Option<std::path::PathBuf>, splash: ui_waits::Splash) -> Self {
        ld::theme::install(&cc.egui_ctx);

        // The texture can only be registered with the UI once a frame exists,
        // so creation hands it back and the first update() registers it.
        let mut pending = None;
        let player = cc.gl.clone().ok_or("Lamma needs the OpenGL renderer".to_string()).and_then(|gl| {
            let loader = cc.get_proc_address.ok_or("no OpenGL loader available")?;
            Player::new(gl, loader, cc.egui_ctx.clone(), &mut |tex| {
                pending = Some(tex);
                egui::TextureId::default()
            })
        });
        let (player, error) = match player {
            Ok(p) => (Some(p), None),
            Err(e) => (None, Some(e)),
        };
        // The graphics card and its driver: most trouble on Windows starts there.
        let graphics = cc.gl.as_ref().map(|gl| {
            use eframe::glow::HasContext as _;
            // SAFETY: plain questions to the drawing context that was just made.
            unsafe { format!("{} · {}", gl.get_parameter_string(eframe::glow::RENDERER), gl.get_parameter_string(eframe::glow::VERSION)) }
        });
        report::note(&format!("graphics: {}", graphics.as_deref().unwrap_or("none")));
        if error.is_some() {
            report::note("the video player could not start");
        }

        // lamma [--profile NAME] [--name NAME] [--create | --join CODE] [--sub SUBTITLES] [FILE]
        // `--profile NAME` keeps a separate name, history and saved chat.
        let mut check_film = check_folder.as_deref().and_then(room_check::own_film);
        let data_folder = check_folder.or_else(|| history::data_folder(profile_asked().as_deref()));
        let mut session = Session::new(cc.egui_ctx.clone(), player, data_folder);
        let prefs = &mut session.prefs;
        prefs.ui_scale = prefs.ui_scale.clamp(0.8, 1.5);
        cc.egui_ctx.set_zoom_factor(prefs.ui_scale);
        let motion = ld::motion::Motion::detect().with_override(prefs.reduce_motion);
        let blur = cc.gl.clone().and_then(|gl| ld::glass::GlassBlur::new(gl).ok());
        if prefs.name.is_empty() {
            session.name = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_else(|_| "Me".into());
        }
        let mut first_file = None;
        let mut first_subtitle = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--name" => {
                    if let Some(name) = args.next() {
                        session.name = name;
                    }
                }
                "--sub" => first_subtitle = args.next(),
                "--profile" | "--check-rooms" => {
                    args.next();
                }
                "--create" => {
                    session.creating = true;
                    session.net.send(Cmd::Open { invite: None });
                    session.link = Link::Connecting;
                }
                "--join" => {
                    session.net.send(Cmd::Open { invite: args.next() });
                    session.link = Link::Connecting;
                }
                _ => first_file = Some(arg),
            }
        }
        let first_file = first_file.or_else(|| check_film.take());

        if std::env::var_os(REOPENED).is_some() {
            session.toast("Lamma had a problem and opened again. Rejoin takes you back to the room.".into());
        }

        let mut app = Self {
            graphics: graphics.unwrap_or_default(),
            window_title: "Lamma Faraway".into(),
            session,
            quit_ask: None,
            calling_shown: None,
            quit_at: None,
            evening_ui: Default::default(),
            pending_texture: pending,
            error,
            first_file,
            first_subtitle,
            seeking: None,
            show_info: false,
            room_menu: None,
            controls_alpha: 1.0,
            library_tab: None,
            open_show: None,
            sized: false,
            film_window: (false, false),
            first_frame: None,
            splash: Some(splash),
            home_logo: None,
            connect_shown: 0.0,
            connect_exit: None,
            connect_joined: None,
            connect_created: false,
            arrive_seen: Default::default(),
            seat_spots: Default::default(),
            doodle_tint: None,
            poster_spot: None,
            film_return: None,
            confirm_clear: false,
            confirm_fetched: None,
            relay_draft: None,
            relay_check: None,
            history_posters: HashMap::new(),
            lists_ui: ui_lists::ListsUi::default(),
            moment_counts: HashMap::new(),
            auto_open: std::env::var("LAMMA_AUTO_OPEN")
                .map(|list| list.split(';').filter_map(|item| item.split_once('=')).filter_map(|(at, path)| Some((at.trim().parse().ok()?, path.to_string()))).collect())
                .unwrap_or_default(),
            started: Instant::now(),
            blur,
            avatars: ld::avatar::AvatarKit::new(),
            logo: ld::logo::Logo::default(),
            emoji: emoji::EmojiKit::default(),
            emoji_panel: false,
            emoji_tab: 0,
            motion,
            settings_section: 0,
            show_keys: false,
            focus_chat: false,
            dock_rect: egui::Rect::NOTHING,
            pill_rect: egui::Rect::NOTHING,
            press_free: false,
            chat_button: egui::Rect::NOTHING,
            sub_lift: 0,
            screen_key: 255,
            screen_since: Instant::now(),
            art: art::Art::default(),
            dock_typing: false,
            focus_dock: false,
            tray_hold: None,
            diag: diag::Diag::default(),
            panel: Default::default(),
            updates: Default::default(),
            room_check: room_check::asked().map(room_check::RoomCheck::new),
        };
        app.welcome_after_update();
        app
    }

    fn skips_dialog(&mut self) {
        let picked = report::waiting(|| rfd::FileDialog::new().add_filter("Skip files", &["mcf", "skp"]).pick_file());
        if let Some(path) = picked {
            self.share_skips(&path.to_string_lossy());
        }
    }

    fn subtitle_dialog(&mut self) {
        let picked = report::waiting(|| rfd::FileDialog::new().add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub"]).pick_file());
        if let Some(path) = picked {
            self.share_subtitle(&path.to_string_lossy());
        }
    }

    /// Put an emoji or sticker at the end of the message being written.
    fn type_in_chat(&mut self, piece: &str) {
        self.draft.push_str(piece);
        // Keep typing where the emoji landed: in the panel's box when the panel is open.
        let id = egui::Id::new(if self.chat_open { "chat-input" } else { "dock-chat" });
        if let Some(mut state) = egui::TextEdit::load_state(&self.ctx, id) {
            let end = egui::text::CCursor::new(self.draft.chars().count());
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
            state.store(&self.ctx, id);
        }
        self.ctx.memory_mut(|m| m.request_focus(id));
    }

    fn art_clock(&self) -> f32 {
        self.art.seconds()
    }

    /// 0 to 1 over the first moments of a new screen, for its fade-in.
    fn fade_in(&self) -> f32 {
        let t = self.screen_since.elapsed().as_secs_f32() / self.motion.fading(Duration::from_millis(220)).as_secs_f32().max(0.001);
        if t < 1.0 {
            self.ctx.request_repaint();
        }
        ld::motion::ease_out_cubic(t)
    }

    fn toggle_chat(&mut self) {
        self.chat_open = !self.chat_open;
        if self.chat_open {
            self.unread = 0;
            self.focus_chat = true;
        }
    }

    fn toggle_fullscreen(&self) {
        let full = self.ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
    }

    fn open_dialog(&mut self) {
        if let Some(path) = pick_film() {
            self.open_path(&path);
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        use ld::keymap::Action;
        let typing = ctx.wants_keyboard_input();
        let on_player = self.page == Page::Main && self.player_showing();
        // While the title's menu is open it has the keyboard: arrows and Enter move in it,
        // Esc closes it and nothing else.
        if self.room_menu.as_ref().is_some_and(|m| m.seen.elapsed() > Duration::from_millis(400)) {
            self.room_menu = None;
        }
        if self.room_menu.as_ref().is_some_and(|m| m.closing.is_none()) {
            if ld::keymap::read(ctx).contains(&Action::Close) {
                if let Some(menu) = &mut self.room_menu {
                    menu.close();
                }
            }
            return;
        }
        // Enter on the film: start writing to the room straight away.
        if on_player && !typing && self.in_room() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.autohide.wake();
            if self.chat_open {
                self.focus_chat = true;
            } else {
                self.focus_dock = true;
            }
        }
        for action in ld::keymap::read(ctx) {
            match action {
                Action::Close if typing => {}
                Action::Close => {
                    if self.show_keys {
                        self.show_keys = false;
                    } else if self.tray_open {
                        self.tray_open = false;
                    } else if self.page != Page::Main {
                        self.page = Page::Main;
                    } else if self.chat_open && on_player {
                        self.chat_open = false;
                    } else if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
                        self.toggle_fullscreen();
                    } else if on_player {
                        // Nothing else open: clear the screen for the film.
                        self.autohide.hide_now();
                    }
                }
                Action::ShowShortcuts => self.show_keys = !self.show_keys,
                Action::Fullscreen => self.toggle_fullscreen(),
                _ if !on_player => {}
                Action::PlayPause => self.act(Act::TogglePause),
                Action::Back10 | Action::Forward10 => {
                    if let Some(pos) = self.my_position() {
                        self.act(Act::Seek(pos + if action == Action::Back10 { -10.0 } else { 10.0 }));
                    }
                }
                Action::Mute => self.toggle_mute(),
                Action::SyncNow => self.act(Act::SyncNow),
                Action::FileInfo => self.show_info = !self.show_info,
                Action::Cover if on_player && self.is_owner() => {
                    let on = self.covered.is_none();
                    self.set_cover(on);
                }
                Action::Cover => {}
                Action::ToggleChat if self.in_room() => self.toggle_chat(),
                Action::ToggleReactions if self.in_room() => self.tray_open = !self.tray_open,
                Action::React(index) if self.in_room() => {
                    if let Some(sticker) = self.tray_stickers().get(index).cloned() {
                        self.react(sticker);
                    }
                }
                _ => {}
            }
        }
    }

    fn open_settings(&mut self, section: usize) {
        self.settings_section = section;
        self.page = Page::Settings;
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let (refused, why) = eframe::missed_frames();
        if refused > 0 {
            report::note(&format!("the graphics card refused {refused} frames, lastly: {}", report::clean(&why.unwrap_or_default())));
        }
        if self.screen_key == 5 {
            self.log_how_it_ran();
        }
        self.record_history();
        if let Some(blur) = &self.blur {
            blur.destroy();
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.diag.frame_started();
        report::busy(true);
        self.mind_room_check(ctx);
        self.mind_updates(ctx);
        if let (Some(tex), Some(p)) = (self.pending_texture.take(), &mut self.player) {
            p.texture_id = frame.register_native_glow_texture(tex);
        }
        if let Some(blur) = self.blur.as_mut().filter(|b| b.texture_id.is_none()) {
            blur.texture_id = Some(frame.register_native_glow_texture(blur.output()));
        }
        if self.pending_texture.is_none() {
            if let Some(path) = self.first_file.take() {
                self.open_path(&path);
            }
            if !matches!(self.link, Link::Connecting) {
                if let Some(path) = self.first_subtitle.take() {
                    self.share_subtitle(&path);
                }
            }
        }
        if let Some(index) = self.auto_open.iter().position(|(at, _)| self.started.elapsed().as_secs_f64() >= *at) {
            let (_, path) = self.auto_open.remove(index);
            self.open_path(&path);
        }
        if !self.auto_open.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        // Open at a size that shows a whole screen of Lamma, as far as the monitor allows.
        if !self.sized && std::env::var_os("LAMMA_WINDOW").is_none() {
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                self.sized = true;
                let want = egui::vec2((monitor.x - 80.0).clamp(980.0, 1500.0), (monitor.y - 120.0).clamp(620.0, 960.0));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(((monitor.x - want.x) / 2.0).max(0.0), ((monitor.y - want.y) / 2.0 - 24.0).max(0.0))));
            }
        }
        // When the film comes on, the window grows to fill the screen (still a window; the
        // full-screen button goes all the way). It goes back when the film is left.
        let showing = self.player_showing();
        if showing != self.film_window.0 && !self.motion.reduced {
            if showing {
                let from = self.poster_spot.unwrap_or_else(|| egui::Rect::from_center_size(ctx.screen_rect().center(), egui::vec2(260.0, 390.0)));
                self.film_reveal = Some((Instant::now(), from));
            } else if self.in_room() {
                self.film_return = Some(Instant::now());
            }
        }
        if showing != self.film_window.0 {
            self.diag.film_started();
            let (maximized, full) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
            if showing {
                self.film_window = (true, !maximized && !full);
                if !maximized && !full {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            } else {
                if self.film_window.1 && !full {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                }
                self.film_window = (false, false);
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(path) = dropped {
            let path = path.to_string_lossy();
            if subs::is_subtitle(&path) {
                self.share_subtitle(&path);
            } else if path.to_ascii_lowercase().ends_with(".mcf") || path.to_ascii_lowercase().ends_with(".skp") {
                self.share_skips(&path);
            } else if [".png", ".jpg", ".jpeg", ".webp", ".heic", ".gif"].iter().any(|e| path.to_ascii_lowercase().ends_with(e)) {
                // A screenshot of a suggestion: Lamma can't read the title out of it.
                self.toast("Lamma can't read pictures. Type the film's name into a watch list instead.".into());
            } else {
                // Dropping a film anywhere outside a room starts a room with it.
                self.open_path(&path);
            }
        }
        // Test only: LAMMA_SKIPS=<file> gives the room a skip file as soon as we're in one.
        if self.skips.is_none() && self.in_room() && self.is_owner() {
            if let Some(path) = std::env::var_os("LAMMA_SKIPS") {
                self.share_skips(&path.to_string_lossy());
            }
        }
        if let Some(p) = &self.player {
            let title = p.recent_string("media-title").map_or("Lamma Faraway".to_string(), |t| format!("{t} · Lamma Faraway"));
            // Only when it changes: sending it asks for another frame, so sending it every
            // frame kept the whole window drawing flat out, even in an idle library.
            if title != self.window_title {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
                self.window_title = title;
            }
        }
        self.session.reduced_motion = self.motion.reduced;
        self.tick(ctx);
        let awake = self.tonight.awake && self.film_on_its_way();
        self.evening_ui.awake.set(awake);
        // Before anything else reads the keys: Enter and Esc belong to the question.
        self.quit_window(ctx);
        if self.quit_ask.is_none() && self.quit_at.is_none() {
            self.invite_screen(ctx);
        }
        self.handle_keys(ctx);
        self.watch_drift();

        let key = match self.page {
            Page::Settings => 1,
            Page::Identity => 2,
            Page::Main if self.in_room() && self.stage == Stage::Lobby => 3,
            Page::Main if !self.player_showing() => 4,
            Page::Main => 5,
        };
        if key != self.screen_key {
            if self.screen_key == 5 {
                self.log_how_it_ran();
            }
            report::note(["", "in settings", "in the identity page", "in the lobby", "in the library", "in the film"][usize::from(key)]);
            self.screen_key = key;
            self.screen_since = Instant::now();
            // The window's own size follows the screen on the next frame.
            ctx.request_repaint();
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.press_free = !(ctx.memory(|m| m.any_popup_open()) || self.room_menu.is_some() || self.show_keys || self.tray_open || (self.chat_open && self.emoji_panel));
        }
        match self.page {
            Page::Settings => self.settings_screen(ctx),
            Page::Identity => self.identity_screen(ctx),
            Page::Main if self.in_room() && self.stage == Stage::Lobby => self.lobby_screen(ctx),
            Page::Main if !self.player_showing() => self.home_screen(ctx),
            Page::Main => self.player_screen(ctx),
        }
        if self.page != Page::Main || !self.player_showing() {
            // Off the film there is nothing to blur: toasts sit on the solid ground.
            let at = egui::pos2(ctx.screen_rect().center().x, ctx.screen_rect().bottom() - 24.0);
            self.session.toasts.show(ctx, at, ld::glass::Backdrop::None, &self.motion, &mut self.avatars);
            self.set_sub_lift(0);
        }
        // A notice was pressed: a friend's invitation goes to their room; a friend's
        // connection trouble waits for them (as Sync does).
        match self.session.toasts.take_pressed() {
            Some(key) if key.starts_with("invite-") => {
                let id = key.trim_start_matches("invite-").to_string();
                self.join_friend(&id);
            }
            Some(_) if self.stage == Stage::Watching => self.act(Act::SyncNow),
            _ => {}
        }
        ld::keymap::sheet_window(ctx, &mut self.show_keys);
        self.diagnostics(ctx);
        self.who.tick(ctx);
        // The moments between screens, over whatever is under them.
        self.connect_moment(ctx);
        self.start_moment(ctx);

        // The curtain's pictures are heavy: they go as soon as nothing shows them.
        let lobby_needs_it = key == 3 && (self.backdrop.is_none() || self.art.curtain.is_opening());
        if self.connect_since.is_none() && self.connect_exit.is_none() && !lobby_needs_it {
            self.art.curtain = Default::default();
        }

        // The identity page and a film's still behind the lobby are always in motion, so they
        // are drawn at the screen's own pace. The closed curtain hangs still.
        if (key == 2 || (key == 3 && self.backdrop.is_some())) && !self.motion.reduced {
            ctx.request_repaint();
        }
        // The library and Settings stand still. Once a second is enough there for who is
        // online and the time of day; anything that moves asks for its own frames.
        ctx.request_repaint_after(Duration::from_secs(1));
        // Keep clocks, the seek bar and friends' status moving.
        if self.in_room() || matches!(self.link, Link::Connecting) {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if self.player.as_ref().is_some_and(|p| !p.get_bool("pause")) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let asked = self.player.as_ref().map(Player::take_asked).unwrap_or_default();
        self.diag.frame_done(asked);
        report::busy(false);
    }
}

