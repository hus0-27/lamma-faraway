//! Lamma Faraway: watch movies together from far away.
//!
//! One native window: mpv plays the video inside it, with our own control
//! bar, chat and reactions. Rooms connect friends directly, with no server
//! of our own. Synced play/pause and the ready check come next.

// On Windows, a release build is a window with no black console behind it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod art;
mod emoji;
mod ui_common;
mod ui_home;
mod ui_lobby;
mod ui_player;
mod ui_settings;
mod ui_waits;

use eframe::egui::{self, Color32};
use lamma_core::{emoji_sets, fetch, history, media, net, player, settings, shows, subs, sync, tmdb};
use lamma_design as ld;
use ld::identity::Identity;
use ld::tokens::color;
use media::LocalFile;
use net::{Body, Cmd, FileInfo, Net, NetEvent, Sticker};
use player::Player;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use settings::{Prefs, RoomSettings, SavedMessage};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tmdb::MovieCard;

const DIM: Color32 = color::TEXT_3;
const GOOD: Color32 = color::GOOD;
const WARN: Color32 = color::WARN;

/// The window's first size. `LAMMA_WINDOW=1280x800` pins it (for tests); otherwise it starts
/// here and is fitted to the monitor on the first frame.
fn opening_size() -> [f32; 2] {
    std::env::var("LAMMA_WINDOW").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1360.0, 880.0])
}

fn main() -> eframe::Result {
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
    eframe::run_native("Lamma Faraway", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

struct Message {
    who: String,
    /// The sender's character as it was in the room when the message came.
    identity: Identity,
    text: String,
    movie_time: f64,
    /// The receiver's own clock time when it arrived, e.g. "7:11 PM".
    local_time: String,
    /// Unix time it arrived, in seconds.
    at: i64,
    /// The same id on every member's computer.
    id: u64,
    /// The sender's lasting id (see `Prefs::user_id`).
    author: String,
    #[allow(dead_code)]
    mine: bool,
    /// Fingerprint of the movie that was open, so saved chat stays with it.
    movie: Option<String>,
    /// Brought back from an earlier evening by "save chat with the movie".
    earlier: bool,
    sent: Instant,
    /// Shown over the video only if it arrived while the chat panel was closed.
    overlay: bool,
}

struct Member {
    name: String,
    /// The character this member asked for; the room may move them (see `App::identities`).
    claim: Identity,
    since_ms: u64,
    /// When they came into the room, for their seat's entrance.
    joined: Instant,
    last_seen: Instant,
    /// Round-trip time in milliseconds, smoothed.
    rtt: Option<f32>,
    position: Option<f64>,
    paused: bool,
    file: Option<FileInfo>,
    ready: bool,
    watching: bool,
}

impl Member {
    fn fresh(&self) -> bool {
        self.last_seen.elapsed() < Duration::from_secs(5)
    }

    /// Where this member is in the movie right now, by our best estimate.
    fn position_now(&self) -> Option<f64> {
        let mut position = self.position?;
        if !self.paused {
            // Their report is a moment old: add its age and the travel time.
            position += self.last_seen.elapsed().as_secs_f64() + f64::from(self.rtt.unwrap_or(0.0)) / 2000.0;
        }
        Some(position)
    }
}

/// Where we are in a room's evening.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// Getting ready: choosing the file, waiting for everyone.
    Lobby,
    /// Everyone is ready; playback starts at `at`.
    Countdown { at: Instant },
    Watching,
}

/// Something the person at this computer asked the player to do.
enum Act {
    TogglePause,
    Seek(f64),
    SyncNow,
    /// The "I'm ready" button in the lobby.
    ToggleReady,
    /// Arrived while the others are already watching.
    JoinMovie,
    /// Get the movie file from friends who have it.
    Fetch,
}

struct Fetching {
    download: std::sync::Arc<fetch::Download>,
    providers: std::sync::Arc<std::sync::Mutex<Vec<iroh::EndpointId>>>,
    /// Set once the whole file has arrived and been checked.
    finished: bool,
}

/// Results coming back from the background downloads.
enum Fetched {
    Movie { asked: String, found: Result<Option<MovieCard>, String> },
    Show { asked: String, found: Result<Option<tmdb::ShowCard>, String> },
    Poster { path: String, bytes: Result<Vec<u8>, String> },
    /// The lobby's wide still, already decoded (it is large).
    Backdrop { path: String, image: Option<egui::ColorImage> },
}

/// One reaction on its way up the film.
struct Float {
    who: String,
    character: ld::identity::Character,
    sticker: Sticker,
    born: Instant,
    /// Where across the lane it rises, and how it sways: both random.
    x: f32,
    sway: f32,
    drift: f32,
}

/// Which full-window page is showing on top of the home / lobby / player.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Settings,
    Identity,
}

enum Link {
    Solo,
    Connecting,
    InRoom { invite: String },
}

struct App {
    player: Option<Player>,
    pending_texture: Option<eframe::glow::Texture>,
    error: Option<String>,
    first_file: Option<String>,
    first_subtitle: Option<String>,
    chat_open: bool,
    draft: String,
    messages: Vec<Message>,
    seeking: Option<f64>,
    show_info: bool,

    net: Net,
    link: Link,
    name: String,
    join_code: String,
    members: BTreeMap<String, Member>,
    last_presence: Instant,
    net_error: Option<String>,
    /// When the invite was last copied, and from where (0 the invite pill, 1 the empty seat).
    copied: Option<(Instant, u8)>,
    /// The title's menu while it is on screen (opening, open or closing).
    room_menu: Option<ui_player::RoomMenu>,
    /// How visible the player's controls are (0 hidden, 1 shown), for what lines up with them.
    controls_alpha: f32,
    /// Every series and anime watched here: its episodes and its intro.
    shows: shows::Store,
    /// What the open file's name says: which episode of which show. `None` for a film.
    episode: Option<shows::Episode>,
    /// The open episode as TMDB knows it.
    show: Option<tmdb::ShowCard>,
    /// The file of the episode after this one, if it is on this computer.
    next_file: Option<(String, shows::Episode)>,
    /// Marking the intro: where it started.
    intro_mark: Option<f64>,
    /// "Skip intro" was used in this episode; it comes back with the next one.
    intro_skipped: bool,
    /// The next file opens paused at its start, waiting for the room.
    open_paused: bool,
    /// Home's library filter: films (0), series (1) or anime (2); `None` shows everything.
    library_tab: Option<usize>,
    /// The show open in the library, its season, and its episode files found on this computer.
    open_show: Option<(String, u32, std::collections::BTreeMap<(u32, u32), std::path::PathBuf>)>,
    /// The episode file after each finished one, looked up once for the library.
    next_cache: std::collections::HashMap<String, Option<(String, u32, u32)>>,
    /// Who started the room we are in (their network id): they wear the crown.
    room_host: Option<String>,
    /// The host of the room being rejoined, until we are in.
    pending_host: Option<String>,
    /// The window has been given its opening size.
    sized: bool,
    /// The film was on screen last frame, and whether we enlarged the window for it.
    film_window: (bool, bool),
    /// When the first frame was drawn: the opening moment plays from here.
    first_frame: Option<Instant>,
    /// Where Home draws its logo, so the opening mark can walk to it.
    home_logo: Option<egui::Rect>,
    /// Since when a room is being opened or found, how far its moment has come in, and
    /// since when it is leaving.
    connect_since: Option<Instant>,
    connect_shown: f32,
    connect_exit: Option<Instant>,
    /// When the room answered; whether it is a room of our own; when each friend was first shown.
    connect_joined: Option<Instant>,
    connect_created: bool,
    arrive_seen: std::collections::HashMap<String, Instant>,
    /// Where each person's face sits in the lobby, so arrivals can walk there.
    seat_spots: std::collections::HashMap<String, egui::Rect>,
    /// The try to open or find a room was cancelled: its late answer is not for us.
    ignore_join: bool,
    /// The three colours the identity page's doodles are showing now, gliding to the chosen ones.
    doodle_tint: Option<[[f32; 3]; 3]>,
    /// Since when film details are being looked up (for the placeholders), if they are.
    looking_up: Option<Instant>,
    /// Where the lobby's poster sits, and where the Next episode button sat, for the film to
    /// grow out of and shrink back into.
    poster_spot: Option<egui::Rect>,
    next_spot: Option<egui::Rect>,
    /// The film growing out of a rectangle as it comes on screen.
    film_reveal: Option<(Instant, egui::Rect)>,
    /// The film shrinking back into the poster on the way to the lobby.
    film_return: Option<Instant>,
    /// Held while this window uses the profile's lasting network key.
    _key_lock: Option<std::fs::File>,
    /// While set, we are paused by "Sync now" and resume at this moment.
    hold_until: Option<Instant>,
    /// Short notes over the video about what just happened in the room.
    toasts: ld::toast::Toasts,
    /// Our own id in the room.
    me: String,
    file: Option<LocalFile>,
    stage: Stage,
    ready: bool,
    start_sent: bool,

    ctx: egui::Context,
    tmdb_key: Option<String>,
    movie: Option<MovieCard>,
    /// The poster picture for `movie`, with the TMDB path it came from.
    poster: Option<(String, egui::TextureHandle)>,
    /// The wide still behind the lobby, with the TMDB path it came from.
    backdrop: Option<(String, egui::TextureHandle)>,
    fetch_tx: mpsc::Sender<Fetched>,
    fetch_rx: mpsc::Receiver<Fetched>,

    /// The subtitle file the room is sharing, if any.
    subtitle: Option<subs::Subtitle>,
    sub_inbox: subs::Inbox,
    /// (subtitle id, video path) the shared subtitles were last added to.
    sub_applied: Option<(u64, String)>,

    /// Private watch history, kept in a file on this computer.
    history: history::History,
    data_folder: Option<PathBuf>,
    last_record: Instant,
    /// True once the open file has actually been played, not just opened.
    watched: bool,
    confirm_clear: bool,
    history_posters: HashMap<String, Option<egui::TextureHandle>>,
    /// Where to jump once the file chosen with "Continue" has loaded.
    pending_seek: Option<f64>,

    prefs: Prefs,
    /// The settings the room shares (or, alone, the ones we'd create a room with).
    room: RoomSettings,
    /// True between pressing "Create room" and the room opening.
    creating: bool,
    /// How many saved chat messages each movie in the history has.
    chat_counts: HashMap<String, usize>,
    /// How many moments each film in the history has.
    moment_counts: HashMap<String, usize>,
    /// For automated tests: files to open at set times after launch, from
    /// LAMMA_AUTO_OPEN="seconds=path;seconds=path".
    auto_open: Vec<(f64, String)>,
    started: Instant,

    /// The movie we are fetching from friends, and who we fetch it from.
    fetch: Option<Fetching>,
    /// Friends we have already said we are sending the movie to.
    sending_to: Vec<String>,

    // --- the design system ---
    blur: Option<ld::glass::GlassBlur>,
    avatars: ld::avatar::AvatarKit,
    logo: ld::logo::Logo,
    /// Reactions rising over the film.
    floats: Vec<Float>,
    emoji: emoji::EmojiKit,
    /// The emoji panel in the chat is open, and on this tab.
    emoji_panel: bool,
    emoji_tab: usize,
    who: ld::who_pressed::WhoPressed,
    autohide: ld::autohide::AutoHide,
    motion: ld::motion::Motion,
    /// Everyone's character after the room's rule, by room id (ours under `my_key()`).
    identities: HashMap<String, Identity>,
    /// The identity the room last told us we were moved to.
    adjusted_told: Option<Identity>,
    page: Page,
    settings_section: usize,
    /// Alone: show the home screen even though a film is open.
    home: bool,
    tray_open: bool,
    show_keys: bool,
    /// Messages that arrived while the chat panel was closed.
    unread: usize,
    focus_chat: bool,
    /// Where the dock, room pill and chat button were last drawn.
    dock_rect: egui::Rect,
    pill_rect: egui::Rect,
    chat_button: egui::Rect,
    sub_lift: i64,
    /// Lines in the chat that say what happened in the room: (film time, text).
    desync_since: Option<Instant>,
    /// Which screen is showing, and since when (for the fade between screens).
    screen_key: u8,
    screen_since: Instant,
    art: art::Art,
    /// The chat box in the dock has the keyboard.
    dock_typing: bool,
    /// Put the keyboard in the dock's chat box as soon as it shows (Enter on the film).
    focus_dock: bool,
    /// Everyone seen in this room, by id, for the code to come back to it.
    room_people: BTreeMap<String, String>,
    /// Reactions pinned to seconds of the open film.
    moments: Vec<settings::Moment>,
    /// A reaction in the tray being held down: (which, since when, already pinned).
    tray_hold: Option<(usize, Instant, bool)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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

        // lamma [--profile NAME] [--name NAME] [--create | --join CODE] [--sub SUBTITLES] [FILE]
        // `--profile NAME` keeps a separate name, history and saved chat.
        let all_args: Vec<String> = std::env::args().collect();
        let profile = all_args.iter().position(|a| a == "--profile").and_then(|i| all_args.get(i + 1)).cloned();
        let data_folder = history::data_folder(profile.as_deref());
        let mut prefs = data_folder.as_deref().map(Prefs::load).unwrap_or_default();
        // This person's lasting network key: friends find them by it when they come back
        // to a room. It stays in this profile's data folder and is never sent anywhere.
        // Only one window at a time may use it: a second window on the same profile (two
        // windows on one computer, say) would otherwise be the same person on the network and
        // end up joining itself. That window gets a key of its own for this run, not saved.
        let key_lock = data_folder.as_deref().and_then(|folder| {
            let _ = std::fs::create_dir_all(folder);
            let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(folder.join("network-key.lock")).ok()?;
            lock.try_lock().ok().map(|()| lock)
        });
        let key = if key_lock.is_some() {
            data_folder.as_deref().and_then(|folder| {
                let file = folder.join("network-key");
                if let Ok(bytes) = std::fs::read(&file) {
                    return <[u8; 32]>::try_from(bytes.as_slice()).ok();
                }
                let fresh: [u8; 32] = rand::random();
                std::fs::write(&file, fresh).ok().map(|_| fresh)
            })
        } else {
            if std::env::var_os("LAMMA_DEBUG").is_some() {
                eprintln!("another window has this profile's network key; using a key just for this window");
            }
            Some(rand::random())
        };
        let wake = cc.egui_ctx.clone();
        let net = Net::start(move || wake.request_repaint(), key);
        if prefs.user_id.is_empty() {
            prefs.user_id = format!("{:016x}", rand::random::<u64>());
            if let Some(folder) = &data_folder {
                prefs.save(folder);
            }
        }
        if prefs.identity_since == 0 {
            // First launch: a character of your own, so a room doesn't open with everyone as the llama.
            use ld::identity::{Badge, Character};
            prefs.identity.character = Character::ALL[rand::random_range(0..Character::ALL.len())];
            prefs.identity.badge = Badge::ALL[rand::random_range(0..Badge::ALL.len())];
            prefs.identity_since = now_ms();
            if let Some(folder) = &data_folder {
                prefs.save(folder);
            }
        }
        prefs.ui_scale = prefs.ui_scale.clamp(0.8, 1.5);
        cc.egui_ctx.set_zoom_factor(prefs.ui_scale);
        let motion = ld::motion::Motion::detect().with_override(prefs.reduce_motion);
        let blur = cc.gl.clone().and_then(|gl| ld::glass::GlassBlur::new(gl).ok());
        let mut name = if prefs.name.is_empty() { std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_else(|_| "Me".into()) } else { prefs.name.clone() };
        let mut creating = false;
        let mut first_file = None;
        let mut first_subtitle = None;
        let mut link = Link::Solo;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--name" => name = args.next().unwrap_or(name),
                "--sub" => first_subtitle = args.next(),
                "--profile" => {
                    args.next();
                }
                "--create" => {
                    creating = true;
                    net.send(Cmd::Open { invite: None });
                    link = Link::Connecting;
                }
                "--join" => {
                    net.send(Cmd::Open { invite: args.next() });
                    link = Link::Connecting;
                }
                _ => first_file = Some(arg),
            }
        }

        let (fetch_tx, fetch_rx) = mpsc::channel();
        Self {
            player,
            pending_texture: pending,
            error,
            first_file,
            first_subtitle,
            chat_open: false,
            draft: String::new(),
            messages: Vec::new(),
            seeking: None,
            show_info: false,
            net,
            link,
            name,
            join_code: String::new(),
            members: BTreeMap::new(),
            last_presence: Instant::now(),
            net_error: None,
            copied: None,
            room_menu: None,
            controls_alpha: 1.0,
            shows: data_folder.as_deref().map(shows::Store::load).unwrap_or_default(),
            episode: None,
            show: None,
            next_file: None,
            intro_mark: None,
            intro_skipped: false,
            open_paused: false,
            library_tab: None,
            open_show: None,
            next_cache: Default::default(),
            room_host: None,
            pending_host: None,
            sized: false,
            film_window: (false, false),
            first_frame: None,
            home_logo: None,
            connect_since: None,
            connect_shown: 0.0,
            connect_exit: None,
            connect_joined: None,
            connect_created: false,
            arrive_seen: Default::default(),
            seat_spots: Default::default(),
            ignore_join: false,
            doodle_tint: None,
            looking_up: None,
            poster_spot: None,
            next_spot: None,
            film_reveal: None,
            film_return: None,
            _key_lock: key_lock,
            hold_until: None,
            toasts: ld::toast::Toasts::new(),
            me: String::new(),
            file: None,
            stage: Stage::Watching,
            ready: false,
            start_sent: false,
            ctx: cc.egui_ctx.clone(),
            tmdb_key: tmdb::read_key(),
            movie: None,
            poster: None,
            backdrop: None,
            fetch_tx,
            fetch_rx,
            subtitle: None,
            sub_inbox: subs::Inbox::default(),
            sub_applied: None,
            history: data_folder.as_deref().map(history::History::load).unwrap_or_default(),
            data_folder,
            last_record: Instant::now(),
            watched: false,
            confirm_clear: false,
            history_posters: HashMap::new(),
            pending_seek: None,
            room: RoomSettings { controller: None, ..prefs.room.clone() },
            prefs,
            creating,
            chat_counts: HashMap::new(),
            moment_counts: HashMap::new(),
            auto_open: std::env::var("LAMMA_AUTO_OPEN")
                .map(|list| list.split(';').filter_map(|item| item.split_once('=')).filter_map(|(at, path)| Some((at.trim().parse().ok()?, path.to_string()))).collect())
                .unwrap_or_default(),
            started: Instant::now(),
            fetch: None,
            sending_to: Vec::new(),
            blur,
            avatars: ld::avatar::AvatarKit::new(),
            logo: ld::logo::Logo::default(),
            floats: Vec::new(),
            emoji: emoji::EmojiKit::default(),
            emoji_panel: false,
            emoji_tab: 0,
            who: ld::who_pressed::WhoPressed::new(),
            autohide: ld::autohide::AutoHide::new(),
            motion,
            identities: HashMap::new(),
            adjusted_told: None,
            page: Page::Main,
            settings_section: 0,
            home: true,
            tray_open: false,
            show_keys: false,
            unread: 0,
            focus_chat: false,
            dock_rect: egui::Rect::NOTHING,
            pill_rect: egui::Rect::NOTHING,
            chat_button: egui::Rect::NOTHING,
            sub_lift: 0,
            desync_since: None,
            screen_key: 255,
            screen_since: Instant::now(),
            art: art::Art::default(),
            dock_typing: false,
            focus_dock: false,
            room_people: BTreeMap::new(),
            moments: Vec::new(),
            tray_hold: None,
        }
    }

    fn in_room(&self) -> bool {
        matches!(self.link, Link::InRoom { .. })
    }

    fn my_position(&self) -> Option<f64> {
        self.player.as_ref().and_then(|p| p.get_f64("time-pos"))
    }

    /// In a room but not yet in the movie.
    fn in_lobby(&self) -> bool {
        self.in_room() && self.stage != Stage::Watching
    }

    fn my_duration(&self) -> f64 {
        self.player.as_ref().and_then(|p| p.get_f64("duration")).unwrap_or(0.0)
    }

    fn send_presence(&mut self) {
        if !self.in_room() {
            return;
        }
        let paused = self.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let fetching = self.fetch.as_ref().filter(|f| !f.finished).map(|f| {
            let (done, size) = f.download.progress();
            (done * 100 / size.max(1)) as u8
        });
        let file = self.file.as_ref().map(|f| FileInfo { name: f.name.clone(), size: f.size, fingerprint: f.fingerprint.clone(), duration: self.my_duration(), fetching, sharing: self.prefs.share_file });
        self.net.send(Cmd::Send(Body::Presence {
            name: self.name.clone(),
            position: self.my_position(),
            paused,
            file,
            ready: self.ready,
            watching: self.stage == Stage::Watching,
            identity: self.prefs.identity,
            since_ms: self.prefs.identity_since,
        }));
        self.last_presence = Instant::now();
    }

    /// Open a video on this computer. In the lobby it waits, paused, for the
    /// room to start together.
    fn open_path(&mut self, path: &str) {
        if fetch::marker_path(std::path::Path::new(path)).exists() {
            self.toast("That film was only partly fetched. In a room with a friend who has it, press Fetch to finish it.".into());
            return;
        }
        // Close the book on whatever was playing before.
        self.record_history();
        self.next_cache.clear();
        self.watched = false;
        self.home = false;
        self.page = Page::Main;
        if let Some(old) = self.fetch.take() {
            old.download.cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
            old.download.wake();
        }
        let file = match LocalFile::open(path) {
            Ok(file) => file,
            Err(error) => {
                self.toast(format!("Could not open that file: {error}"));
                return;
            }
        };
        // Chat belongs to a movie. Opening a different movie puts the old
        // movie's chat away (it stays saved, if the room saves chat) and the
        // panel starts over for the new one. Lobby talk from before any movie
        // was chosen goes with the first movie picked.
        match &self.file {
            Some(old) if old.fingerprint != file.fingerprint => self.messages.clear(),
            Some(_) => {}
            None => self.messages.iter_mut().for_each(|m| m.movie = Some(file.fingerprint.clone())),
        }
        self.net.share.offer(Some((file.fingerprint.clone(), std::path::PathBuf::from(&file.path))));
        self.net.share.set_allowed(self.prefs.share_file);
        self.file = Some(file);
        self.persist_chat();
        // A series or anime episode, by its name; and the one after it, if it is here.
        self.episode = shows::parse(std::path::Path::new(path));
        self.show = None;
        self.next_file = self.episode.as_ref().and_then(|_| shows::next_after(std::path::Path::new(path))).map(|(p, e)| (p.to_string_lossy().into_owned(), e));
        self.intro_mark = None;
        self.intro_skipped = false;
        let wait = std::mem::take(&mut self.open_paused);
        if let Some(p) = &self.player {
            // Nothing plays alone: a file only starts by itself when it replaces the film a room is watching.
            p.load(path, self.in_room() && !self.in_lobby() && !wait);
        }
        self.ready = false;
        self.send_presence();
        self.look_up_movie();
        self.load_saved_chat();
        // Lamma is for watching together: opening a film opens a room, and it waits in the lobby.
        if matches!(self.link, Link::Solo) {
            self.create_room();
        }
    }

    /// The file most friends in the room have whole, and who has it.
    fn fetchable(&self) -> Option<(FileInfo, Vec<(String, String)>)> {
        let holders: Vec<(&String, &Member, &FileInfo)> = self.members.iter().filter_map(|(id, m)| Some((id, m, m.file.as_ref()?))).filter(|(_, m, f)| m.fresh() && f.fetching.is_none() && f.sharing).collect();
        let best = holders.iter().map(|h| h.2).max_by_key(|f| holders.iter().filter(|h| h.2.fingerprint == f.fingerprint).count())?;
        // Nothing to fetch if we already have that very file.
        let unfinished = self.fetch.as_ref().is_some_and(|f| !f.finished);
        if !unfinished && self.file.as_ref().is_some_and(|mine| mine.fingerprint == best.fingerprint) {
            return None;
        }
        let from = holders.iter().filter(|h| h.2.fingerprint == best.fingerprint).map(|h| (h.0.clone(), h.1.name.clone())).collect();
        Some((best.clone(), from))
    }

    /// Start (or pick up again) fetching the room's movie from friends.
    fn start_fetch(&mut self) {
        let Some((info, from)) = self.fetchable() else { return };
        let ids: Vec<iroh::EndpointId> = from.iter().filter_map(|(id, _)| id.parse().ok()).collect();
        // An unfinished fetch of this same movie carries on with the same file.
        let running = self.fetch.as_ref().filter(|f| f.download.fingerprint == info.fingerprint && !f.finished);
        let (download, providers) = match running {
            Some(f) => {
                *f.providers.lock().unwrap() = ids;
                (f.download.clone(), f.providers.clone())
            }
            None => {
                let folder = dirs::video_dir().or_else(|| self.data_folder.clone()).unwrap_or_else(std::env::temp_dir).join("Lamma");
                let folder = std::env::var_os("LAMMA_FETCH_FOLDER").map(PathBuf::from).unwrap_or(folder);
                let download = match fetch::Download::create(&folder, &info.name, info.size, &info.fingerprint) {
                    Ok(download) => download,
                    Err(error) => {
                        self.toast(format!("Could not make room for the film: {error}"));
                        return;
                    }
                };
                self.record_history();
                self.watched = false;
                if self.file.as_ref().is_some_and(|old| old.fingerprint != info.fingerprint) {
                    self.messages.clear();
                }
                self.net.share.offer(None);
                self.file = Some(LocalFile { path: download.path.to_string_lossy().into_owned(), name: download.name.clone(), size: info.size, fingerprint: info.fingerprint.clone() });
                // A fetched episode is an episode like any other: its show, its place in the
                // season, its intro. Keep the room's details if they are for this very episode.
                self.episode = shows::parse(&download.path).or_else(|| shows::parse(std::path::Path::new(&download.name)));
                let numbers = self.episode.as_ref().map(|e| (e.season, e.episode));
                if self.show.as_ref().is_some_and(|s| numbers.is_none_or(|(season, episode)| season.is_some_and(|n| n != s.season) || (season.is_some() && episode != s.episode))) {
                    self.show = None;
                }
                self.next_file = None;
                self.intro_mark = None;
                self.intro_skipped = false;
                if let Some(p) = &self.player {
                    p.load_fetching(download.clone(), !self.in_lobby());
                }
                if self.show.is_none() || self.movie.is_none() {
                    self.look_up_movie();
                }
                self.ready = false;
                self.load_saved_chat();
                let providers = std::sync::Arc::new(std::sync::Mutex::new(ids));
                self.fetch = Some(Fetching { download: download.clone(), providers: providers.clone(), finished: false });
                (download, providers)
            }
        };
        self.net.send(Cmd::Fetch { download, providers });
        let names: Vec<String> = from.into_iter().map(|(_, name)| name).collect();
        self.toast(format!("Fetching the film from {}", names.join(" and ")));
        self.send_presence();
    }

    /// Keep the list of friends we fetch from current, notice when the file
    /// is whole, and say so when a friend starts fetching from us.
    fn tend_fetch(&mut self) {
        let sent = self.net.share.sent();
        let new: Vec<String> = sent.keys().filter(|id| !self.sending_to.contains(id)).cloned().collect();
        for id in new {
            let name = self.members.get(&id).map_or("a friend".to_string(), |m| m.name.clone());
            self.toast(format!("Sending the film to {name}"));
            self.sending_to.push(id);
        }
        let Some(f) = &self.fetch else { return };
        if f.finished {
            return;
        }
        let holders: Vec<iroh::EndpointId> = self.members.iter().filter(|(_, m)| m.fresh() && m.file.as_ref().is_some_and(|file| file.fingerprint == f.download.fingerprint && file.fetching.is_none() && file.sharing)).filter_map(|(id, _)| id.parse().ok()).collect();
        *f.providers.lock().unwrap() = holders;
        if f.download.complete() {
            let path = f.download.path.clone();
            let whole = media::fingerprint(&path.to_string_lossy()).is_ok_and(|(_, found)| found == f.download.fingerprint);
            let fingerprint = f.download.fingerprint.clone();
            if let Some(f) = &mut self.fetch {
                f.finished = true;
            }
            if whole {
                self.net.share.offer(Some((fingerprint, path.clone())));
                self.net.share.set_allowed(self.prefs.share_file);
                self.toast(format!("The whole film has arrived. It is saved in {}", path.parent().map_or(String::new(), |p| p.display().to_string())));
            } else {
                self.toast("The fetched film does not match the friend's copy. Try fetching it again.".into());
            }
            self.send_presence();
        }
    }

    /// Note in the private history where we are in the movie.
    fn record_history(&mut self) {
        self.last_record = Instant::now();
        let (true, Some(folder), Some(file), Some(position)) = (self.watched, &self.data_folder, &self.file, self.my_position()) else { return };
        let from_name = media::title_from_name(&file.name);
        let (title, year) = match (&self.movie, &self.episode) {
            (Some(movie), _) => (movie.title.clone(), movie.year.clone()),
            (None, Some(ep)) => (ep.show.clone(), String::new()),
            (None, None) => {
                let (title, year) = media::split_year(&from_name);
                (title.to_string(), year.unwrap_or_default().to_string())
            }
        };
        let with: Vec<String> = if self.in_room() && self.stage == Stage::Watching {
            self.members.values().filter(|m| m.fresh() && m.watching).map(|m| m.name.clone()).collect()
        } else {
            Vec::new()
        };
        self.history.record(
            chrono::Utc::now().timestamp(),
            history::Now {
                fingerprint: &file.fingerprint,
                file_name: &file.name,
                path: &file.path,
                title: &title,
                year: &year,
                poster: self.movie.as_ref().and_then(|m| m.poster.as_deref()),
                duration: self.my_duration(),
                position,
                with: &with,
                episode: self.episode.as_ref().map(|ep| {
                    let (season, episode) = self.episode_numbers().unwrap_or((ep.season_or_one(), ep.episode));
                    history::EpisodeRef {
                        show: self.show_key().unwrap_or_default(),
                        show_title: self.show.as_ref().map_or(ep.show.clone(), |s| s.title.clone()),
                        season,
                        episode,
                        name: self.show.as_ref().map(|s| s.episode_name.clone()).unwrap_or_default(),
                        anime: self.show.as_ref().is_some_and(|s| s.anime),
                    }
                }),
            },
        );
        if let Err(error) = self.history.save(folder) {
            eprintln!("could not save watch history: {error}");
        }
    }

    /// Add a subtitle file from this computer and send it to everyone.
    fn share_subtitle(&mut self, path: &str) {
        match subs::Subtitle::from_file(path, "You") {
            Ok(subtitle) => {
                self.toast(format!("Subtitles added: {}", subtitle.name));
                self.subtitle = Some(subtitle);
                self.send_subtitle();
            }
            Err(error) => self.toast(error),
        }
    }

    fn send_subtitle(&self) {
        let (true, Some(subtitle)) = (self.in_room(), &self.subtitle) else { return };
        for (index, total, data) in subtitle.pieces() {
            self.net.send(Cmd::Send(Body::Subtitle { id: subtitle.id, name: subtitle.name.clone(), index, total, data }));
        }
    }

    /// Give the shared subtitles to the player once a video is loaded, and
    /// again whenever the video changes.
    fn apply_subtitle(&mut self) {
        let (Some(subtitle), Some(p)) = (&self.subtitle, &self.player) else { return };
        let (Some(video), true) = (p.get_string("path"), p.get_f64("duration").is_some()) else { return };
        let wanted = (subtitle.id, video);
        if self.sub_applied.as_ref() != Some(&wanted) && p.add_subtitle(&subtitle.path.to_string_lossy(), &subtitle.name) {
            self.sub_applied = Some(wanted);
        }
    }

    fn subtitle_dialog(&mut self) {
        let picked = rfd::FileDialog::new().add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub"]).pick_file();
        if let Some(path) = picked {
            self.share_subtitle(&path.to_string_lossy());
        }
    }

    /// Ask TMDB about the open file, in the background. Needs a key.
    fn look_up_movie(&mut self) {
        let (Some(key), Some(file)) = (self.tmdb_key.clone(), &self.file) else { return };
        let asked = media::title_from_name(&file.name);
        let (tx, ctx) = (self.fetch_tx.clone(), self.ctx.clone());
        self.looking_up = Some(Instant::now());
        if let Some(ep) = self.episode.clone() {
            // An episode: look the show up, not a film of that name.
            self.movie = None;
            self.poster = None;
            self.backdrop = None;
            std::thread::spawn(move || {
                let found = tmdb::lookup_show(&key, &ep.show, ep.season, ep.episode);
                let _ = tx.send(Fetched::Show { asked: ep.show, found });
                ctx.request_repaint();
            });
            return;
        }
        std::thread::spawn(move || {
            let (title, year) = media::split_year(&asked);
            let found = tmdb::lookup(&key, title, year);
            let _ = tx.send(Fetched::Movie { asked: asked.clone(), found });
            ctx.request_repaint();
        });
    }

    fn set_movie(&mut self, card: MovieCard) {
        let wanted = card.poster.clone();
        let still = card.backdrop.clone();
        self.movie = Some(card);
        if self.backdrop.as_ref().map(|(path, _)| path) != still.as_ref() {
            self.backdrop = None;
            if let Some(path) = still {
                let (tx, ctx) = (self.fetch_tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    // Decode here: a 1280 px picture would stall a frame.
                    let image = tmdb::backdrop(&path).ok().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|picture| {
                        let rgba = picture.to_rgba8();
                        egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba)
                    });
                    let _ = tx.send(Fetched::Backdrop { path, image });
                    ctx.request_repaint();
                });
            }
        }
        if self.poster.as_ref().map(|(path, _)| path) == wanted.as_ref() {
            return;
        }
        self.poster = None;
        if let Some(path) = wanted {
            let (tx, ctx) = (self.fetch_tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let bytes = tmdb::poster(&path);
                let _ = tx.send(Fetched::Poster { path, bytes });
                ctx.request_repaint();
            });
        }
    }

    fn poll_fetched(&mut self) {
        while let Ok(fetched) = self.fetch_rx.try_recv() {
            if matches!(fetched, Fetched::Movie { .. } | Fetched::Show { .. }) {
                self.looking_up = None;
            }
            match fetched {
                Fetched::Movie { found: Ok(Some(card)), .. } => {
                    if self.in_room() {
                        self.net.send(Cmd::Send(Body::Movie(card.clone())));
                    }
                    self.set_movie(card);
                }
                Fetched::Movie { asked, found: Ok(None) } => self.toast(format!("TMDB has no match for \"{asked}\"")),
                Fetched::Show { found: Ok(Some(card)), .. } => {
                    if self.in_room() {
                        self.net.send(Cmd::Send(Body::Show(card.clone())));
                    }
                    self.set_show(card);
                }
                Fetched::Show { asked, found: Ok(None) } => self.toast(format!("TMDB has no series called \"{asked}\"")),
                Fetched::Show { found: Err(error), .. } => self.toast(error),
                Fetched::Movie { found: Err(error), .. } => self.toast(error),
                Fetched::Poster { path, bytes: Ok(bytes) } => {
                    // Only keep it if it is still the poster we want.
                    let wanted = self.movie.as_ref().and_then(|m| m.poster.as_ref()) == Some(&path);
                    if let Some(folder) = &self.data_folder {
                        // Keep a copy so the watch history can show it later.
                        let file = history::poster_file(folder, &path);
                        if let Some(parent) = file.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(file, &bytes);
                    }
                    if let (true, Ok(picture)) = (wanted, image::load_from_memory(&bytes)) {
                        let rgba = picture.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                        self.poster = Some((path, self.ctx.load_texture("poster", pixels, egui::TextureOptions::LINEAR)));
                    }
                }
                Fetched::Poster { bytes: Err(error), .. } => self.toast(format!("Poster: {error}")),
                Fetched::Backdrop { path, image } => {
                    let wanted = self.movie.as_ref().and_then(|m| m.backdrop.as_ref()) == Some(&path);
                    if let (true, Some(image)) = (wanted, image) {
                        self.backdrop = Some((path, self.ctx.load_texture("backdrop", image, egui::TextureOptions::LINEAR)));
                    }
                }
            }
        }
    }

    /// Handle everything the network thread reported since the last frame.
    fn poll_net(&mut self) {
        while let Ok(event) = self.net.events.try_recv() {
            match event {
                NetEvent::Joined { .. } if self.ignore_join => {}
                NetEvent::Joined { me, invite } => {
                    println!("invite: {invite}");
                    if std::env::var_os("LAMMA_DEBUG").is_some() {
                        eprintln!("[{}] my id {me}", self.name);
                    }
                    self.link = Link::InRoom { invite };
                    self.me = me;
                    // Whoever opens a new room is its host; a rejoined room keeps the one it had.
                    self.room_host = if self.creating { Some(self.me.clone()) } else { self.pending_host.take() };
                    self.net_error = None;
                    self.toasts.resolve("net");
                    self.home = false;
                    self.page = Page::Main;
                    self.room_people.clear();
                    self.unread = 0;
                    // Everyone enters a room through the lobby, paused, even if a
                    // movie was playing here. That way nobody is ever playing on
                    // their own inside a room: people start together, or use
                    // "Join the movie" to fall in with those already watching.
                    self.record_history();
                    self.set_paused(true);
                    self.stage = Stage::Lobby;
                    self.ready = false;
                    self.start_sent = false;
                    // Our own room starts with the settings we last chose; a room
                    // we join tells us its settings when the others greet us.
                    self.room = if std::mem::take(&mut self.creating) {
                        let only_me = self.prefs.room.controller.is_some().then(|| self.me.clone());
                        RoomSettings { controller: only_me, rev: 1, ..self.prefs.room.clone() }
                    } else {
                        RoomSettings::default()
                    };
                    self.prefs.name = self.name.clone();
                    self.save_prefs();
                    // A room starts with an empty chat panel; if it saves chat,
                    // the open movie's earlier chat is brought back.
                    self.messages.clear();
                    self.load_saved_chat();
                    self.send_presence();
                    self.remember_room();
                }
                NetEvent::Linked => self.send_presence(),
                NetEvent::Rtt { peer, ms } => {
                    if let Some(m) = self.members.get_mut(&peer) {
                        m.rtt = Some(m.rtt.map_or(ms, |old| old * 0.7 + ms * 0.3));
                    }
                }
                NetEvent::Message { from, body, at } => match body {
                    Body::Presence { name, position, paused, file, ready, watching, identity, since_ms } => {
                        let known = self.members.contains_key(&from);
                        let m = self.members.entry(from.clone()).or_insert(Member { name: String::new(), claim: identity, since_ms, joined: Instant::now(), last_seen: at, rtt: None, position: None, paused: true, file: None, ready: false, watching: false });
                        m.file = file;
                        m.claim = identity;
                        m.since_ms = since_ms;
                        m.ready = ready;
                        m.watching = watching;
                        m.name = name;
                        m.last_seen = at;
                        m.position = position;
                        m.paused = paused;
                        if !known {
                            // People who were here before us did not "join": the arrival screen shows them.
                            if self.connect_since.is_none() {
                                self.toasts.about(identity, format!("{} joined", self.members[&from].name));
                            }
                            self.room_people.insert(from.clone(), self.members[&from].name.clone());
                            self.remember_room();
                            // Introduce ourselves to the newcomer right away,
                            // and tell them what we're watching.
                            self.send_presence();
                            if let Some(card) = &self.show {
                                self.net.send(Cmd::Send(Body::Show(card.clone())));
                            } else if let Some(card) = &self.movie {
                                self.net.send(Cmd::Send(Body::Movie(card.clone())));
                            }
                            if let Some(intro) = self.intro() {
                                self.net.send(Cmd::Send(Body::Intro { start: intro.start, length: intro.length }));
                            }
                            if let Some(host) = &self.room_host {
                                self.net.send(Cmd::Send(Body::Host { id: host.clone() }));
                            }
                            self.send_subtitle();
                            if self.room.rev > 0 {
                                self.net.send(Cmd::Send(Body::Settings(self.room.clone())));
                            }
                        }
                    }
                    Body::Settings(theirs) => {
                        if self.room.is_older_than(&theirs, &self.me, &from) {
                            let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                            self.adopt_room(theirs, &who);
                        }
                    }
                    Body::Chat { id, author, text, movie_time, at } => {
                        let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                        let identity = self.identity_of(&from);
                        if !self.chat_open {
                            self.unread += 1;
                            if !self.player_showing() || self.page != Page::Main {
                                let words: String = text.chars().map(|c| if emoji::is_sticker(c) { '·' } else { c }).take(90).collect();
                                self.toasts.about(identity, format!("{who}: {words}"));
                            }
                        }
                        self.add_message(Message {
                            who,
                            identity,
                            text,
                            movie_time,
                            local_time: wall_clock(),
                            at,
                            id,
                            mine: author == self.prefs.user_id,
                            author,
                            movie: self.file.as_ref().map(|f| f.fingerprint.clone()),
                            earlier: false,
                            sent: Instant::now(),
                            overlay: !self.chat_open,
                        });
                    }
                    Body::Reaction { sticker } => {
                        let who = self.members.get(&from).map_or(String::new(), |m| m.name.clone());
                        let character = self.identity_of(&from).character;
                        self.float(who, character, sticker);
                    }
                    Body::Moment { id, at, sticker } => {
                        let Some(file) = &self.file else { continue };
                        let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                        let identity = self.identity_of(&from);
                        let moment = settings::Moment { id, at, sticker: sticker.clone(), who: who.clone(), character: identity.character, when: chrono::Utc::now().timestamp() };
                        if let Some(folder) = &self.data_folder {
                            settings::save_moment(folder, &file.fingerprint, &moment);
                        }
                        if !self.moments.iter().any(|m| m.id == id) {
                            self.moments.push(moment);
                        }
                        self.float(who.clone(), identity.character, sticker);
                        self.toasts.about(identity, format!("{who} pinned a moment at {}", clock(at)));
                    }
                    Body::Bye => {
                        if let Some(m) = self.members.remove(&from) {
                            let identity = self.identity_of(&from);
                            self.toasts.about(identity, format!("{} left", m.name));
                        }
                    }
                    Body::Movie(card) => {
                        if self.episode.is_none() {
                            self.set_movie(card);
                        }
                    }
                    Body::Show(card) => {
                        self.looking_up = None;
                        self.set_show(card);
                    }
                    Body::Host { id } => {
                        // The host's own word wins; anyone else's fills a gap.
                        if (id == from || self.room_host.is_none()) && self.room_host.as_ref() != Some(&id) {
                            self.room_host = Some(id);
                            self.remember_room();
                        }
                    }
                    Body::Intro { start, length } => {
                        let intro = shows::Intro { start, length };
                        if self.episode.is_some() && self.intro() != Some(intro) && length >= 5.0 {
                            self.save_intro(Some(intro));
                            let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                            let identity = self.identity_of(&from);
                            self.toasts.about(identity, format!("{who} marked the intro ({})", clock(length)));
                        }
                    }
                    Body::SkipIntro { position } => {
                        if self.room.controller.as_ref().is_some_and(|c| *c != from) || self.stage != Stage::Watching {
                            continue;
                        }
                        if let Some(m) = self.members.get_mut(&from) {
                            m.position = Some(position);
                            m.last_seen = at;
                        }
                        if let Some(p) = &self.player {
                            p.seek_to(position);
                        }
                        if self.hold_until.take().is_some() {
                            self.set_paused(false);
                        }
                        self.intro_skipped = true;
                        let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                        let identity = self.identity_of(&from);
                        self.toasts.about(identity, format!("{who} skipped the intro"));
                    }
                    Body::NextEpisode { season, episode } => {
                        if self.room.controller.as_ref().is_some_and(|c| *c != from) {
                            continue;
                        }
                        let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                        self.follow_to_episode(season, episode, &who, &from);
                    }
                    Body::Subtitle { id, name, index, total, data } => {
                        if self.subtitle.as_ref().is_some_and(|s| s.id == id) {
                            continue;
                        }
                        let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                        match self.sub_inbox.add(id, &name, index, total, data, &who) {
                            Some(Ok(subtitle)) => {
                                self.toast(format!("{who} shared subtitles: {}", subtitle.name));
                                self.subtitle = Some(subtitle);
                            }
                            Some(Err(error)) => self.toast(error),
                            None => {}
                        }
                    }
                    Body::Start { position } => {
                        let travel = self.members.get(&from).and_then(|m| m.rtt).unwrap_or(0.0) / 2000.0;
                        self.begin_countdown(position, self.countdown().saturating_sub(Duration::from_secs_f32(travel)));
                    }
                    Body::Play | Body::Pause | Body::Seek { .. } | Body::SyncNow => {
                        // What they did also tells us where they are now.
                        if let Some(m) = self.members.get_mut(&from) {
                            let moving = if m.paused { 0.0 } else { m.last_seen.elapsed().as_secs_f64() };
                            match &body {
                                Body::Pause => (m.position, m.paused) = (m.position.map(|p| p + moving), true),
                                Body::Play => (m.position, m.paused) = (m.position.map(|p| p + moving), false),
                                Body::Seek { position } => m.position = Some(*position),
                                _ => {}
                            }
                            if !matches!(body, Body::SyncNow) {
                                m.last_seen = at;
                            }
                        }
                        let (who, they_watch) = self.members.get(&from).map_or(("Someone".to_string(), true), |m| (m.name.clone(), m.watching));
                        // The lobby and the movie don't steer each other, except
                        // that people in the lobby move to the same spot together.
                        let i_watch = self.stage == Stage::Watching;
                        // If the room has one person steering, only they can play, pause and seek.
                        let allowed = matches!(body, Body::SyncNow) || self.room.controller.as_ref().is_none_or(|c| *c == from);
                        if !allowed {
                            continue;
                        }
                        if (i_watch && they_watch) || (self.stage == Stage::Lobby && !they_watch && matches!(body, Body::Seek { .. })) {
                            let identity = self.identity_of(&from);
                            self.remote_control(&who, identity, body);
                        }
                    }
                    Body::Ping | Body::Pong { .. } => {}
                },
                NetEvent::Error(error) => {
                    self.toasts.error("net", error.clone());
                    self.net_error = Some(error);
                }
                NetEvent::Left => {
                    if std::mem::take(&mut self.ignore_join) {
                        // The cancelled try has wound down; nothing of ours to tidy.
                        continue;
                    }
                    self.room = RoomSettings { controller: None, ..self.prefs.room.clone() };
                    self.link = Link::Solo;
                    self.members.clear();
                    self.stage = Stage::Watching;
                    self.ready = false;
                    self.messages.clear();
                    self.sending_to.clear();
                    self.toasts.resolve("desync");
                    self.unread = 0;
                    // Leaving a room lands on the home screen, with the film waiting.
                    self.set_paused(true);
                    self.chat_open = false;
                    self.tray_open = false;
                    self.chat_counts.clear();
                    self.room_host = None;
                    self.home = true;
                    self.load_saved_chat();
                }
            }
        }
        if self.in_room() {
            if self.last_presence.elapsed() >= Duration::from_secs(1) {
                self.send_presence();
                if std::env::var_os("LAMMA_DEBUG").is_some() {
                    let all: Vec<String> = self.positions().iter().map(|(n, p, paused)| format!("{n}={p:.2}{}", if *paused { "(paused)" } else { "" })).collect();
                    eprintln!("[{}] {}", self.name, all.join(" "));
                }
            }
            // Someone silent for this long has closed the app or lost power.
            self.members.retain(|_, m| m.last_seen.elapsed() < Duration::from_secs(30));
            self.maybe_start();
        }
    }

    /// When everyone in the lobby is ready, one member (the one with the
    /// lowest id, so exactly one) tells the room to start.
    fn maybe_start(&mut self) {
        if self.stage != Stage::Lobby || !self.ready || self.start_sent || self.file.is_none() {
            return;
        }
        let waiting: Vec<&Member> = self.members.values().filter(|m| m.fresh() && !m.watching).collect();
        let everyone_ready = !waiting.is_empty() && waiting.iter().all(|m| m.ready && m.file.is_some());
        let i_lead = self.members.iter().filter(|(_, m)| m.fresh() && !m.watching).all(|(id, _)| self.me < *id);
        if everyone_ready && i_lead {
            // Start from whoever is furthest into the movie, so someone who
            // resumed with "Continue" brings the room to that spot.
            let position = waiting.iter().filter_map(|m| m.position).fold(self.my_position().unwrap_or(0.0), f64::max);
            self.net.send(Cmd::Send(Body::Start { position }));
            self.start_sent = true;
            self.begin_countdown(position, self.countdown());
        }
    }

    fn begin_countdown(&mut self, position: f64, delay: Duration) {
        if self.stage != Stage::Lobby {
            return;
        }
        if let Some(p) = &self.player {
            p.seek_to(position);
        }
        self.set_paused(true);
        self.stage = Stage::Countdown { at: Instant::now() + delay };
        self.send_presence();
    }

    /// How a friend's copy of the movie compares with ours.
    fn copy_check(&self, theirs: Option<&FileInfo>) -> (String, Color32) {
        match (&self.file, theirs) {
            (_, None) => ("No file yet".into(), DIM),
            (None, Some(f)) => (format!("Has {}", media::size_text(f.size)), DIM),
            (_, Some(f)) if f.fetching.is_some() => (format!("Fetching · {}%", f.fetching.unwrap_or(0)), WARN),
            (Some(mine), Some(f)) if mine.fingerprint == f.fingerprint => ("Same file as yours".into(), GOOD),
            (Some(_), Some(f)) if f.duration > 0.0 && (f.duration - self.my_duration()).abs() < 2.0 => ("Different copy, same length".into(), WARN),
            (Some(_), Some(_)) => ("Different file from yours".into(), color::BAD),
        }
    }

    fn toast(&mut self, text: String) {
        if std::env::var_os("LAMMA_DEBUG").is_some() {
            eprintln!("[{}] {text}", self.name);
        }
        self.toasts.info(text);
    }

    fn set_paused(&self, paused: bool) {
        if let Some(p) = &self.player {
            let _ = p.mpv.set_property("pause", paused);
        }
    }

    /// Play, pause, seek or sync pressed by someone else in the room.
    fn remote_control(&mut self, who: &str, identity: Identity, body: Body) {
        use ld::who_pressed::Control;
        let control = match body {
            Body::Play => {
                self.hold_until = None;
                self.set_paused(false);
                Some(Control::Play)
            }
            Body::Pause => {
                self.hold_until = None;
                self.set_paused(true);
                Some(Control::Pause)
            }
            Body::Seek { position } => {
                let step = self.my_position().map(|mine| position - mine);
                if let Some(p) = &self.player {
                    p.seek_to(position);
                }
                if self.hold_until.take().is_some() {
                    self.set_paused(false);
                }
                Some(match step {
                    Some(d) if (d + 10.0).abs() < 1.5 => Control::Back10,
                    Some(d) if (d - 10.0).abs() < 1.5 => Control::Forward10,
                    _ => Control::Seek,
                })
            }
            Body::SyncNow => {
                self.who.record(Control::Sync, who, Some(identity));
                self.autohide.wake();
                self.sync_now(Some((who, identity)));
                None
            }
            _ => None,
        };
        if let Some(control) = control {
            let mut line = self.who.record(control, who, Some(identity));
            if let (Control::Seek, Some(position)) = (control, self.my_position()) {
                line = format!("{who} jumped to {}", clock(position));
            }
            if std::env::var_os("LAMMA_DEBUG").is_some() {
                eprintln!("[{}] {line}", self.name);
            }
            self.toasts.about(identity, line);
            self.autohide.wake();
        }
    }

    /// Something the person at this computer did. In a room it applies to everyone.
    fn act(&mut self, act: Act) {
        if matches!(act, Act::TogglePause | Act::Seek(_)) && !self.in_lobby() && !self.can_control() {
            let who = self.room.controller.as_ref().and_then(|id| self.members.get(id)).map_or("one person".to_string(), |m| m.name.clone());
            self.toast(format!("Only {who} can play, pause and seek in this room"));
            return;
        }
        match act {
            Act::TogglePause if self.in_lobby() => {
                self.toast("The film starts when everyone is ready".into());
            }
            Act::ToggleReady => {
                let enough = self.fetch.as_ref().is_none_or(|f| f.finished || f.download.playable());
                self.ready = !self.ready && self.file.is_some() && enough;
                self.send_presence();
            }
            Act::Fetch => self.start_fetch(),
            Act::JoinMovie => {
                // Jump to whoever is furthest along. Play if anyone is playing;
                // stay paused if the room is paused.
                let watching: Vec<(f64, bool)> = self.members.values().filter(|m| m.fresh() && m.watching).filter_map(|m| Some((m.position_now()?, m.paused))).collect();
                let furthest = watching.iter().map(|w| w.0).fold(f64::NEG_INFINITY, f64::max);
                if let (true, Some(p)) = (furthest.is_finite(), &self.player) {
                    p.seek_to(furthest);
                    self.set_paused(watching.iter().all(|w| w.1));
                }
                self.stage = Stage::Watching;
                self.ready = false;
                self.send_presence();
            }
            Act::TogglePause => {
                let Some(p) = &self.player else { return };
                let pause = !p.get_bool("pause");
                self.hold_until = None;
                self.set_paused(pause);
                if self.in_room() {
                    self.net.send(Cmd::Send(if pause { Body::Pause } else { Body::Play }));
                    self.send_presence();
                }
            }
            Act::Seek(position) => {
                let Some(p) = &self.player else { return };
                let position = position.max(0.0);
                p.seek_to(position);
                if self.in_room() {
                    self.net.send(Cmd::Send(Body::Seek { position }));
                }
            }
            Act::SyncNow => {
                if self.in_lobby() {
                    return;
                }
                if self.in_room() {
                    self.net.send(Cmd::Send(Body::SyncNow));
                }
                self.sync_now(None);
            }
        }
    }

    /// Where every member with a video is right now, by our best estimate:
    /// (name, position, paused). Includes us, as "You".
    fn positions(&self) -> Vec<(String, f64, bool)> {
        let Some(mine) = self.my_position() else { return Vec::new() };
        if self.stage != Stage::Watching {
            return Vec::new();
        }
        let paused = self.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let mut all = vec![("You".to_string(), mine, paused)];
        for m in self.members.values() {
            if let (true, Some(position)) = (m.fresh() && m.watching, m.position_now()) {
                all.push((m.name.clone(), position, m.paused));
            }
        }
        all
    }

    /// "Sync now": no slowing down or speeding up. Whoever is ahead pauses for
    /// exactly their lead, so the others catch up without anyone jumping.
    /// Only if people are very far apart does everyone jump to the same spot.
    /// Every member runs this for themselves when the button is pressed.
    fn sync_now(&mut self, pressed_by: Option<(&str, Identity)>) {
        let who = pressed_by.map_or("You", |p| p.0);
        let all = self.positions();
        if self.hold_until.is_some() {
            return;
        }
        if all.len() < 2 {
            if pressed_by.is_none() {
                self.toast("Nobody else is in the film yet".into());
            }
            return;
        }
        let spot = |m: &(String, f64, bool)| sync::Spot { position: m.1, paused: m.2 };
        let others: Vec<sync::Spot> = all[1..].iter().map(spot).collect();
        let behind = all.iter().min_by(|a, b| a.1.total_cmp(&b.1)).expect("not empty").0.clone();
        let ahead = all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).expect("not empty").0.clone();
        match sync::decide(spot(&all[0]), &others) {
            sync::Step::Stay => self.toast(format!("{who} pressed Sync")),
            sync::Step::Play => {
                self.set_paused(false);
                self.toast(format!("{who} pressed Sync: playing"));
            }
            sync::Step::Hold(lead) => {
                self.set_paused(true);
                self.hold_until = Some(Instant::now() + Duration::from_secs_f64(lead));
                self.toast(format!("{who} pressed Sync: waiting {lead:.1} s for {behind}"));
            }
            sync::Step::LineUp(to) => {
                if let Some(p) = &self.player {
                    p.seek_to(to);
                }
                self.toast(format!("{who} pressed Sync: lined up at {}", clock(to)));
            }
            sync::Step::Jump { to, play } => {
                if let (true, Some(p)) = ((to - all[0].1).abs() > 0.3, &self.player) {
                    p.seek_to(to);
                }
                self.set_paused(!play);
                self.toast(format!("{who} pressed Sync: everyone joins {ahead} at {}", clock(to)));
            }
        }
        self.send_presence();
    }

    /// Send a reaction to the room and show it here.
    fn react(&mut self, sticker: Sticker) {
        if self.in_room() {
            self.net.send(Cmd::Send(Body::Reaction { sticker: sticker.clone() }));
        }
        let character = self.my_identity().character;
        self.float(String::new(), character, sticker);
    }

    /// Start a reaction rising over the film, at a random spot.
    fn float(&mut self, who: String, character: ld::identity::Character, sticker: Sticker) {
        let sticker = match sticker {
            // Only emoji we have a picture for; anything else from the room is dropped.
            Sticker::Emoji(e) if e.len() <= 64 && emoji::known(&emoji::key_of(&e)) => Sticker::Emoji(emoji::key_of(&e)),
            Sticker::Emoji(_) => return,
            character => character,
        };
        self.floats.push(Float { who, character, sticker, born: Instant::now(), x: rand::random::<f32>(), sway: rand::random::<f32>() * std::f32::consts::TAU, drift: rand::random::<f32>() - 0.5 });
        if self.floats.len() > 60 {
            self.floats.remove(0);
        }
    }

    /// The twelve reactions on offer over the film, as characters or as emoji.
    fn tray_stickers(&self) -> Vec<Sticker> {
        if self.prefs.emoji_noto {
            emoji_sets::TRAY.iter().map(|e| Sticker::Emoji(emoji::key_of(e))).collect()
        } else {
            ld::identity::Reaction::ALL.iter().map(|r| Sticker::Character(*r)).collect()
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

    fn countdown(&self) -> Duration {
        // Even with the countdown off, a short beat lets every screen settle on the same frame.
        Duration::from_secs(u64::from(self.room.countdown)).max(Duration::from_millis(600))
    }

    /// The key our own character is filed under: the room id, or "me" alone.
    fn my_key(&self) -> String {
        if self.me.is_empty() { "me".to_string() } else { self.me.clone() }
    }

    fn my_identity(&self) -> Identity {
        self.identities.get(&self.my_key()).copied().unwrap_or(self.prefs.identity)
    }

    /// A member's character after the room's rule.
    fn identity_of(&self, member: &str) -> Identity {
        self.identities.get(member).copied().or_else(|| self.members.get(member).map(|m| m.claim)).unwrap_or_default()
    }

    /// Run the room's rule over everyone's wishes. Every app gets the same answer.
    fn resolve_identities(&mut self) {
        use ld::identity::Claim;
        let mine = self.my_key();
        let mut claims = vec![Claim { member: mine.clone(), identity: self.prefs.identity, since_ms: self.prefs.identity_since }];
        claims.extend(self.members.iter().map(|(id, m)| Claim { member: id.clone(), identity: m.claim, since_ms: m.since_ms }));
        let resolved = ld::identity::resolve(&claims, self.room.one_character);
        let me = resolved.iter().find(|r| r.member == mine).map(|r| (r.identity, r.adjusted));
        self.identities = resolved.into_iter().map(|r| (r.member, r.identity)).collect();
        match me {
            Some((got, true)) if self.adjusted_told != Some(got) => {
                self.adjusted_told = Some(got);
                let want = self.prefs.identity;
                let text = if want.character != got.character {
                    format!("{} was taken, so you're {} here", want.character.label(), got.character.label())
                } else {
                    format!("{} {} was taken, so you're {} here", want.badge.label(), want.character.label(), got.badge.label().to_lowercase())
                };
                self.toast(text);
            }
            Some((_, false)) => self.adjusted_told = None,
            _ => {}
        }
    }

    /// Pick a new character, colour or face, and tell the room.
    fn set_identity(&mut self, identity: Identity) {
        if identity == self.prefs.identity {
            return;
        }
        // Only a new character or colour is a new claim; a new face keeps your place in line.
        if (identity.character, identity.badge) != (self.prefs.identity.character, self.prefs.identity.badge) {
            self.prefs.identity_since = now_ms();
        }
        self.prefs.identity = identity;
        self.save_prefs();
        self.resolve_identities();
        if self.in_room() {
            self.send_presence();
        }
    }

    /// A stand-in character for someone we only know from saved chat.
    fn identity_for_author(&self, author: &str) -> Identity {
        if author == self.prefs.user_id {
            return self.my_identity();
        }
        use ld::identity::{Badge, Character, Face};
        let n = author.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(usize::from(b)));
        Identity { character: Character::ALL[n % Character::ALL.len()], badge: Badge::ALL[(n / 20) % Badge::ALL.len()], face: Face::Happy }
    }

    fn create_room(&mut self) {
        self.pending_host = None;
        self.net_error = None;
        self.toasts.resolve("net");
        self.creating = true;
        self.net.send(Cmd::Open { invite: None });
        self.link = Link::Connecting;
    }

    /// Keep the code to come back to this room, with everyone who has been in it.
    fn remember_room(&mut self) {
        let Link::InRoom { invite } = &self.link else { return };
        let ids: Vec<String> = self.room_people.keys().cloned().collect();
        let Some(code) = net::rejoin_code(invite, &ids) else { return };
        let title = self.movie.as_ref().map(|m| m.title.clone()).or_else(|| self.file.as_ref().map(|f| media::title_from_name(&f.name))).unwrap_or_default();
        let with: Vec<String> = self.room_people.values().cloned().collect();
        let last = settings::LastRoom { code, title, with, at: chrono::Utc::now().timestamp(), host: self.room_host.clone() };
        if self.prefs.last_room.as_ref().is_none_or(|old| (&old.code, &old.title, &old.with, &old.host) != (&last.code, &last.title, &last.with, &last.host)) {
            self.prefs.last_room = Some(last);
            self.save_prefs();
        }
    }

    /// Back to the last room: whoever is already there is found again.
    fn rejoin_room(&mut self) {
        if let Some(last) = &self.prefs.last_room {
            self.join_code = last.code.clone();
            let host = last.host.clone();
            self.join_room();
            self.pending_host = host;
        }
    }

    /// Open a film from the history at a spot, and start a room with it.
    fn resume_together(&mut self, path: &str, position: f64) {
        self.open_path(path);
        if self.file.is_some() {
            self.pending_seek = (position > 0.0).then_some(position);
            self.toast("Opening a room at your spot. Send the invite; everyone starts there.".into());
        }
    }

    /// Pin a reaction to this second of the film, for everyone in the room.
    fn pin_moment(&mut self, sticker: Sticker) {
        let (Some(at), Some(file)) = (self.my_position(), &self.file) else { return };
        let moment = settings::Moment { id: rand::random(), at, sticker: sticker.clone(), who: self.name.clone(), character: self.my_identity().character, when: chrono::Utc::now().timestamp() };
        if let Some(folder) = &self.data_folder {
            settings::save_moment(folder, &file.fingerprint, &moment);
        }
        if self.in_room() {
            self.net.send(Cmd::Send(Body::Moment { id: moment.id, at, sticker: sticker.clone() }));
        }
        self.moments.push(moment);
        let character = self.my_identity().character;
        self.float(String::new(), character, sticker);
        self.toasts.success(format!("Moment pinned at {}. It stays on the bar for next time.", clock(at)));
    }

    fn join_room(&mut self) {
        let code = std::mem::take(&mut self.join_code);
        if code.trim().is_empty() {
            return;
        }
        self.net_error = None;
        self.toasts.resolve("net");
        self.net.send(Cmd::Open { invite: Some(code.trim().to_string()) });
        self.link = Link::Connecting;
    }

    fn leave_room(&mut self) {
        self.record_history();
        self.net.send(Cmd::Leave);
    }

    fn copy_invite(&mut self, from: u8) {
        if let Link::InRoom { invite } = &self.link {
            self.ctx.copy_text(invite.clone());
            self.copied = Some((Instant::now(), from));
            if from > 2 {
                self.toasts.success("Invite copied. Send it to your friends.");
            }
        }
    }

    /// How far the "copied" slide has gone for this control, while it shows.
    fn copied_at(&self, from: u8) -> Option<Instant> {
        self.copied.filter(|(at, which)| *which == from && at.elapsed() < Duration::from_millis(2200)).map(|(at, _)| at)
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

    fn toggle_mute(&self) {
        if let Some(p) = &self.player {
            let _ = p.mpv.set_property("mute", !p.get_bool("mute"));
        }
    }

    fn open_dialog(&mut self) {
        let picked = rfd::FileDialog::new().add_filter("Video", &["mkv", "mp4", "avi", "mov", "webm", "m4v"]).pick_file();
        if let Some(path) = picked {
            self.open_path(&path.to_string_lossy());
        }
    }

    fn send_message(&mut self) {
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let movie_time = self.my_position().unwrap_or(0.0);
        let (id, at, author) = (rand::random(), chrono::Utc::now().timestamp(), self.prefs.user_id.clone());
        if self.in_room() {
            self.net.send(Cmd::Send(Body::Chat { id, author: author.clone(), text: text.clone(), movie_time, at }));
        }
        self.add_message(Message {
            who: self.name.clone(),
            identity: self.my_identity(),
            text,
            movie_time,
            local_time: wall_clock(),
            at,
            id,
            author,
            mine: true,
            movie: self.file.as_ref().map(|f| f.fingerprint.clone()),
            earlier: false,
            sent: Instant::now(),
            overlay: !self.chat_open,
        });
        self.draft.clear();
    }

    fn add_message(&mut self, message: Message) {
        if self.messages.iter().any(|m| m.id == message.id) {
            return;
        }
        self.messages.push(message);
        self.persist_chat();
    }

    /// The open show's key in the shows store.
    fn show_key(&self) -> Option<String> {
        match (&self.episode, &self.show) {
            (_, Some(show)) => Some(shows::key_for(Some(show.id), "")),
            (Some(ep), None) => Some(shows::key_for(None, &ep.show)),
            (None, None) => None,
        }
    }

    /// (season, episode) of what is open: TMDB's numbering once known, else the file name's.
    fn episode_numbers(&self) -> Option<(u32, u32)> {
        match (&self.show, &self.episode) {
            (Some(show), _) => Some((show.season, show.episode)),
            (None, Some(ep)) => Some((ep.season_or_one(), ep.episode)),
            (None, None) => None,
        }
    }

    /// "Season 1 · Episode 3 · Name", for an episode.
    fn episode_line(&self) -> Option<String> {
        let (season, episode) = self.episode_numbers()?;
        Some(self.show.as_ref().map_or_else(|| format!("Season {season} · Episode {episode}"), tmdb::ShowCard::line))
    }

    fn intro(&self) -> Option<shows::Intro> {
        self.shows.shows.get(&self.show_key()?)?.intro
    }

    fn save_shows(&self) {
        if let Some(folder) = &self.data_folder {
            self.shows.save(folder);
        }
    }

    fn save_intro(&mut self, intro: Option<shows::Intro>) {
        let (Some(key), Some(ep)) = (self.show_key(), &self.episode) else { return };
        let title = ep.show.clone();
        let show = self.shows.shows.entry(key).or_default();
        if show.title.is_empty() {
            show.title = title;
        }
        show.intro = intro;
        self.save_shows();
    }

    /// TMDB's details for the open episode: shown like a film's, and kept for the library.
    fn set_show(&mut self, card: tmdb::ShowCard) {
        let key = shows::key_for(Some(card.id), "");
        match &self.episode {
            // Details for another episode (a friend one ahead, a slow answer) are not ours.
            Some(ep) if ep.season.is_some_and(|season| (season, ep.episode) != (card.season, card.episode)) => return,
            Some(ep) => self.shows.adopt(&shows::key_for(None, &ep.show), &key),
            // A film of our own is open: an episode's details do not belong to it.
            None if self.file.is_some() => return,
            // No file here yet: show what the room is watching, so it can be fetched knowingly.
            None => {}
        }
        let show = self.shows.shows.entry(key).or_default();
        show.title = card.title.clone();
        show.year = card.year.clone();
        show.anime = card.anime;
        show.poster = card.poster.clone();
        if !card.episodes.is_empty() {
            show.seasons.insert(card.season, card.episodes.clone());
        }
        self.save_shows();
        self.set_movie(card.as_movie());
        self.show = Some(card);
    }

    /// The intro button, first press: the opening starts here. Second press: it ends here.
    fn mark_intro(&mut self) {
        let Some(position) = self.my_position() else { return };
        match self.intro_mark.take() {
            None => {
                self.intro_mark = Some(if position < 3.0 { 0.0 } else { position });
                self.toasts.info("Press it again the moment the intro ends.");
            }
            Some(start) if position - start >= 5.0 => {
                let intro = shows::Intro { start, length: position - start };
                self.save_intro(Some(intro));
                self.intro_skipped = true;
                if self.in_room() {
                    self.net.send(Cmd::Send(Body::Intro { start: intro.start, length: intro.length }));
                }
                self.toasts.success(format!("Intro saved: {}. The next episodes get a Skip intro button.", clock(intro.length)));
            }
            Some(_) => self.toasts.info("That was too short to be an intro. Mark where it starts again."),
        }
    }

    /// Jump past the opening titles, for the whole room. The button then stays away until the next episode.
    fn skip_intro(&mut self) {
        let (Some(intro), Some(position)) = (self.intro(), self.my_position()) else { return };
        let Some(to) = intro.skip_from(position, self.my_duration()) else { return };
        if self.in_room() && !self.can_control() {
            self.toast("Only the person steering this room can skip the intro".into());
            return;
        }
        if let Some(p) = &self.player {
            p.seek_to(to);
        }
        if self.in_room() {
            self.net.send(Cmd::Send(Body::SkipIntro { position: to }));
        }
        self.intro_skipped = true;
    }

    /// The next episode, for the whole room: it opens at its start and waits for play.
    fn next_episode(&mut self) {
        let Some((path, ep)) = self.next_file.clone() else { return };
        if self.in_room() && !self.can_control() {
            self.toast("Only the person steering this room can move to the next episode".into());
            return;
        }
        if let Some(from) = self.next_spot.filter(|_| !self.motion.reduced) {
            self.film_reveal = Some((Instant::now(), from));
        }
        if self.in_room() {
            self.net.send(Cmd::Send(Body::NextEpisode { season: ep.season_or_one(), episode: ep.episode }));
            self.open_paused = true;
            self.hold_until = None;
        }
        self.open_path(&path);
    }

    /// A friend moved the room to another episode: open ours, or go and fetch it.
    fn follow_to_episode(&mut self, season: u32, episode: u32, who: &str, from: &str) {
        let (Some(file), Some(ep)) = (&self.file, &self.episode) else { return };
        if (ep.season_or_one(), ep.episode) == (season, episode) {
            return;
        }
        let folder = std::path::Path::new(&file.path).parent().map(std::path::Path::to_path_buf);
        let exact = folder.as_deref().and_then(|f| shows::find_in(f, &ep.show, season, episode)).map(|p| p.to_string_lossy().into_owned());
        // Named differently here, but the one after ours is the same episode.
        let mine = exact.or_else(|| self.next_file.as_ref().map(|(path, _)| path.clone()));
        let identity = self.identity_of(from);
        match mine {
            Some(path) => {
                self.open_paused = true;
                self.hold_until = None;
                if !self.motion.reduced {
                    let centre = self.ctx.screen_rect().center_top() + egui::vec2(0.0, 52.0);
                    self.film_reveal = Some((Instant::now(), self.next_spot.unwrap_or(egui::Rect::from_center_size(centre, egui::vec2(260.0, 48.0)))));
                }
                self.open_path(&path);
                self.toasts.about(identity, format!("{who} started episode {episode}. Press play when everyone is set."));
            }
            None => {
                // Not on this computer: step out to the lobby, where it can be fetched or opened.
                self.record_history();
                self.set_paused(true);
                self.stage = Stage::Lobby;
                self.ready = false;
                self.send_presence();
                self.toasts.about(identity, format!("{who} started episode {episode}, which is not on this computer. Fetch it here, or open your copy."));
            }
        }
    }

    fn can_control(&self) -> bool {
        !self.in_room() || self.room.controller.as_ref().is_none_or(|c| *c == self.me)
    }

    fn save_prefs(&self) {
        if let Some(folder) = &self.data_folder {
            self.prefs.save(folder);
        }
    }

    /// Change a shared room setting here and tell the room.
    fn change_room(&mut self, change: impl FnOnce(&mut RoomSettings)) {
        let mut next = self.room.clone();
        change(&mut next);
        if next == self.room {
            return;
        }
        next.rev += 1;
        if self.in_room() {
            self.net.send(Cmd::Send(Body::Settings(next.clone())));
        }
        self.adopt_room(next, "You");
        self.prefs.room = self.room.clone();
        self.save_prefs();
    }

    /// Take on new room settings, ours or someone else's, and say what changed.
    fn adopt_room(&mut self, next: RoomSettings, who: &str) {
        let old = std::mem::replace(&mut self.room, next);
        let name_of = |id: &Option<String>| match id {
            None => "everyone".to_string(),
            Some(id) if *id == self.me => "only you".to_string(),
            Some(id) => self.members.get(id).map_or("only one person".to_string(), |m| format!("only {}", m.name)),
        };
        let mut notes = Vec::new();
        if old.margin != self.room.margin {
            notes.push(format!("allowed drift is now {} s", self.room.margin));
        }
        if old.controller != self.room.controller {
            notes.push(format!("{} can play, pause and seek", name_of(&self.room.controller)));
        }
        if old.save_chat != self.room.save_chat {
            notes.push(if self.room.save_chat { "chat is now saved with the film".to_string() } else { "chat is no longer saved".to_string() });
        }
        if old.countdown != self.room.countdown {
            notes.push(if self.room.countdown == 0 { "no countdown before the film".to_string() } else { format!("the countdown is now {} s", self.room.countdown) });
        }
        if old.one_character != self.room.one_character {
            notes.push(if self.room.one_character { "one character per person".to_string() } else { "characters may repeat".to_string() });
        }
        if who != "You" && !notes.is_empty() {
            self.toast(format!("{who} changed the room: {}", notes.join(", ")));
        }
        if self.room.save_chat && !old.save_chat {
            self.load_saved_chat();
            self.persist_chat();
        }
    }

    /// Write this movie's chat to its own file, if the room keeps chat.
    fn persist_chat(&self) {
        let (true, Some(folder), Some(file)) = (self.room.save_chat, &self.data_folder, &self.file) else { return };
        let saved: Vec<SavedMessage> = self
            .messages
            .iter()
            .filter(|m| m.movie.as_deref() == Some(file.fingerprint.as_str()))
            .map(|m| SavedMessage { id: m.id, author: m.author.clone(), who: m.who.clone(), text: m.text.clone(), movie_time: m.movie_time, at: m.at })
            .collect();
        if !saved.is_empty() {
            settings::save_chat(folder, &file.fingerprint, &saved);
        }
    }

    /// Bring back the chat saved with the open movie on an earlier evening.
    /// The open film's moments, from this computer.
    fn load_moments(&mut self) {
        self.moments = match (&self.data_folder, &self.file) {
            (Some(folder), Some(file)) => settings::load_moments(folder, &file.fingerprint),
            _ => Vec::new(),
        };
    }

    fn load_saved_chat(&mut self) {
        self.load_moments();
        let (true, Some(folder), Some(file)) = (self.room.save_chat, &self.data_folder, &self.file) else { return };
        let mut earlier: Vec<Message> = settings::load_chat(folder, &file.fingerprint)
            .into_iter()
            .filter(|saved| !self.messages.iter().any(|m| m.id == saved.id))
            .map(|saved| Message {
                identity: self.identity_for_author(&saved.author),
                local_time: stamp(saved.at),
                who: saved.who,
                text: saved.text,
                movie_time: saved.movie_time,
                at: saved.at,
                id: saved.id,
                mine: saved.author == self.prefs.user_id,
                author: saved.author,
                movie: Some(file.fingerprint.clone()),
                earlier: true,
                sent: Instant::now(),
                overlay: false,
            })
            .collect();
        if !earlier.is_empty() {
            earlier.append(&mut self.messages);
            self.messages = earlier;
            self.messages.sort_by_key(|m| m.at);
        }
    }

    /// How far a friend is ahead (+) or behind (-) of us, in seconds.
    fn offset_of(&self, m: &Member) -> Option<f64> {
        Some(m.position_now()? - self.my_position()?)
    }

    /// The widest gap between any two people in the movie, and who is last.
    fn spread(&self) -> Option<(f64, String)> {
        let all = self.positions();
        let lo = all.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let hi = all.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        (all.len() > 1).then(|| (hi.1 - lo.1, lo.0.clone()))
    }

    /// Someone paused while the others play, or the other way round.
    fn odd_one_out(&self) -> Option<(String, bool)> {
        let all = self.positions();
        let (paused, playing) = (all.iter().filter(|m| m.2).count(), all.iter().filter(|m| !m.2).count());
        if paused > 0 && playing > 0 { all.iter().find(|m| m.2 == (paused <= playing)).map(|m| (m.0.clone(), m.2)) } else { None }
    }

    /// A drift the room should fix stays on screen until Sync fixes it.
    fn watch_drift(&mut self) {
        let mut problem = None;
        if self.in_room() && self.stage == Stage::Watching && self.hold_until.is_none() {
            if let Some((name, paused)) = self.odd_one_out() {
                let (is, state) = (if name == "You" { "are" } else { "is" }, if paused { "paused" } else { "playing" });
                problem = Some(format!("{name} {is} {state} while the others aren't. Press Sync to line up."));
            } else if let Some((gap, behind)) = self.spread().filter(|(gap, _)| *gap > f64::from(self.room.margin)) {
                let _ = gap;
                problem = Some(if behind == "You" { "You have fallen behind. Press Sync and the others wait for you.".to_string() } else { format!("{behind} has fallen behind. Press Sync to wait for them.") });
            }
        }
        match problem {
            // A second of grace: a seek or a pause travelling through the room is not a drift.
            Some(text) if self.desync_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1500) => self.toasts.error("desync", text),
            Some(_) => {}
            None => {
                self.desync_since = None;
                self.toasts.resolve("desync");
            }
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

    /// True when the film (not the home screen or the lobby) fills the window.
    fn player_showing(&self) -> bool {
        // Lamma is for watching together: the film is only ever on screen inside a room.
        self.in_room() && self.stage != Stage::Lobby
    }

    fn open_settings(&mut self, section: usize) {
        self.settings_section = section;
        self.page = Page::Settings;
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.record_history();
        if let Some(blur) = &self.blur {
            blur.destroy();
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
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
            } else {
                // Dropping a film anywhere outside a room starts a room with it.
                self.open_path(&path);
            }
        }
        if let Some(p) = &self.player {
            let title = p.get_string("media-title").map(|t| format!("{t} · Lamma Faraway"));
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.unwrap_or_else(|| "Lamma Faraway".into())));
        }
        self.poll_net();
        self.poll_fetched();
        self.apply_subtitle();
        self.tend_fetch();
        if let Some(p) = &self.player {
            let loaded = p.get_f64("duration").is_some();
            if loaded && !self.in_lobby() && !p.get_bool("pause") && p.get_f64("time-pos").unwrap_or(0.0) > 3.0 {
                self.watched = true;
            }
            if let (true, Some(position)) = (loaded, self.pending_seek) {
                self.pending_seek = None;
                self.act(Act::Seek(position));
            }
        }
        if self.watched && self.last_record.elapsed() > Duration::from_secs(10) {
            self.record_history();
        }
        if let Some(until) = self.hold_until {
            if Instant::now() >= until {
                self.hold_until = None;
                self.set_paused(false);
                self.send_presence();
            } else {
                ctx.request_repaint_after(until - Instant::now());
            }
        }
        if let Stage::Countdown { at } = self.stage {
            if Instant::now() >= at {
                self.stage = Stage::Watching;
                self.ready = false;
                self.start_sent = false;
                self.set_paused(false);
                self.send_presence();
            } else {
                ctx.request_repaint();
            }
        }
        self.resolve_identities();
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
            self.screen_key = key;
            self.screen_since = Instant::now();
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
            self.toasts.show(ctx, at, ld::glass::Backdrop::None, &self.motion, &mut self.avatars);
            self.set_sub_lift(0);
        }
        ld::keymap::sheet_window(ctx, &mut self.show_keys);
        self.who.tick(ctx);
        // The moments between screens, over whatever is under them.
        self.connect_moment(ctx);
        self.start_moment(ctx);

        // Keep clocks, the seek bar and friends' status moving.
        if self.in_room() || matches!(self.link, Link::Connecting) {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if self.player.as_ref().is_some_and(|p| !p.get_bool("pause")) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The time on this computer's clock, in its own time zone.
fn wall_clock() -> String {
    chrono::Local::now().format("%-I:%M %p").to_string()
}

/// A date on this computer's calendar, e.g. "14 Dec 2026".
fn stamp(unix_seconds: i64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds, 0).map(|t| t.with_timezone(&chrono::Local).format("%-d %b, %-I:%M %p").to_string()).unwrap_or_default()
}
