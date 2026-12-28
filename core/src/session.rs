//! What happens in a room: who is here, what is playing, chat, reactions, syncing, fetching
//! and history. It draws nothing; each app shows it in its own way.

use crate::media::LocalFile;
use crate::net::{Body, Cmd, FileInfo, Net, NetEvent, Sticker};
use crate::player::Player;
use crate::settings::{Prefs, RoomSettings, SavedMessage};
use crate::tmdb::MovieCard;
use crate::{emoji, emoji_sets, fetch, history, media, net, settings, shows, subs, sync, tmdb};
use egui::{self, Color32};
use lamma_design as ld;
use ld::identity::Identity;
use ld::tokens::color;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod evenings;

const DIM: Color32 = color::TEXT_3;
const GOOD: Color32 = color::GOOD;
const WARN: Color32 = color::WARN;

pub struct Message {
    pub who: String,
    /// The sender's character as it was in the room when the message came.
    pub identity: Identity,
    pub text: String,
    pub movie_time: f64,
    /// The receiver's own clock time when it arrived, e.g. "7:11 PM".
    pub local_time: String,
    /// Unix time it arrived, in seconds.
    pub at: i64,
    /// The same id on every member's computer.
    pub id: u64,
    /// The sender's lasting id (see `Prefs::user_id`).
    pub author: String,
    #[allow(dead_code)]
    pub mine: bool,
    /// Fingerprint of the movie that was open, so saved chat stays with it.
    pub movie: Option<String>,
    /// Brought back from an earlier evening by "save chat with the movie".
    pub earlier: bool,
    pub sent: Instant,
    /// Shown over the video only if it arrived while the chat panel was closed.
    pub overlay: bool,
}

/// How a friend's connection is doing, while their notice is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    /// We stopped hearing from them.
    Out,
    /// Back, but this many seconds ahead (+) or behind (-).
    Behind(f64),
}

pub struct Member {
    pub name: String,
    /// The character this member asked for; the room may move them (see `App::identities`).
    pub claim: Identity,
    pub since_ms: u64,
    /// When they came into the room, for their seat's entrance.
    pub joined: Instant,
    pub last_seen: Instant,
    /// Round-trip time in milliseconds, smoothed.
    pub rtt: Option<f32>,
    pub position: Option<f64>,
    pub paused: bool,
    pub file: Option<FileInfo>,
    pub ready: bool,
    pub watching: bool,
}

impl Member {
    pub fn fresh(&self) -> bool {
        self.last_seen.elapsed() < Duration::from_secs(5)
    }

    /// Where this member is in the movie right now, by our best estimate.
    pub fn position_now(&self) -> Option<f64> {
        let mut position = self.position?;
        if !self.paused {
            // Their report is a moment old: add its age and the travel time.
            position += self.last_seen.elapsed().as_secs_f64() + f64::from(self.rtt.unwrap_or(0.0)) / 2000.0;
        }
        Some(position)
    }
}

/// A friend asking you over, as the full-screen invitation shows it.
#[derive(Clone, Debug)]
pub struct Calling {
    /// The friend's id (as `join_friend` takes it).
    pub from: String,
    pub name: String,
    pub identity: Identity,
    /// "Rania is asking you over", or what an evening says when its time has come.
    pub line: String,
    /// The film's title; empty when their room has no film yet.
    pub film: String,
    /// Names of the others already in the room.
    pub people: Vec<String>,
    pub since: Instant,
}

/// A film's details as someone in the room announced them.
#[derive(Clone)]
enum HeardCard {
    Movie(MovieCard),
    Show(tmdb::ShowCard),
}

/// Where we are in a room's evening.
#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    /// Getting ready: choosing the file, waiting for everyone.
    Lobby,
    /// Everyone is ready; playback starts at `at`.
    Countdown { at: Instant },
    Watching,
}

/// Something the person at this computer asked the player to do.
pub enum Act {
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

pub struct Fetching {
    pub download: std::sync::Arc<fetch::Download>,
    pub providers: std::sync::Arc<std::sync::Mutex<Vec<iroh::EndpointId>>>,
    /// Set once the whole file has arrived and been checked.
    pub finished: bool,
}

/// Results coming back from the background downloads.
pub enum Fetched {
    Movie { asked: String, found: Result<Option<MovieCard>, String> },
    Show { asked: String, found: Result<Option<tmdb::ShowCard>, String> },
    Poster { path: String, bytes: Result<Vec<u8>, String> },
    /// The lobby's wide still, already decoded (it is large).
    Backdrop { path: String, image: Option<egui::ColorImage> },
    /// What a pasted title or link could be, for a watch list.
    Matches { list: String, asked: String, source: Option<String>, found: Result<Vec<tmdb::Found>, String> },
    /// The rest of an entry's details (trailer, length, genres).
    More { list: String, entry: String, more: tmdb::More },
    /// A watch list poster, saved to disk.
    ListPoster { path: String },
}

/// Looking for what someone pasted into a watch list, and what was found.
pub struct Matching {
    pub list: String,
    pub asked: String,
    pub source: Option<String>,
    /// `None` while still looking.
    pub found: Option<Result<Vec<tmdb::Found>, String>>,
}

/// One reaction on its way up the film.
pub struct Float {
    pub who: String,
    pub character: ld::identity::Character,
    pub sticker: Sticker,
    pub born: Instant,
    /// Where across the lane it rises, and how it sways: both random.
    pub x: f32,
    pub sway: f32,
    pub drift: f32,
}

/// Which full-window page is showing on top of the home / lobby / player.
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Main,
    Settings,
    Identity,
}

pub enum Link {
    Solo,
    Connecting,
    InRoom { invite: String },
}

/// Something a person did, not what their Lamma reports by itself.
/// What someone without a seat said is kept this long, and this many messages at most,
/// in case their seat is on its way.
const WAIT_FOR_A_SEAT: Duration = Duration::from_secs(5);
const KEPT_BEFORE_A_SEAT: usize = 64;
/// Newcomers are told about the room together, at most this often. What is told to one is
/// heard by everyone, so a crowd coming in must not make every app repeat it for each.
const GREET_EVERY: Duration = Duration::from_secs(3);
/// How many people's names are kept for coming back to a room, and for the history.
const ROOM_PEOPLE: usize = 48;
/// The chat panel holds this many lines; of more, the oldest go from the panel.
const MOST_LINES: usize = settings::MOST_CHAT;
/// Chat is saved with the film as it is written, but not more often than this: lines that
/// come faster are saved together a moment later.
const SAVE_CHAT_EVERY: Duration = Duration::from_secs(2);

fn is_an_act(body: &Body) -> bool {
    matches!(body, Body::Chat { .. } | Body::Reaction { .. } | Body::Moment { .. } | Body::Play | Body::Pause | Body::Seek { .. } | Body::SyncNow | Body::Settings(_) | Body::SkipIntro { .. } | Body::NextEpisode { .. } | Body::Cover { .. })
}

pub struct Session {
    /// When each friend last did something in the room: pressed a control, wrote, reacted.
    pub last_act: HashMap<String, Instant>,
    /// The person wants little movement; the app keeps this current.
    pub reduced_motion: bool,
    pub player: Option<Player>,
    pub chat_open: bool,
    pub draft: String,
    pub messages: Vec<Message>,
    pub net: Net,
    pub link: Link,
    pub name: String,
    pub join_code: String,
    pub members: BTreeMap<String, Member>,
    pub last_presence: Instant,
    pub net_error: Option<String>,
    /// When the invite was last copied, and from where (0 the invite pill, 1 the empty seat).
    pub copied: Option<(Instant, u8)>,
    /// Every series and anime watched here: its episodes and its intro.
    pub shows: shows::Store,
    /// What the open file's name says: which episode of which show. `None` for a film.
    pub episode: Option<shows::Episode>,
    /// The open episode as TMDB knows it.
    pub show: Option<tmdb::ShowCard>,
    /// The file of the episode after this one, if it is on this computer.
    pub next_file: Option<(String, shows::Episode)>,
    /// Marking the intro: where it started.
    pub intro_mark: Option<f64>,
    /// "Skip intro" was used in this episode; it comes back with the next one.
    pub intro_skipped: bool,
    /// The next file opens paused at its start, waiting for the room.
    pub open_paused: bool,
    /// The episode file after each finished one, looked up once for the library.
    pub next_cache: std::collections::HashMap<String, Option<(String, u32, u32)>>,
    /// Who started the room we are in (their network id): they wear the crown.
    pub room_host: Option<String>,
    /// The film cards people in the room have announced, by who sent them. The room's film
    /// is its owner's: see `settle_room_film`.
    heard_cards: HashMap<String, HeardCard>,
    /// Set while the details on show are the owner's film and not our own file's.
    showing_owners_film: bool,
    /// The owner's file we last tried to follow from our own history (its fingerprint).
    followed_file: Option<String>,
    /// The host of the room being rejoined, until we are in.
    pub pending_host: Option<String>,
    /// Who opened this room, with the proof (`net::opened_by`): that person is its host, and
    /// nobody's word changes it. None in a room opened by a Lamma from before 0.3.1.
    pub opened: Option<(String, Vec<u8>)>,
    /// The same for the room being rejoined, until we are in.
    pending_opened: Option<(String, Vec<u8>)>,
    /// Since when a room is being opened or found.
    pub connect_since: Option<Instant>,
    /// The try to open or find a room was cancelled: its late answer is not for us.
    pub ignore_join: bool,
    /// Since when film details are being looked up (for the placeholders), if they are.
    pub looking_up: Option<Instant>,
    pub next_spot: Option<egui::Rect>,
    /// The film growing out of a rectangle as it comes on screen.
    pub film_reveal: Option<(Instant, egui::Rect)>,
    /// Held while this window uses the profile's lasting network key.
    pub _key_lock: Option<std::fs::File>,
    /// While set, we are paused by "Sync now" and resume at this moment.
    pub hold_until: Option<Instant>,
    /// Short notes over the video about what just happened in the room.
    pub toasts: ld::toast::Toasts,
    /// Our own id in the room.
    pub me: String,
    pub file: Option<LocalFile>,
    pub stage: Stage,
    pub ready: bool,
    pub start_sent: bool,
    pub ctx: egui::Context,
    pub tmdb_key: Option<String>,
    pub movie: Option<MovieCard>,
    /// The poster picture for `movie`, with the TMDB path it came from.
    pub poster: Option<(String, egui::TextureHandle)>,
    /// The wide still behind the lobby, with the TMDB path it came from.
    pub backdrop: Option<(String, egui::TextureHandle)>,
    pub fetch_tx: mpsc::Sender<Fetched>,
    pub fetch_rx: mpsc::Receiver<Fetched>,
    /// The subtitle file the room is sharing, if any.
    pub subtitle: Option<subs::Subtitle>,
    pub sub_inbox: subs::Inbox,
    /// (subtitle id, video path) the shared subtitles were last added to.
    pub sub_applied: Option<(u64, String)>,
    /// Private watch history, kept in a file on this computer.
    pub history: history::History,
    /// Everyone you have watched with (private, on this computer).
    pub friends: crate::friends::Friends,
    /// What each friend's Lamma last answered (`None`: not reachable), and when.
    pub friend_status: HashMap<String, (Option<crate::knock::Status>, Instant)>,
    last_knock: Option<Instant>,
    last_tend: Option<Instant>,
    /// When we last knocked on each friend's door, so a knock back isn't answered forever.
    knocked_at: HashMap<String, Instant>,
    /// The room and film friends were last told about: a change knocks on their doors at
    /// once, so they see it (they knock back and read the news).
    told: Option<(bool, String)>,
    /// Where room members can be reached outside the room, as they told us.
    addr_hints: HashMap<String, String>,
    /// Watch lists shared with friends.
    pub lists: crate::lists::Lists,
    /// Films set for tonight, and what is being done about them (see `session/evenings.rs`).
    pub tonight: crate::tonight::Tonight,
    pub doing: evenings::Doing,
    /// A paste being looked up for a watch list.
    pub matching: Option<Matching>,
    posters_asked: std::collections::HashSet<String>,
    /// Invitations from friends still open: friend id -> (film, invite code).
    pub invitations: HashMap<String, (String, String)>,
    /// The invitation on show right now, full screen: who asked, and since when.
    /// See `calling()` and `answer_calling()`.
    pub calling_from: Option<(String, Instant)>,
    /// A friend's room to go to once the current room has closed.
    join_after_leave: Option<String>,
    /// The room owner has covered the picture: who, and since when.
    pub covered: Option<(String, Instant)>,
    /// The room's skip file and what it skips.
    pub skips: Option<crate::skips::SkipList>,
    skip_text: Option<(u64, String)>,
    pub skip_filter: crate::skips::Filter,
    skip_inbox: crate::skips::Inbox,
    /// The skipped scene we are in now (picture hidden and/or sound off here).
    pub in_cut: Option<crate::skips::Cut>,
    /// We muted the sound or hid the subtitles for a scene, to give them back after.
    muted_for_cut: bool,
    kept_mute: bool,
    /// The last jump past a scene (its end), so it is done once.
    jumped_to: Option<(f64, Instant)>,
    pub data_folder: Option<PathBuf>,
    pub last_record: Instant,
    /// True once the open file has actually been played, not just opened.
    pub watched: bool,
    /// Where to jump once the file chosen with "Continue" has loaded.
    pub pending_seek: Option<f64>,
    pub prefs: Prefs,
    /// The settings the room shares (or, alone, the ones we'd create a room with).
    pub room: RoomSettings,
    /// True between pressing "Create room" and the room opening.
    pub creating: bool,
    /// How many saved chat messages each movie in the history has.
    pub chat_counts: HashMap<String, usize>,
    /// The movie we are fetching from friends, and who we fetch it from.
    pub fetch: Option<Fetching>,
    /// Friends we have already said we are sending the movie to.
    pub sending_to: Vec<String>,
    /// Reactions rising over the film.
    pub floats: Vec<Float>,
    pub who: ld::who_pressed::WhoPressed,
    pub autohide: ld::autohide::AutoHide,
    /// Everyone's character after the room's rule, by room id (ours under `my_key()`).
    pub identities: HashMap<String, Identity>,
    /// The identity the room last told us we were moved to.
    pub adjusted_told: Option<Identity>,
    pub page: Page,
    /// Alone: show the home screen even though a film is open.
    pub home: bool,
    pub tray_open: bool,
    /// Messages that arrived while the chat panel was closed.
    pub unread: usize,
    /// Lines in the chat that say what happened in the room: (film time, text).
    pub desync_since: Option<Instant>,
    /// Everyone seen in this room, by id, for the code to come back to it.
    pub room_people: BTreeMap<String, String>,
    /// Reactions pinned to seconds of the open film.
    pub moments: Vec<settings::Moment>,
    /// Where each person last left this film (one each), kept with the film.
    pub last_places: Vec<settings::LastPlace>,
    /// Where the room will start when everyone is ready, if someone chose "Continue".
    pub start_at: Option<f64>,
    /// Since when nobody in the room has been heard from, while there were people: we are
    /// the one cut off. Chat and reactions wait in `outbox` until the room is back.
    pub cut_off: Option<Instant>,
    pub outbox: Vec<Body>,
    /// Members with connection trouble (their notice is up), and how.
    pub troubled: HashMap<String, Trouble>,
    /// People in this room on a Lamma from before messages were signed, already told about.
    pub older_noticed: std::collections::HashSet<String>,
    /// Someone new took a seat and has not been told about the room yet; when the room was last told.
    greet_due: bool,
    last_greeting: Option<Instant>,
    /// People who became friends in this room: one evening makes only so many (see `places`).
    new_friends: usize,
    /// How much each person in the room has said lately (see `pace`).
    pace: crate::pace::Pace,
    /// Chat lines not yet saved with the film, and when chat was last saved.
    chat_unsaved: bool,
    chat_saved_at: Option<Instant>,
    /// What someone without a seat in the room said, kept for a moment in case their seat is
    /// on its way (their first hello can arrive after their first words): (who, what, when, signed).
    pub before_a_seat: std::collections::VecDeque<(String, Body, Instant, bool)>,
    /// Paused until these members are back (someone pressed Sync for them).
    pub waiting_for: Vec<String>,
    /// Whose colour the player wears: the last person to press play, pause, seek or Sync
    /// (`None` is you), and since when, so the change can glide.
    pub accent_by: Option<Identity>,
    pub accent_since: Instant,
    accent_from: Color32,
}

impl Session {
    /// A session with nobody in it yet. `data_folder` keeps this person's history, settings and
    /// network key; `ctx` is asked to draw again whenever something happens in the room.
    pub fn new(ctx: egui::Context, player: Option<Player>, data_folder: Option<PathBuf>) -> Self {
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
            data_folder.as_deref().and_then(|folder| crate::saved::secret(&folder.join("network-key")))
        } else {
            if std::env::var_os("LAMMA_DEBUG").is_some() {
                eprintln!("another window has this profile's network key; using a key just for this window");
            }
            Some(rand::random())
        };
        let wake = ctx.clone();
        // Our own relay, if one is set, goes before the public ones.
        net::use_relay(&prefs.relay);
        let net = Net::start(move || wake.request_repaint(), key);
        // Friends whose Lamma signs what it says are never heard unsigned again.
        let friends = data_folder.as_deref().map(crate::friends::Friends::load).unwrap_or_default();
        net.signers.remember(&friends.iter().filter(|f| f.signs).map(|f| f.id.clone()).collect::<Vec<_>>());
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

        let (fetch_tx, fetch_rx) = mpsc::channel();
        Self {
            reduced_motion: false,
            player,
            chat_open: false,
            draft: String::new(),
            messages: Vec::new(),
            net,
            link: Link::Solo,
            name: prefs.name.clone(),
            join_code: String::new(),
            members: BTreeMap::new(),
            last_presence: Instant::now(),
            net_error: None,
            copied: None,
            shows: data_folder.as_deref().map(shows::Store::load).unwrap_or_default(),
            episode: None,
            show: None,
            next_file: None,
            intro_mark: None,
            intro_skipped: false,
            open_paused: false,
            next_cache: Default::default(),
            room_host: None,
            heard_cards: HashMap::new(),
            showing_owners_film: false,
            followed_file: None,
            pending_host: None,
            opened: None,
            pending_opened: None,
            connect_since: None,
            ignore_join: false,
            looking_up: None,
            next_spot: None,
            film_reveal: None,
            _key_lock: key_lock,
            hold_until: None,
            toasts: ld::toast::Toasts::new(),
            // Who we are to friends is our key's public half, so it is known from the start:
            // watch lists are kept by member, and would otherwise stay hidden until a room.
            me: key.map(|k| iroh::SecretKey::from_bytes(&k).public().to_string()).unwrap_or_default(),
            file: None,
            stage: Stage::Watching,
            ready: false,
            start_sent: false,
            ctx,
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
            friends,
            friend_status: HashMap::new(),
            last_knock: None,
            last_tend: None,
            knocked_at: HashMap::new(),
            told: None,
            addr_hints: HashMap::new(),
            invitations: HashMap::new(),
            calling_from: None,
            lists: data_folder.as_deref().map(crate::lists::Lists::load).unwrap_or_default(),
            tonight: crate::tonight::Tonight::open(data_folder.as_deref()),
            doing: Default::default(),
            matching: None,
            posters_asked: Default::default(),
            join_after_leave: None,
            covered: None,
            skips: None,
            skip_text: None,
            skip_filter: crate::skips::Filter::default(),
            skip_inbox: crate::skips::Inbox::default(),
            in_cut: None,
            muted_for_cut: false,
            kept_mute: false,
            jumped_to: None,
            data_folder,
            last_record: Instant::now(),
            watched: false,
            pending_seek: None,
            room: RoomSettings { controller: None, ..prefs.room.clone() },
            prefs,
            creating: false,
            last_act: HashMap::new(),
            chat_counts: HashMap::new(),
            fetch: None,
            sending_to: Vec::new(),
            floats: Vec::new(),
            who: ld::who_pressed::WhoPressed::new(),
            autohide: ld::autohide::AutoHide::new(),
            identities: HashMap::new(),
            adjusted_told: None,
            page: Page::Main,
            home: true,
            tray_open: false,
            unread: 0,
            desync_since: None,
            room_people: BTreeMap::new(),
            moments: Vec::new(),
            last_places: Vec::new(),
            start_at: None,
            cut_off: None,
            outbox: Vec::new(),
            troubled: Default::default(),
            older_noticed: Default::default(),
            greet_due: false,
            last_greeting: None,
            new_friends: 0,
            pace: Default::default(),
            chat_unsaved: false,
            chat_saved_at: None,
            before_a_seat: Default::default(),
            waiting_for: Vec::new(),
            accent_by: None,
            accent_since: Instant::now(),
            accent_from: Color32::TRANSPARENT,
        }
    }

    /// Once per frame, before drawing: take in what the room sent and keep the film in step.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.poll_net();
        self.poll_fetched();
        self.apply_subtitle();
        self.tend_fetch();
        self.tend_tonight();
        // Only while there is something to learn from it.
        if let Some(p) = self.player.as_ref().filter(|_| !self.watched || self.pending_seek.is_some()) {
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
    }

    pub fn in_room(&self) -> bool {
        matches!(self.link, Link::InRoom { .. })
    }

    pub fn my_position(&self) -> Option<f64> {
        self.player.as_ref().and_then(|p| p.get_f64("time-pos"))
    }

    /// In a room but not yet in the movie.
    pub fn in_lobby(&self) -> bool {
        self.in_room() && self.stage != Stage::Watching
    }

    pub fn my_duration(&self) -> f64 {
        self.player.as_ref().and_then(|p| p.get_f64("duration")).unwrap_or(0.0)
    }

    pub fn send_presence(&mut self) {
        if !self.in_room() {
            return;
        }
        let paused = self.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let fetching = self.fetch.as_ref().filter(|f| !f.finished).map(|f| {
            let (done, size) = f.download.progress();
            (done * 100 / size.max(1)) as u8
        });
        let file = self.file.as_ref().map(|f| FileInfo { name: f.name.clone(), size: f.size, fingerprint: f.fingerprint.clone(), duration: self.my_duration(), fetching, sharing: self.gives_films() });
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
    pub fn open_path(&mut self, path: &str) {
        if fetch::marker_path(std::path::Path::new(path)).exists() {
            let words = if self.films_open() { "That film was only partly fetched. In a room with a friend who has it, press Fetch to finish it.".to_string() } else { crate::lock::only_a_part() };
            self.toast(words);
            return;
        }
        // Close the book on whatever was playing before.
        self.record_history();
        self.next_cache.clear();
        self.watched = false;
        self.home = false;
        self.page = Page::Main;
        if let Some(old) = self.fetch.take() {
            old.download.stop();
        }
        let file = match LocalFile::open(path) {
            Ok(file) => file,
            Err(error) => {
                self.toast(crate::media::why_not(&error));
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
        self.net.share.set_allowed(self.gives_films());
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

    /// Whether films go from friend to friend at all: locked for now (see `lock`).
    pub fn films_open(&self) -> bool {
        self.net.share.is_open()
    }

    /// Whether friends may get the film we have open.
    pub fn gives_films(&self) -> bool {
        self.films_open() && self.prefs.share_file
    }

    /// A locked button was pressed: all it does is say so.
    pub fn say_locked(&mut self) {
        self.toast(crate::lock::WORDS.into());
    }

    /// The film we could get from friends in the room, and who would give it.
    pub fn fetchable(&self) -> Option<(FileInfo, Vec<(String, String)>)> {
        self.films_open().then(|| self.films_here(false)).flatten()
    }

    /// The same while getting films is locked: what the dimmed button stands for.
    pub fn locked_film(&self) -> Option<(FileInfo, Vec<(String, String)>)> {
        (!self.films_open()).then(|| self.films_here(true)).flatten()
    }

    /// The file most friends in the room have whole, and who has it. `kept`: also from friends
    /// who don't give it.
    fn films_here(&self, kept: bool) -> Option<(FileInfo, Vec<(String, String)>)> {
        let holders: Vec<(&String, &Member, &FileInfo)> = self.members.iter().filter_map(|(id, m)| Some((id, m, m.file.as_ref()?))).filter(|(_, m, f)| m.fresh() && f.fetching.is_none() && (kept || f.sharing)).collect();
        let best = holders.iter().map(|h| h.2).max_by_key(|f| holders.iter().filter(|h| h.2.fingerprint == f.fingerprint).count())?;
        // Nothing to fetch if we already have that very file.
        let unfinished = self.fetch.as_ref().is_some_and(|f| !f.finished);
        if !unfinished && self.file.as_ref().is_some_and(|mine| mine.fingerprint == best.fingerprint) {
            return None;
        }
        let from = holders.iter().filter(|h| h.2.fingerprint == best.fingerprint).map(|h| (h.0.clone(), h.1.name.clone())).collect();
        Some((best.clone(), from))
    }

    /// Where films fetched from friends are saved.
    pub fn fetch_folder(&self) -> PathBuf {
        let folder = dirs::video_dir().or_else(|| self.data_folder.clone()).unwrap_or_else(std::env::temp_dir).join("Lamma");
        std::env::var_os("LAMMA_FETCH_FOLDER").map(PathBuf::from).unwrap_or(folder)
    }

    /// The films fetched from friends that are still on this computer: (file, bytes on disk,
    /// still arriving), newest first. They stay until deleted in Settings.
    pub fn fetched_films(&self) -> Vec<(PathBuf, u64, bool)> {
        let Ok(entries) = std::fs::read_dir(self.fetch_folder()) else { return Vec::new() };
        let mut films: Vec<(PathBuf, u64, bool, std::time::SystemTime)> = entries
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let meta = e.metadata().ok()?;
                let name = path.file_name()?.to_string_lossy().into_owned();
                if !meta.is_file() || name.ends_with(".lamma-part") || name.starts_with('.') {
                    return None;
                }
                let partial = fetch::marker_path(&path).exists();
                // Sparse files: count what is really on disk where we can.
                #[cfg(unix)]
                let bytes = { use std::os::unix::fs::MetadataExt; (meta.blocks() * 512).min(meta.len()) };
                #[cfg(not(unix))]
                let bytes = meta.len();
                Some((path, bytes, partial, meta.modified().unwrap_or(std::time::UNIX_EPOCH)))
            })
            .collect();
        films.sort_by(|a, b| b.3.cmp(&a.3));
        films.into_iter().map(|(p, b, partial, _)| (p, b, partial)).collect()
    }

    /// Is this file the film open right now, or on its way for tonight (it can't be deleted
    /// while it plays, is shared or arrives)?
    pub fn is_open_file(&self, path: &std::path::Path) -> bool {
        self.file.as_ref().is_some_and(|f| std::path::Path::new(&f.path) == path) || self.is_coming_file(path)
    }

    /// Delete fetched films (never the one open now). Returns how many were deleted.
    pub fn delete_fetched(&mut self, paths: &[PathBuf]) -> usize {
        let folder = self.fetch_folder();
        let mut gone = 0;
        for path in paths {
            if self.is_open_file(path) || path.parent() != Some(folder.as_path()) {
                continue;
            }
            if std::fs::remove_file(path).is_ok() {
                gone += 1;
                let _ = std::fs::remove_file(fetch::marker_path(path));
            }
        }
        gone
    }

    /// Start (or pick up again) fetching the room's movie from friends.
    pub fn start_fetch(&mut self) {
        if !self.films_open() {
            self.say_locked();
            return;
        }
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
                // On its way already for tonight: the room watches that same fetch fill up.
                if let Some((download, providers)) = self.coming_by_itself(&info.fingerprint) {
                    self.show_arriving(download, providers);
                    return;
                }
                let folder = self.fetch_folder();
                let download = match fetch::Download::create(&folder, &info.name, info.size, &info.fingerprint) {
                    Ok(download) => download,
                    Err(error) => {
                        self.toast(format!("Could not make room for the film: {error}"));
                        return;
                    }
                };
                let providers = std::sync::Arc::new(std::sync::Mutex::new(ids));
                self.show_arriving(download.clone(), providers.clone());
                (download, providers)
            }
        };
        self.net.send(Cmd::Fetch { download, providers });
        let names: Vec<String> = from.into_iter().map(|(_, name)| name).collect();
        self.toast(format!("Fetching the film from {}", names.join(" and ")));
        self.send_presence();
    }

    /// Make a film that is still arriving the open film.
    fn show_arriving(&mut self, download: std::sync::Arc<fetch::Download>, providers: std::sync::Arc<std::sync::Mutex<Vec<iroh::EndpointId>>>) {
        self.record_history();
        self.watched = false;
        if self.file.as_ref().is_some_and(|old| old.fingerprint != download.fingerprint) {
            self.messages.clear();
        }
        self.net.share.offer(None);
        self.file = Some(LocalFile { path: download.path.to_string_lossy().into_owned(), name: download.name.clone(), size: download.size, fingerprint: download.fingerprint.clone() });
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
        self.fetch = Some(Fetching { download, providers, finished: false });
        self.send_presence();
    }

    /// Keep the list of friends we fetch from current, notice when the file
    /// is whole, and say so when a friend starts fetching from us.
    pub fn tend_fetch(&mut self) {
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
        if f.download.refused() {
            // What arrived first is text or a list of other files, not a film. The fetch
            // stopped by itself before the player read a byte; put away what is left of it.
            let path = f.download.path.clone();
            self.fetch = None;
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(fetch::marker_path(&path));
            if self.file.as_ref().is_some_and(|file| std::path::Path::new(&file.path) == path) {
                // As it was before the fetch, for someone who has no film yet.
                self.file = None;
                self.episode = None;
            }
            self.toast(crate::media::NOT_A_FILM_FETCHED.to_string());
            self.send_presence();
            return;
        }
        if f.download.full() {
            // No room left on the disk. The fetch stopped by itself; what arrived stays where
            // it is, and pressing Fetch again later goes on from there.
            let path = f.download.path.clone();
            self.fetch = None;
            if self.file.as_ref().is_some_and(|file| std::path::Path::new(&file.path) == path) {
                self.file = None;
                self.episode = None;
            }
            self.toast(format!("Could not make room for the film: {}", std::io::Error::from(std::io::ErrorKind::StorageFull)));
            self.send_presence();
            return;
        }
        // One that comes for tonight has its own people to ask (`tend_copy`).
        if self.coming_by_itself(&f.download.fingerprint).is_none() {
            let holders: Vec<iroh::EndpointId> = self.members.iter().filter(|(_, m)| m.fresh() && m.file.as_ref().is_some_and(|file| file.fingerprint == f.download.fingerprint && file.fetching.is_none() && file.sharing)).filter_map(|(id, _)| id.parse().ok()).collect();
            *f.providers.lock().unwrap() = holders;
        }
        if f.download.complete() {
            let path = f.download.path.clone();
            let whole = media::fingerprint(&path.to_string_lossy()).is_ok_and(|(_, found)| found == f.download.fingerprint);
            let fingerprint = f.download.fingerprint.clone();
            if let Some(f) = &mut self.fetch {
                f.finished = true;
            }
            if whole {
                self.net.share.offer(Some((fingerprint, path.clone())));
                self.net.share.set_allowed(self.gives_films());
                self.toast(format!("The whole film has arrived. It is saved in {}", path.parent().map_or(String::new(), |p| p.display().to_string())));
            } else {
                self.toast("The fetched film does not match the friend's copy. Try fetching it again.".into());
            }
            self.send_presence();
        }
    }

    /// Note in the private history where we are in the movie.
    pub fn record_history(&mut self) {
        self.save_waiting_chat();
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
        let started = Instant::now();
        if let Err(error) = self.history.save(folder) {
            eprintln!("could not save watch history: {error}");
        }
        // Everyone watching with us becomes (or stays) a friend, with this film.
        let now = chrono::Utc::now().timestamp();
        let poster = self.movie.as_ref().and_then(|m| m.poster.clone());
        let film = crate::friends::Film { fingerprint: &file.fingerprint, title: &title, poster: poster.as_deref() };
        let together: Vec<(String, String, Identity)> = self
            .members
            .iter()
            .filter(|(_, m)| m.fresh() && m.watching && !with.is_empty())
            .map(|(id, m)| (id.clone(), m.name.clone(), self.identity_of(id)))
            .collect();
        if !together.is_empty() {
            for (id, name, identity) in &together {
                // One evening makes only as many new friends as a room holds.
                if self.friends.get(id).is_none() {
                    if self.new_friends >= crate::places::MOST {
                        continue;
                    }
                    self.new_friends += 1;
                }
                self.friends.note(id, name, *identity, &film, now);
                if let Some(code) = self.addr_hints.get(id) {
                    self.friends.set_hint(id, code);
                }
            }
            if let Err(error) = self.friends.save(folder) {
                eprintln!("could not save friends: {error}");
            }
            // A film on a watch list shared with these friends is now watched.
            let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            let mut marked = false;
            for list in &mut self.lists.all {
                if !together.iter().any(|(id, _, _)| list.includes(id)) {
                    continue;
                }
                for e in list.entries.iter_mut().filter(|e| !e.is_watched() && e.removed_at == 0 && norm(&e.title) == norm(&title)) {
                    e.set_watched(true, now);
                    marked = true;
                }
            }
            if marked {
                self.lists_changed(true);
            }
        }
        // This happens every ten seconds of a film, between two frames: a slow disk (or a virus
        // scanner reading along) shows as a hitch, so it is worth knowing about.
        if started.elapsed() > Duration::from_millis(40) {
            crate::report::note(&format!("saving the history took {} ms", started.elapsed().as_millis()));
        }
    }

    /// The watch lists changed here (or arrived from a friend): save them, hand them to the
    /// door for friends who knock, and knock on theirs soon when the change is ours.
    pub fn lists_changed(&mut self, ours: bool) {
        self.update_holdings();
        if let Some(folder) = &self.data_folder {
            if let Err(error) = self.lists.save(folder) {
                eprintln!("could not save watch lists: {error}");
            }
        }
        self.net.friends.set_lists(self.lists.all.clone());
        if ours {
            self.knock_now();
        }
    }

    /// Which entries of each list we have a copy of (by title and year in the watch history).
    fn update_holdings(&mut self) {
        let mine: Vec<(String, String)> = self.history.movies.iter().filter(|m| at_hand(&m.path)).map(|m| (m.title.clone(), m.year.clone())).collect();
        let me = self.me.clone();
        let now = chrono::Utc::now().timestamp();
        for list in &mut self.lists.all {
            let have: Vec<String> = list.entries.iter().filter(|e| mine.iter().any(|(t, y)| same_title(t, y, &e.title, &e.year))).map(|e| e.id.clone()).collect();
            if list.has.get(&me).is_none_or(|(old, _)| *old != have) {
                list.has.insert(me.clone(), (have, now));
            }
        }
    }

    /// Make a watch list with these friends.
    pub fn new_list(&mut self, name: &str, friends: &[String]) -> String {
        let id = format!("{:016x}", rand::random::<u64>());
        let mut people = vec![crate::lists::Person { id: self.me.clone(), name: self.name.clone(), identity: self.my_identity() }];
        for f in friends {
            if let Some(friend) = self.friends.get(f) {
                people.push(crate::lists::Person { id: friend.id.clone(), name: friend.name.clone(), identity: friend.identity });
            }
        }
        let name = if name.trim().is_empty() { people.iter().skip(1).map(|p| p.name.clone()).collect::<Vec<_>>().join(", ") } else { name.trim().to_string() };
        self.lists.all.push(crate::lists::WatchList::new(id.clone(), &name, people, chrono::Utc::now().timestamp()));
        self.lists_changed(true);
        id
    }

    /// Leave a list: friends learn it, and it disappears here.
    pub fn leave_list(&mut self, id: &str) {
        let me = self.me.clone();
        if let Some(list) = self.lists.get_mut(id) {
            if !list.left.contains(&me) {
                list.left.push(me);
            }
        }
        self.lists_changed(true);
    }

    pub fn rename_list(&mut self, id: &str, name: &str) {
        if let Some(list) = self.lists.get_mut(id) {
            list.name = name.trim().chars().take(40).collect();
            list.name_at = chrono::Utc::now().timestamp();
        }
        self.lists_changed(true);
    }

    /// Look up what was pasted or shared (a title, a reel's link, an IMDb page).
    pub fn find_for_list(&mut self, list: &str, text: &str) {
        let asked = text.trim().to_string();
        if asked.is_empty() {
            return;
        }
        let Some(key) = self.tmdb_key.clone() else {
            self.toast("This copy of Lamma has no TMDB key, so it can't look films up".to_string());
            return;
        };
        self.matching = Some(Matching { list: list.to_string(), asked: asked.clone(), source: None, found: None });
        let (tx, ctx, list) = (self.fetch_tx.clone(), self.ctx.clone(), list.to_string());
        std::thread::spawn(move || {
            use crate::lists::Clue;
            let mut source = None;
            let found = match crate::lists::clue(&asked) {
                Clue::Imdb(id) => tmdb::find_imdb(&key, &id).map(|f| f.into_iter().collect()),
                Clue::Tmdb { series, id } => tmdb::by_id(&key, series, id).map(|f| f.into_iter().collect()),
                Clue::Link(url) => {
                    source = Some(url.clone());
                    crate::lists::read_link(&url).and_then(|words| search_guesses(&key, &crate::lists::guesses(&words)))
                }
                Clue::Words(words) => search_guesses(&key, &words),
            };
            let _ = tx.send(Fetched::Matches { list, asked, source, found });
            ctx.request_repaint();
        });
    }

    /// Put the chosen film or series on the list (with your "I'm in"), then fetch the rest
    /// of its details.
    pub fn add_to_list(&mut self, list: &str, found: &tmdb::Found, source: Option<String>) {
        let now = chrono::Utc::now().timestamp();
        let me = self.me.clone();
        let Some(l) = self.lists.get_mut(list) else { return };
        // One that was removed stays removed, in every friend's copy: the film comes back as
        // a new entry, which nobody's older copy of the list can take away again.
        if l.entries.iter().any(|e| e.removed_at == 0 && e.tmdb == found.id && e.series == found.series && found.id != 0) {
            self.toast(format!("{} is already on the list", found.title));
            self.lists_changed(true);
            return;
        }
        let id = format!("{:016x}", rand::random::<u64>());
        let mut votes = std::collections::BTreeMap::new();
        votes.insert(me.clone(), (crate::lists::Vote::In, now));
        l.entries.push(crate::lists::Entry {
            id: id.clone(),
            series: found.series,
            tmdb: found.id,
            title: found.title.clone(),
            year: found.year.clone(),
            poster: found.poster.clone(),
            backdrop: None,
            overview: found.overview.clone(),
            rating: found.rating,
            genres: Vec::new(),
            length: 0,
            trailer: None,
            source,
            added_by: me,
            added_at: now,
            votes,
            removed_at: 0,
            watched_at: 0,
        });
        let name = l.name.clone();
        self.toast(format!("{} added to {name}", found.title));
        self.lists_changed(true);
        if let (Some(key), true) = (self.tmdb_key.clone(), found.id != 0) {
            let (tx, ctx, list, series, tmdb_id) = (self.fetch_tx.clone(), self.ctx.clone(), list.to_string(), found.series, found.id);
            std::thread::spawn(move || {
                if let Ok(more) = tmdb::more(&key, series, tmdb_id) {
                    let _ = tx.send(Fetched::More { list, entry: id, more });
                    ctx.request_repaint();
                }
            });
        }
    }

    /// Your vote on an entry ("I'm in" or "Drop"); pressing the same again takes it back.
    pub fn vote(&mut self, list: &str, entry: &str, vote: crate::lists::Vote) {
        let me = self.me.clone();
        let now = chrono::Utc::now().timestamp();
        if let Some(e) = self.lists.get_mut(list).and_then(|l| l.entries.iter_mut().find(|e| e.id == entry)) {
            if e.vote_of(&me) == Some(vote) {
                e.votes.remove(&me);
            } else {
                e.votes.insert(me, (vote, now));
            }
        }
        self.lists_changed(true);
    }

    pub fn remove_from_list(&mut self, list: &str, entry: &str) {
        if let Some(e) = self.lists.get_mut(list).and_then(|l| l.entries.iter_mut().find(|e| e.id == entry)) {
            e.removed_at = chrono::Utc::now().timestamp();
        }
        self.lists_changed(true);
    }

    pub fn mark_watched(&mut self, list: &str, entry: &str) {
        if let Some(e) = self.lists.get_mut(list).and_then(|l| l.entries.iter_mut().find(|e| e.id == entry)) {
            e.set_watched(!e.is_watched(), chrono::Utc::now().timestamp());
        }
        self.lists_changed(true);
    }

    /// Move (or copy) an entry to another list.
    pub fn move_entry(&mut self, from: &str, entry: &str, to: &str, keep: bool) {
        let Some(e) = self.lists.all.iter().find(|l| l.id == from).and_then(|l| l.entries.iter().find(|e| e.id == entry)).cloned() else { return };
        let now = chrono::Utc::now().timestamp();
        if let Some(target) = self.lists.get_mut(to) {
            if !target.entries.iter().any(|x| x.tmdb == e.tmdb && x.series == e.series && x.removed_at == 0 && e.tmdb != 0) {
                let mut copy = e.clone();
                copy.id = format!("{:016x}", rand::random::<u64>());
                copy.added_at = now;
                copy.votes.retain(|who, _| target.members.iter().any(|p| p.id == *who));
                target.entries.push(copy);
            }
        }
        if !keep {
            if let Some(e) = self.lists.get_mut(from).and_then(|l| l.entries.iter_mut().find(|x| x.id == entry)) {
                e.removed_at = now;
            }
        }
        self.lists_changed(true);
    }

    /// Fetch a list's poster to disk once; the screens pick it up from there.
    pub fn want_list_poster(&mut self, path: &str) {
        let Some(folder) = self.data_folder.clone() else { return };
        if !self.posters_asked.insert(path.to_string()) || history::poster_file(&folder, path).exists() {
            return;
        }
        let (tx, ctx, path) = (self.fetch_tx.clone(), self.ctx.clone(), path.to_string());
        std::thread::spawn(move || {
            if let Ok(bytes) = tmdb::poster(&path) {
                let file = history::poster_file(&folder, &path);
                if let Some(parent) = file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(file, bytes);
                let _ = tx.send(Fetched::ListPoster { path });
                ctx.request_repaint();
            }
        });
    }

    /// Forget a friend (they come back if you watch together again).
    pub fn forget_friend(&mut self, id: &str) {
        self.friends.forget(id);
        if let Some(folder) = &self.data_folder {
            let _ = self.friends.save(folder);
            // Forgotten means gone from a list that was set aside as unreadable, too.
            crate::saved::forget_set_aside(&folder.join("friends.json"));
        }
        if self.tonight.forget(id) {
            self.evening_news();
        }
    }

    /// Add a subtitle file from this computer and send it to everyone.
    pub fn share_subtitle(&mut self, path: &str) {
        match subs::Subtitle::from_file(path, "You") {
            Ok(subtitle) => {
                self.toast(format!("Subtitles added: {}", subtitle.name));
                self.subtitle = Some(subtitle);
                self.send_subtitle();
            }
            Err(error) => self.toast(error),
        }
    }

    pub fn send_subtitle(&self) {
        let (true, Some(subtitle)) = (self.in_room(), &self.subtitle) else { return };
        for (index, total, data) in subtitle.pieces() {
            self.net.send(Cmd::Send(Body::Subtitle { id: subtitle.id, name: subtitle.name.clone(), index, total, data }));
        }
    }

    /// Give the shared subtitles to the player once a video is loaded, and
    /// again whenever the video changes.
    pub fn apply_subtitle(&mut self) {
        let (Some(subtitle), Some(p)) = (&self.subtitle, &self.player) else { return };
        let (Some(video), true) = (p.get_string("path"), p.get_f64("duration").is_some()) else { return };
        let wanted = (subtitle.id, video);
        if self.sub_applied.as_ref() != Some(&wanted) && p.add_subtitle(&subtitle.path.to_string_lossy(), &subtitle.name) {
            self.sub_applied = Some(wanted);
        }
    }

    /// Ask TMDB about the open file, in the background. Needs a key.
    pub fn look_up_movie(&mut self) {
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

    pub fn set_movie(&mut self, card: MovieCard) {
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

    pub fn poll_fetched(&mut self) {
        while let Ok(fetched) = self.fetch_rx.try_recv() {
            if matches!(fetched, Fetched::Movie { .. } | Fetched::Show { .. }) {
                self.looking_up = None;
            }
            match fetched {
                Fetched::Movie { found: Ok(Some(card)), .. } => {
                    if self.in_room() && self.speaks_for_film() {
                        self.net.send(Cmd::Send(Body::Movie(card.clone())));
                    }
                    // In someone else's room, the details on show stay the owner's film.
                    if !self.showing_owners_film {
                        self.set_movie(card);
                    } else {
                        self.settle_room_film(None);
                    }
                }
                Fetched::Movie { asked, found: Ok(None) } => self.toast(format!("TMDB has no match for \"{asked}\"")),
                Fetched::Show { found: Ok(Some(card)), .. } => {
                    if self.in_room() && self.speaks_for_film() {
                        self.net.send(Cmd::Send(Body::Show(card.clone())));
                    }
                    if !self.showing_owners_film {
                        self.set_show(card);
                    } else {
                        self.settle_room_film(None);
                    }
                }
                Fetched::Show { asked, found: Ok(None) } => self.toast(format!("TMDB has no series called \"{asked}\"")),
                Fetched::Show { found: Err(error), .. } => self.toast(error),
                Fetched::Movie { found: Err(error), .. } => self.toast(error),
                Fetched::Matches { list, asked, source, found } => {
                    if self.matching.as_ref().is_some_and(|m| m.list == list && m.asked == asked) {
                        // Exactly one sure answer (an IMDb or TMDB link): add it at once.
                        let sure = matches!(crate::lists::clue(&asked), crate::lists::Clue::Imdb(_) | crate::lists::Clue::Tmdb { .. });
                        match (&found, sure) {
                            (Ok(all), true) if all.len() == 1 => {
                                let pick = all[0].clone();
                                self.matching = None;
                                self.add_to_list(&list, &pick, source);
                            }
                            _ => {
                                if let Some(m) = &mut self.matching {
                                    m.found = Some(found);
                                }
                            }
                        }
                    }
                }
                Fetched::More { list, entry, more } => {
                    if let Some(e) = self.lists.get_mut(&list).and_then(|l| l.entries.iter_mut().find(|e| e.id == entry)) {
                        e.length = if e.series { more.seasons } else { more.runtime };
                        e.genres = more.genres;
                        e.trailer = more.trailer;
                        if e.backdrop.is_none() {
                            e.backdrop = more.backdrop;
                        }
                        self.lists_changed(true);
                    }
                }
                Fetched::ListPoster { .. } => {}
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
    pub fn poll_net(&mut self) {
        self.before_a_seat.retain(|(_, _, at, _)| at.elapsed() < WAIT_FOR_A_SEAT);
        // What waited for its sender's seat is heard right after that seat is taken.
        let mut seated: std::collections::VecDeque<NetEvent> = Default::default();
        while let Some(event) = seated.pop_front().or_else(|| self.net.events.try_recv().ok()) {
            // Only people with a seat in the room are heard: whoever has not said who they
            // are (so nobody sees them) cannot write, steer or change anything.
            let event = match event {
                NetEvent::Message { from, body, at, signed } if !matches!(body, Body::Presence { .. }) && !self.members.contains_key(&from) => {
                    if !matches!(body, Body::Bye) {
                        if self.before_a_seat.len() >= KEPT_BEFORE_A_SEAT {
                            self.before_a_seat.pop_front();
                        }
                        self.before_a_seat.push_back((from, body, at, signed));
                    }
                    continue;
                }
                event => event,
            };
            if let NetEvent::Message { from, body, at, signed } = &event {
                // Each person is heard for so much of each kind, and no more (see `pace`).
                // It is counted by when a message arrived, not by when this app got round to
                // it, so a window that was hidden for a while hears everything it missed.
                if crate::pace::Kind::of(body).is_some_and(|kind| !self.pace.hears(from, kind, *at)) {
                    continue;
                }
                if is_an_act(body) {
                    self.last_act.insert(from.clone(), Instant::now());
                }
                // Kept with the friend: from now on nothing unsigned is theirs.
                if *signed && self.friends.set_signs(from) {
                    if let Some(folder) = &self.data_folder {
                        let _ = self.friends.save(folder);
                    }
                }
            }
            match event {
                NetEvent::Joined { .. } if self.ignore_join => {}
                NetEvent::Joined { me, invite, opened } => {
                    println!("invite: {invite}");
                    if std::env::var_os("LAMMA_DEBUG").is_some() {
                        eprintln!("[{}] my id {me}", self.name);
                    }
                    // Friends keep how to reach us outside a room.
                    if let Some(code) = net::addr_code_of_invite(&invite) {
                        self.net.send(Cmd::Send(Body::Address { code }));
                    }
                    // Of an evening's room, the evening itself says who opened it.
                    let evening = self.tonight.all.iter().find(|e| net::same_room(&e.code, &invite)).map(|e| (e.by.clone(), e.proof.clone()));
                    let said = self.pending_host.take().or(evening.as_ref().map(|(by, _)| by.clone()));
                    let remembered = self.pending_opened.take().or(evening).filter(|(id, proof)| net::opened_by(&invite, id, proof));
                    self.link = Link::InRoom { invite };
                    self.me = me;
                    // Whoever opens a new room is its host, and the room's name proves it; a
                    // rejoined room keeps the one it had.
                    self.opened = if self.creating { opened.map(|proof| (self.me.clone(), proof)) } else { remembered };
                    self.room_host = if self.creating { Some(self.me.clone()) } else { self.opened.as_ref().map(|(id, _)| id.clone()).or(said) };
                    self.net_error = None;
                    self.toasts.resolve("net");
                    self.home = false;
                    self.page = Page::Main;
                    self.room_people.clear();
                    self.older_noticed.clear();
                    self.before_a_seat.clear();
                    (self.greet_due, self.last_greeting, self.new_friends) = (false, None, 0);
                    self.pace.clear();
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
                        RoomSettings { controller: only_me, rev: 1, ..self.prefs.room.clone() }.tidy()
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
                    self.enter_evening();
                }
                NetEvent::Linked => self.send_presence(),
                NetEvent::Rtt { peer, ms } => {
                    if let Some(m) = self.members.get_mut(&peer) {
                        m.rtt = Some(m.rtt.map_or(ms, |old| old * 0.7 + ms * 0.3));
                    }
                }
                NetEvent::OlderLamma { from } => {
                    // A friend whose Lamma signed before is here with one that does not.
                    if let Some(friend) = self.friends.get(&from) {
                        if self.older_noticed.insert(from) {
                            self.toasts.about(friend.identity, format!("{} is on an older Lamma", friend.name));
                        }
                    }
                }
                NetEvent::Message { from, body, at, signed } => match body {
                    Body::Presence { name, position, paused, file, ready, watching, identity, since_ms } => {
                        let known = self.members.contains_key(&from);
                        let m = self.members.entry(from.clone()).or_insert(Member { name: String::new(), claim: identity, since_ms, joined: Instant::now(), last_seen: at, rtt: None, position: None, paused: true, file: None, ready: false, watching: false });
                        let new_file = m.file.as_ref().map(|f| &f.fingerprint) != file.as_ref().map(|f| &f.fingerprint);
                        m.file = file;
                        m.claim = identity;
                        m.since_ms = since_ms;
                        m.ready = ready;
                        m.watching = watching;
                        // (The apps let a name be 24 letters long.)
                        m.name = name.chars().take(40).collect();
                        m.last_seen = at;
                        m.position = position;
                        m.paused = paused;
                        if !known {
                            // People who were here before us did not "join": the arrival screen shows them.
                            if self.connect_since.is_none() {
                                self.toasts.about(identity, format!("{} joined", self.members[&from].name));
                            }
                            // Their Lamma is from before messages were signed: say so once.
                            if !signed && self.older_noticed.insert(from.clone()) {
                                self.toasts.about(identity, format!("{} is on an older Lamma", self.members[&from].name));
                            }
                            // What they said just before their seat arrived is heard now.
                            let mut waiting = std::mem::take(&mut self.before_a_seat);
                            for (who, body, at, signed) in waiting.drain(..) {
                                if who == from {
                                    seated.push_back(NetEvent::Message { from: who, body, at, signed });
                                } else {
                                    self.before_a_seat.push_back((who, body, at, signed));
                                }
                            }
                            if self.room_people.len() < ROOM_PEOPLE {
                                self.room_people.insert(from.clone(), self.members[&from].name.chars().take(40).collect());
                                self.remember_room();
                            }
                            // Introduce ourselves to the newcomer, and tell them about the room:
                            // right away, or with the others who come in at the same moment.
                            self.greet_due = true;
                            if self.last_greeting.is_none_or(|at| at.elapsed() >= GREET_EVERY) {
                                self.greet();
                            }
                        }
                        if new_file {
                            self.follow_room_film();
                        }
                    }
                    Body::Settings(theirs) => {
                        let theirs = theirs.tidy();
                        // "Only X may play" names someone in the room, or is left as it was. A guest
                        // who has no settings yet takes the room's as they are.
                        let steers = theirs.controller.as_ref().is_none_or(|c| *c == self.me || self.members.contains_key(c));
                        if (steers || theirs.controller == self.room.controller || self.room.rev == 0) && self.room.is_older_than(&theirs, &self.me, &from) {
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
                            // Written "later than now" counts as written now, so it does not
                            // stay the last line for ever.
                            at: at.min(chrono::Utc::now().timestamp()),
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
                        if self.moments.len() < settings::MOST_MOMENTS && !self.moments.iter().any(|m| m.id == id) {
                            self.moments.push(moment);
                        }
                        self.float(who.clone(), identity.character, sticker);
                        self.toasts.about(identity, format!("{who} pinned a moment at {}", clock(at)));
                    }
                    Body::Bye => {
                        if self.troubled.remove(&from).is_some() {
                            self.toasts.resolve(&format!("trouble-{from}"));
                        }
                        if let Some(m) = self.members.remove(&from) {
                            let identity = self.identity_of(&from);
                            self.toasts.about(identity, format!("{} left", m.name));
                        }
                    }
                    Body::Cover { on } => {
                        // Only the room's owner covers the picture.
                        if self.room_host.as_deref() == Some(from.as_str()) {
                            let who = self.members.get(&from).map_or("The host".to_string(), |m| m.name.clone());
                            self.covered = on.then(|| (who, Instant::now()));
                        }
                    }
                    Body::Skips { id, name, index, total, data } => {
                        if self.skip_text.as_ref().is_some_and(|(mine, _)| *mine == id) {
                            continue;
                        }
                        // One person shares only so many files in a row (see `pace`).
                        if !self.skip_inbox.knows(id) && !self.pace.hears(&from, crate::pace::Kind::File, at) {
                            continue;
                        }
                        match self.skip_inbox.add(id, &name, index, total, data) {
                            Some(Ok((name, text))) => match crate::skips::parse(&name, &text) {
                                Ok(list) => {
                                    let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                                    self.toast(format!("{who} added a skip file: {} scenes", list.cuts.len()));
                                    self.skips = Some(list);
                                    self.skip_text = Some((id, text));
                                }
                                Err(error) => self.toast(error),
                            },
                            Some(Err(error)) => self.toast(error),
                            None => {}
                        }
                    }
                    Body::SkipFilter { kinds, from_level, shift } => {
                        self.skip_filter = crate::skips::Filter::unpack(kinds, from_level, shift);
                    }
                    Body::Address { code } => {
                        if code.len() < 2048 {
                            if self.friends.set_hint(&from, &code) {
                                if let Some(folder) = &self.data_folder {
                                    let _ = self.friends.save(folder);
                                }
                            }
                            self.addr_hints.insert(from.clone(), code);
                        }
                    }
                    Body::LastPlace { at } => {
                        if let Some(m) = self.members.get(&from) {
                            let place = settings::LastPlace { id: from.clone(), who: m.name.clone(), identity: self.identity_of(&from), at, when: chrono::Utc::now().timestamp() };
                            self.keep_last_places(vec![place]);
                        }
                    }
                    Body::LastPlaces { places } => {
                        let places = places
                            .into_iter()
                            .take(settings::MOST_PLACES)
                            .filter(|(id, _, _, at, _)| *id != self.me && id.len() <= 80 && at.is_finite() && *at >= 0.0)
                            .map(|(id, who, identity, at, when)| settings::LastPlace { id, who: who.chars().take(40).collect(), identity, at, when })
                            .collect();
                        self.keep_last_places(places);
                    }
                    Body::StartAt { position } => {
                        if position.is_finite() && position >= 0.0 && self.stage == Stage::Lobby {
                            self.start_at = Some(position);
                            self.pending_seek = Some(position);
                            let who = self.members.get(&from).map_or("Someone".to_string(), |m| m.name.clone());
                            let identity = self.identity_of(&from);
                            self.toasts.about(identity, format!("{who} chose to continue from {}", clock(position)));
                        }
                    }
                    Body::Movie(card) => {
                        self.heard_cards.insert(from.clone(), HeardCard::Movie(card));
                        self.settle_room_film(Some(&from));
                    }
                    Body::Show(card) => {
                        self.heard_cards.insert(from.clone(), HeardCard::Show(card));
                        self.settle_room_film(Some(&from));
                    }
                    Body::Host { id } => {
                        // A word fills a gap, and the first one stays: saying "the host is me"
                        // takes nothing. Where the room proves who opened it, no word is needed.
                        if self.room_host.is_none() && self.opened.is_none() {
                            self.room_host = Some(id);
                            self.remember_room();
                            self.settle_room_film(None);
                            self.follow_room_film();
                        }
                    }
                    Body::OpenedBy { id, proof } => {
                        let Link::InRoom { invite } = &self.link else { continue };
                        if self.opened.is_none() && net::opened_by(invite, &id, &proof) {
                            self.opened = Some((id.clone(), proof));
                            if self.room_host.as_ref() != Some(&id) {
                                // Whoever was taken for the host until now did not open this room.
                                self.room_host = Some(id);
                                self.covered = None;
                                self.settle_room_film(None);
                                self.follow_room_film();
                            }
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
                        // One person shares only so many files in a row (see `pace`).
                        if !self.sub_inbox.knows(id) && !self.pace.hears(&from, crate::pace::Kind::File, at) {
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
                        self.start_at = None;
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
                NetEvent::Lists { from, lists } => {
                    if self.friends.get(&from).is_some() && self.lists.receive(&from, &self.me.clone(), lists, chrono::Utc::now().timestamp()) {
                        self.lists_changed(false);
                    }
                }
                NetEvent::Knocked { from } => {
                    // They just opened Lamma (or knocked on their round): knock back, so they
                    // show as online here too without waiting for our next round.
                    // Their news may have changed (they opened or left a room): knock back,
                    // unless we just did, so two apps don't answer each other forever.
                    let recent = self.knocked_at.get(&from).is_some_and(|at| at.elapsed() < Duration::from_secs(3));
                    if let (false, true, Some(friend)) = (recent, self.prefs.show_online, self.friends.get(&from)) {
                        let hint = friend.hint.clone();
                        self.knocked_at.insert(from.clone(), Instant::now());
                        self.net.send(Cmd::Knock { friends: vec![(from, hint)] });
                    }
                }
                NetEvent::Tonight { from, evenings } => self.hear_evenings(&from, evenings),
                NetEvent::Measured { evening, found } => self.hear_measure(evening, found),
                NetEvent::FriendStatus { id, status } => {
                    self.friend_status.insert(id, (status, Instant::now()));
                }
                NetEvent::Invited { from, film, invite } => {
                    // Only friends get through the door; still, check they are ours.
                    if let Some(friend) = self.friends.get(&from) {
                        // In the middle of a film the invitation is a notice, so the picture stays
                        // clear; anywhere else it takes the whole screen.
                        let quiet = self.player_showing() || self.calling_from.as_ref().is_some_and(|(who, _)| *who != from);
                        if quiet {
                            let words = if film.is_empty() { format!("{} asks you over. Press to join", friend.name) } else { format!("{} asks you over to watch {film}. Press to join", friend.name) };
                            self.toasts.offer(format!("invite-{from}"), words, friend.identity);
                        } else {
                            self.calling_from = Some((from.clone(), Instant::now()));
                            // Ask their Lamma who is in the room, for the invitation to show.
                            self.knock_now();
                        }
                        self.invitations.insert(from, (film, invite));
                        self.ctx.request_repaint();
                    }
                }
                NetEvent::InviteSent { friend, reached } => {
                    let name = self.friends.get(&friend).map_or("Your friend".to_string(), |f| f.name.clone());
                    if reached {
                        self.toasts.success(format!("{name} has your invitation"));
                    } else {
                        self.toast(format!("{name}'s Lamma isn't open right now"));
                    }
                }
                NetEvent::Left => {
                    if std::mem::take(&mut self.ignore_join) {
                        // The cancelled try has wound down; nothing of ours to tidy.
                        continue;
                    }
                    crate::report::note("left the room");
                    self.save_waiting_chat();
                    self.pace.clear();
                    self.room = RoomSettings { controller: None, ..self.prefs.room.clone() };
                    self.link = Link::Solo;
                    self.members.clear();
                    self.last_act.clear();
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
                    self.opened = None;
                    self.heard_cards.clear();
                    self.followed_file = None;
                    if std::mem::take(&mut self.showing_owners_film) {
                        // Out of their room, the details are our own file's again.
                        self.movie = None;
                        self.show = None;
                        self.look_up_movie();
                    }
                    self.covered = None;
                    self.skips = None;
                    self.skip_text = None;
                    self.in_cut = None;
                    self.start_at = None;
                    self.outbox.clear();
                    self.cut_off = None;
                    self.home = true;
                    self.load_saved_chat();
                    if let Some(code) = self.join_after_leave.take() {
                        self.join_code = code;
                        self.join_room();
                    }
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
            if self.greet_due && self.last_greeting.is_none_or(|at| at.elapsed() >= GREET_EVERY) {
                self.greet();
            }
            // Leaving says goodbye. Someone silent has connection trouble and keeps their seat;
            // only after a long silence are they taken to have gone (the app crashed, say).
            let share = self.net.share.clone();
            self.members.retain(|id, m| {
                let here = m.last_seen.elapsed() < Duration::from_secs(20 * 60);
                if let (false, Ok(id)) = (here, id.parse()) {
                    // No seat any more: nothing more of the film for them either.
                    share.forget(&id);
                }
                here
            });
            self.forget_who_left();
            self.save_chat_when_due();
            self.watch_connections();
            self.maybe_start();
        }
        self.mind_skips();
        self.tend_friends();
    }

    /// Tell whoever just took a seat who we are and what this room is watching. Everyone in
    /// the room hears it, so newcomers who arrive together are told together (`GREET_EVERY`).
    fn greet(&mut self) {
        self.greet_due = false;
        self.last_greeting = Some(Instant::now());
        self.send_presence();
        // Only someone on the room's film says what it is (see `speaks_for_film`).
        if !self.speaks_for_film() {
        } else if let Some(card) = &self.show {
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
        if let Some((id, proof)) = &self.opened {
            self.net.send(Cmd::Send(Body::OpenedBy { id: id.clone(), proof: proof.clone() }));
        }
        if let Some(code) = self.my_addr_code() {
            self.net.send(Cmd::Send(Body::Address { code }));
        }
        self.send_skips();
        if self.covered.is_some() && self.is_owner() {
            self.net.send(Cmd::Send(Body::Cover { on: true }));
        }
        if !self.last_places.is_empty() {
            let places = self.last_places.iter().map(|p| (p.id.clone(), p.who.clone(), p.identity, p.at, p.when)).collect();
            self.net.send(Cmd::Send(Body::LastPlaces { places }));
        }
        if let Some(position) = self.start_at {
            self.net.send(Cmd::Send(Body::StartAt { position }));
        }
        self.send_subtitle();
        if self.room.rev > 0 {
            self.net.send(Cmd::Send(Body::Settings(self.room.clone())));
        }
    }

    /// What is kept about each person in the room goes with them once enough of it has
    /// piled up, so a crowd passing through leaves nothing behind.
    fn forget_who_left(&mut self) {
        let most = self.members.len() + 2 * crate::places::MOST;
        if self.last_act.len() > most {
            self.last_act.retain(|id, _| self.members.contains_key(id));
        }
        if self.heard_cards.len() > most {
            self.heard_cards.retain(|id, _| self.members.contains_key(id) || self.room_host.as_ref() == Some(id));
        }
        if self.addr_hints.len() > most {
            self.addr_hints.retain(|id, _| self.members.contains_key(id));
        }
        if self.older_noticed.len() > most {
            self.older_noticed.retain(|id| self.members.contains_key(id));
        }
        if self.pace.len() > 8 * most {
            self.pace.keep(|id| self.members.contains_key(id));
        }
    }

    /// Is this person the room's owner (the crown)? Alone in a room, you are.
    pub fn is_owner(&self) -> bool {
        self.in_room() && self.room_host.as_ref().is_none_or(|h| *h == self.me)
    }

    /// Whether our file is the room's film: we own the room, or we hold the owner's file
    /// (or a copy of the same length). Only then do we tell the room what the film is, so a
    /// guest who walks in with last week's film open doesn't rename the room's.
    fn speaks_for_film(&self) -> bool {
        if self.is_owner() {
            return true;
        }
        let theirs = self.room_host.as_ref().and_then(|h| self.members.get(h)).and_then(|m| m.file.as_ref());
        match (&self.file, theirs) {
            (Some(mine), Some(f)) => mine.fingerprint == f.fingerprint || (f.duration > 0.0 && (f.duration - self.my_duration()).abs() < 2.0),
            // Before we have heard the owner's file, say nothing.
            _ => false,
        }
    }

    /// Decides whose film details are on show. The room's film is its owner's: once the owner
    /// has announced it, that is what everyone sees, whatever file they have open themselves.
    /// Anyone else's word (`from`) only fills a gap.
    fn settle_room_film(&mut self, from: Option<&str>) {
        if !self.in_room() || self.is_owner() {
            // The owner keeps their own film's details, unless they have none at all.
            if let (true, Some(from)) = (self.movie.is_none() && self.show.is_none() && self.looking_up.is_none(), from) {
                self.take_heard(from);
            }
            return;
        }
        let owner = self.room_host.clone();
        if let Some(owner) = owner.filter(|o| self.heard_cards.contains_key(o)) {
            if from.is_none_or(|f| f == owner) {
                self.showing_owners_film = !self.speaks_for_film();
                self.take_heard(&owner);
            }
        } else if let (true, Some(from)) = (self.movie.is_none() && self.show.is_none(), from) {
            self.take_heard(from);
        }
    }

    fn take_heard(&mut self, from: &str) {
        match self.heard_cards.get(from).cloned() {
            Some(HeardCard::Movie(card)) => {
                if self.episode.is_none() || self.showing_owners_film {
                    self.looking_up = None;
                    if self.showing_owners_film {
                        self.show = None;
                    }
                    self.set_movie(card);
                }
            }
            Some(HeardCard::Show(card)) => {
                self.looking_up = None;
                self.set_show(card);
            }
            None => {}
        }
    }

    /// In a friend's room with a different film open: if the room's film is one we have
    /// watched before and the file is still there, open it, so we arrive on the right film.
    fn follow_room_film(&mut self) {
        if !self.in_room() || self.is_owner() || self.stage != Stage::Lobby {
            return;
        }
        let Some(theirs) = self.room_host.as_ref().and_then(|h| self.members.get(h)).and_then(|m| m.file.clone()) else { return };
        if theirs.fetching.is_some() || self.file.as_ref().is_some_and(|f| f.fingerprint == theirs.fingerprint) {
            return;
        }
        if self.followed_file.as_deref() == Some(&theirs.fingerprint) {
            return;
        }
        self.followed_file = Some(theirs.fingerprint.clone());
        let mine = self.history.movies.iter().find(|m| m.fingerprint == theirs.fingerprint && at_hand(&m.path)).map(|m| m.path.clone());
        if let Some(path) = mine {
            self.open_path(&path);
            // Only say so if it really opened (a film lent by the phone may have been taken back).
            if self.file.as_ref().is_some_and(|f| f.fingerprint == theirs.fingerprint) {
                self.toast("Opened your copy of the film this room is watching".into());
            }
        }
    }

    /// The owner covers the picture for everyone, or uncovers it.
    pub fn set_cover(&mut self, on: bool) {
        if !self.is_owner() {
            return;
        }
        self.covered = on.then(|| (self.name.clone(), Instant::now()));
        self.net.send(Cmd::Send(Body::Cover { on }));
    }

    /// Read a skip file from this computer and give it to the room.
    pub fn share_skips(&mut self, path: &str) {
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let read = std::fs::metadata(path)
            .map_err(|e| e.to_string())
            .and_then(|m| if m.len() as usize > crate::skips::MAX_BYTES { Err(format!("{name} is too large for a skip file")) } else { Ok(()) })
            .and_then(|_| std::fs::read(path).map_err(|e| e.to_string()))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        match read.and_then(|text| crate::skips::parse(&name, &text).map(|list| (list, text))) {
            Ok((list, text)) => {
                let counts = list.counts();
                self.toast(format!("Skip file added: {} scenes of sex or nudity, {} of violence, {} of language", counts[0], counts[1], counts[2]));
                self.skips = Some(list);
                self.skip_text = Some((rand::random(), text));
                self.send_skips();
            }
            Err(error) => self.toast(error),
        }
    }

    fn send_skips(&self) {
        let (true, Some((id, text)), Some(list)) = (self.in_room(), &self.skip_text, &self.skips) else { return };
        for (index, total, data) in crate::skips::pieces(text) {
            self.net.send(Cmd::Send(Body::Skips { id: *id, name: list.name.clone(), index, total, data }));
        }
        let (kinds, from_level, shift) = self.skip_filter.pack();
        self.net.send(Cmd::Send(Body::SkipFilter { kinds, from_level, shift }));
    }

    /// Change what the room skips, for everyone.
    pub fn change_skip_filter(&mut self, change: impl FnOnce(&mut crate::skips::Filter)) {
        change(&mut self.skip_filter);
        if self.in_room() {
            let (kinds, from_level, shift) = self.skip_filter.pack();
            self.net.send(Cmd::Send(Body::SkipFilter { kinds, from_level, shift }));
        }
    }

    /// Is the picture hidden right now, and why (for the words over the black)?
    pub fn picture_hidden(&self) -> Option<String> {
        if let Some((who, _)) = &self.covered {
            return Some(format!("Covered by {who}"));
        }
        match &self.in_cut {
            Some(cut) if cut.action == crate::skips::Action::Skip => Some(format!("Skipping a scene · {}", cut.kind.label().to_lowercase())),
            Some(cut) if cut.action == crate::skips::Action::Blank => Some(format!("Picture hidden for a moment · {}", cut.kind.label().to_lowercase())),
            _ => None,
        }
    }

    /// Every frame: hide or silence a skipped scene here, and (for one person in the room)
    /// jump everyone past it.
    fn mind_skips(&mut self) {
        let watching = self.stage == Stage::Watching;
        let now = if watching && self.skips.is_some() { self.my_position() } else { None };
        let cut = match (&self.skips, now, watching) {
            (Some(list), Some(t), true) => list.at(&self.skip_filter, t),
            _ => None,
        };
        let silence = self.covered.is_some() || cut.as_ref().is_some_and(|c| c.action != crate::skips::Action::Blank);
        if let Some(p) = &self.player {
            if silence && !self.muted_for_cut {
                // Remember whether you had muted it yourself, to leave it as you had it.
                self.kept_mute = p.get_bool("mute");
                let _ = p.mpv.set_property("mute", true);
                let _ = p.mpv.set_property("sub-visibility", false);
                self.muted_for_cut = true;
            } else if !silence && self.muted_for_cut {
                let _ = p.mpv.set_property("mute", self.kept_mute);
                let _ = p.mpv.set_property("sub-visibility", true);
                self.muted_for_cut = false;
            }
        }
        // One person jumps the room past a scene: the owner if they're watching, otherwise
        // whoever's id comes first; everyone else hides it until the jump arrives.
        if let Some(c) = cut.as_ref().filter(|c| c.action == crate::skips::Action::Skip) {
            let owner_watching = self.room_host.as_ref().and_then(|h| self.members.get(h)).is_some_and(|m| m.fresh() && m.watching);
            let me_first = self.members.iter().filter(|(_, m)| m.fresh() && m.watching).all(|(id, _)| self.me < *id);
            let i_jump = self.is_owner() || (!owner_watching && me_first);
            let fresh_jump = self.jumped_to.is_some_and(|(end, at)| (end - c.end).abs() < 0.5 && at.elapsed() < Duration::from_secs(4));
            if i_jump && !fresh_jump {
                self.jumped_to = Some((c.end, Instant::now()));
                self.act(Act::Seek(c.end + 0.1));
                self.toast(format!("Skipped a scene · {}", c.kind.label().to_lowercase()));
            }
        }
        self.in_cut = cut;
    }

    /// How friends can reach us outside a room, taken from our own invite.
    fn my_addr_code(&self) -> Option<String> {
        match &self.link {
            Link::InRoom { invite } => net::addr_code_of_invite(invite),
            _ => None,
        }
    }

    /// What friends who knock are told, and knocking on theirs every half minute.
    pub fn tend_friends(&mut self) {
        if self.last_tend.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        if self.last_tend.is_none() {
            self.net.friends.set_lists(self.lists.all.clone());
        }
        self.last_tend = Some(Instant::now());
        let ids: Vec<String> = self.friends.iter().map(|f| f.id.clone()).collect();
        self.net.friends.set_friends(&ids);
        let visible = self.prefs.show_online;
        let status = visible.then(|| crate::knock::Status {
            name: self.name.clone(),
            identity: self.my_identity(),
            room: match &self.link {
                Link::InRoom { invite } => Some(crate::knock::RoomPeek {
                    film: self.film_title().unwrap_or_default(),
                    people: std::iter::once(self.name.clone()).chain(self.members.values().filter(|m| m.fresh()).map(|m| m.name.clone())).collect(),
                    invite: net::rejoin_code(invite, &[self.me.clone()]).unwrap_or_else(|| invite.clone()),
                }),
                _ => None,
            },
        });
        let news = status.as_ref().map(|s| (s.room.is_some(), s.room.as_ref().map(|r| r.film.clone()).unwrap_or_default()));
        if news != self.told {
            if self.told.is_some() {
                self.last_knock = None;
            }
            self.told = news;
        }
        self.net.friends.set_status(status);
        if !visible {
            self.friend_status.clear();
            return;
        }
        if ids.is_empty() || self.last_knock.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            return;
        }
        self.last_knock = Some(Instant::now());
        // Friends in this very room don't need a knock.
        let knocks: Vec<(String, Option<String>)> = self.friends.iter().filter(|f| self.members.get(&f.id).is_none_or(|m| !m.fresh())).map(|f| (f.id.clone(), f.hint.clone())).collect();
        if !knocks.is_empty() {
            for (id, _) in &knocks {
                self.knocked_at.insert(id.clone(), Instant::now());
            }
            self.net.send(Cmd::Knock { friends: knocks });
        }
    }

    /// Knock on every friend's door now (the friends list was opened, say).
    pub fn knock_now(&mut self) {
        self.last_knock = None;
        self.last_tend = None;
    }

    /// Is this friend's Lamma open right now, and are they in a room?
    pub fn friend_now(&self, id: &str) -> Option<&crate::knock::Status> {
        // A friend in this room is right here: no need to show them elsewhere.
        if self.members.get(id).is_some_and(Member::fresh) {
            return None;
        }
        self.friend_status.get(id).and_then(|(s, at)| s.as_ref().filter(|_| at.elapsed() < Duration::from_secs(95)))
    }

    /// Ask a friend over to this room.
    pub fn invite_friend(&mut self, id: &str) {
        let Link::InRoom { invite } = &self.link else { return };
        let Some(friend) = self.friends.get(id) else { return };
        let code = net::rejoin_code(invite, &[self.me.clone()]).unwrap_or_else(|| invite.clone());
        let film = self.film_title().unwrap_or_default();
        self.net.send(Cmd::Invite { friend: id.to_string(), hint: friend.hint.clone(), film, invite: code });
        self.toast(format!("Asking {} over…", friend.name));
    }

    /// The invitation to show full screen, if a friend is asking you over right now.
    /// Left unanswered for a minute and a half, it steps aside into a notice.
    pub fn calling(&mut self) -> Option<Calling> {
        let (from, since) = self.calling_from.clone()?;
        if since.elapsed() > Duration::from_secs(90) || self.player_showing() {
            self.answer_calling(false);
            return None;
        }
        if let Some(call) = self.evening_calling(&from, since) {
            return call;
        }
        let Some(friend) = self.friends.get(&from) else {
            self.calling_from = None;
            return None;
        };
        let (name, identity) = (friend.name.clone(), friend.identity);
        let film = self.invitations.get(&from).map(|(film, _)| film.clone()).unwrap_or_default();
        // Who is already there, besides the friend who asked (their name comes first).
        let people = self.friend_now(&from).and_then(|s| s.room.as_ref()).map(|r| r.people.iter().skip(1).cloned().collect()).unwrap_or_default();
        let line = format!("{name} is asking you over");
        Some(Calling { from, name, identity, line, film, people, since })
    }

    /// Answer the invitation on show: join the friend's room, or not now. "Not now" keeps the
    /// invitation as a notice that can still be pressed.
    pub fn answer_calling(&mut self, join: bool) {
        let Some((from, _)) = self.calling_from.take() else { return };
        if self.answer_evening_call(&from, join).is_some() {
        } else if join {
            self.join_friend(&from);
        } else if let (Some(friend), Some((film, _))) = (self.friends.get(&from), self.invitations.get(&from)) {
            let words = if film.is_empty() { format!("{}'s room is open. Press to join", friend.name) } else { format!("{} is watching {film}. Press to join", friend.name) };
            self.toasts.offer(format!("invite-{from}"), words, friend.identity);
        }
        self.ctx.request_repaint();
    }

    /// Go to a friend's room: theirs from an invitation, or the one they are in.
    pub fn join_friend(&mut self, id: &str) {
        if self.answer_evening_call(id, true).is_some() {
            return;
        }
        let code = self.invitations.remove(id).map(|(_, code)| code).or_else(|| self.friend_now(id).and_then(|s| s.room.as_ref()).map(|r| r.invite.clone()));
        let Some(code) = code else { return };
        if self.calling_from.as_ref().is_some_and(|(who, _)| who == id) {
            self.calling_from = None;
        }
        self.toasts.resolve(&format!("invite-{id}"));
        self.go_to_room(code);
    }

    /// Into the room this code leads to, out of the one we are in.
    fn go_to_room(&mut self, code: String) {
        if self.in_room() {
            // The friend's room opens once this one has closed (one room at a time).
            self.join_after_leave = Some(code);
            self.leave_room();
        } else {
            self.join_code = code;
            self.join_room();
        }
    }

    /// The film's name as friends should see it.
    pub fn film_title(&self) -> Option<String> {
        self.movie.as_ref().map(|m| m.title.clone()).or_else(|| self.episode.as_ref().map(|e| e.show.clone())).or_else(|| self.file.as_ref().map(|f| media::title_from_name(&f.name)))
    }

    /// When everyone in the lobby is ready, one member (the one with the
    /// lowest id, so exactly one) tells the room to start.
    pub fn maybe_start(&mut self) {
        if self.stage != Stage::Lobby || !self.ready || self.start_sent || self.file.is_none() {
            return;
        }
        // Someone with connection trouble is waited for, for a couple of minutes.
        let waiting: Vec<&Member> = self.members.values().filter(|m| m.last_seen.elapsed() < Duration::from_secs(120) && !m.watching).collect();
        let everyone_ready = !waiting.is_empty() && waiting.iter().all(|m| m.ready && m.file.is_some());
        let i_lead = self.members.iter().filter(|(_, m)| m.fresh() && !m.watching).all(|(id, _)| self.me < *id);
        if everyone_ready && i_lead {
            // Start from whoever is furthest into the movie, so someone who
            // resumed with "Continue" brings the room to that spot.
            // A place the room chose ("Continue from where we left") wins.
            let position = self.start_at.take().unwrap_or_else(|| waiting.iter().filter_map(|m| m.position).fold(self.my_position().unwrap_or(0.0), f64::max));
            self.net.send(Cmd::Send(Body::Start { position }));
            self.start_sent = true;
            self.begin_countdown(position, self.countdown());
        }
    }

    pub fn begin_countdown(&mut self, position: f64, delay: Duration) {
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
    pub fn copy_check(&self, theirs: Option<&FileInfo>) -> (String, Color32) {
        match (&self.file, theirs) {
            (_, None) => ("No file yet".into(), DIM),
            (None, Some(f)) => (format!("Has {}", media::size_text(f.size)), DIM),
            (_, Some(f)) if f.fetching.is_some() => (format!("Fetching · {}%", f.fetching.unwrap_or(0)), WARN),
            (Some(mine), Some(f)) if mine.fingerprint == f.fingerprint => ("Same file as yours".into(), GOOD),
            (Some(_), Some(f)) if f.duration > 0.0 && (f.duration - self.my_duration()).abs() < 2.0 => ("Different copy, same length".into(), WARN),
            (Some(_), Some(_)) => ("Different file from yours".into(), color::BAD),
        }
    }

    pub fn toast(&mut self, text: String) {
        if std::env::var_os("LAMMA_DEBUG").is_some() {
            eprintln!("[{}] {text}", self.name);
        }
        self.toasts.info(text);
    }

    pub fn set_paused(&self, paused: bool) {
        if let Some(p) = &self.player {
            let _ = p.mpv.set_property("pause", paused);
        }
    }

    /// Play, pause, seek or sync pressed by someone else in the room.
    pub fn remote_control(&mut self, who: &str, identity: Identity, body: Body) {
        use ld::who_pressed::Control;
        // The place they jumped to comes from their message: our own player takes a moment
        // to land there, and would still give the old place.
        let sought = if let Body::Seek { position } = &body { Some(*position) } else { None };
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
                self.wear_colour_of(Some(identity));
                self.who.record(Control::Sync, who, Some(identity));
                self.autohide.wake();
                self.sync_now(Some((who, identity)));
                None
            }
            _ => None,
        };
        // Moving to the place the room chose to continue from was already announced.
        let chosen = |p: f64| self.start_at.is_some_and(|at| (at - p).abs() < 0.6) && self.stage == Stage::Lobby;
        let control = control.filter(|c| !(*c == ld::who_pressed::Control::Seek && sought.or(self.my_position()).is_some_and(chosen)));
        if let Some(control) = control {
            self.wear_colour_of(Some(identity));
            let mut line = self.who.record(control, who, Some(identity));
            if let (Control::Seek, Some(position)) = (control, sought.or(self.my_position())) {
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
    pub fn act(&mut self, act: Act) {
        if matches!(act, Act::TogglePause | Act::Seek(_)) && !self.in_lobby() && !self.can_control() {
            let who = self.room.controller.as_ref().and_then(|id| self.members.get(id)).map_or("one person".to_string(), |m| m.name.clone());
            self.toast(format!("Only {who} can play, pause and seek in this room"));
            return;
        }
        if matches!(act, Act::TogglePause | Act::Seek(_) | Act::SyncNow) && !self.in_lobby() {
            self.wear_colour_of(None);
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
    pub fn positions(&self) -> Vec<(String, f64, bool)> {
        let Some(mine) = self.my_position() else { return Vec::new() };
        if self.stage != Stage::Watching {
            return Vec::new();
        }
        self.positions_from(mine, self.player.as_ref().is_none_or(|p| p.get_bool("pause")))
    }

    /// The same, when our own place is already known.
    pub fn positions_from(&self, mine: f64, paused: bool) -> Vec<(String, f64, bool)> {
        if self.stage != Stage::Watching {
            return Vec::new();
        }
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
    pub fn sync_now(&mut self, pressed_by: Option<(&str, Identity)>) {
        let who = pressed_by.map_or("You", |p| p.0);
        // Someone with connection trouble: Sync waits for them instead.
        if self.wait_for_troubled(who) {
            return;
        }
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
    pub fn react(&mut self, sticker: Sticker) {
        self.send_or_hold(Body::Reaction { sticker: sticker.clone() });
        let character = self.my_identity().character;
        self.float(String::new(), character, sticker);
    }

    /// Start a reaction rising over the film, at a random spot.
    pub fn float(&mut self, who: String, character: ld::identity::Character, sticker: Sticker) {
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
    pub fn tray_stickers(&self) -> Vec<Sticker> {
        if self.prefs.emoji_noto {
            emoji_sets::TRAY.iter().map(|e| Sticker::Emoji(emoji::key_of(e))).collect()
        } else {
            ld::identity::Reaction::ALL.iter().map(|r| Sticker::Character(*r)).collect()
        }
    }

    pub fn countdown(&self) -> Duration {
        // Even with the countdown off, a short beat lets every screen settle on the same frame.
        Duration::from_secs(u64::from(self.room.countdown)).max(Duration::from_millis(600))
    }

    /// The key our own character is filed under: the room id, or "me" alone.
    pub fn my_key(&self) -> String {
        if self.me.is_empty() { "me".to_string() } else { self.me.clone() }
    }

    pub fn my_identity(&self) -> Identity {
        self.identities.get(&self.my_key()).copied().unwrap_or(self.prefs.identity)
    }

    /// A member's character after the room's rule.
    pub fn identity_of(&self, member: &str) -> Identity {
        self.identities.get(member).copied().or_else(|| self.members.get(member).map(|m| m.claim)).unwrap_or_default()
    }

    /// Run the room's rule over everyone's wishes. Every app gets the same answer.
    pub fn resolve_identities(&mut self) {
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
                    format!("{} is someone else's colour here, so you're {} here", want.badge.label(), got.badge.label().to_lowercase())
                };
                self.toast(text);
            }
            Some((_, false)) => self.adjusted_told = None,
            _ => {}
        }
    }

    /// Pick a new character, colour or face, and tell the room.
    pub fn set_identity(&mut self, identity: Identity) {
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
    pub fn identity_for_author(&self, author: &str) -> Identity {
        if author == self.prefs.user_id {
            return self.my_identity();
        }
        use ld::identity::{Badge, Character, Face};
        let n = author.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(usize::from(b)));
        Identity { character: Character::ALL[n % Character::ALL.len()], badge: Badge::ALL[(n / 20) % Badge::ALL.len()], face: Face::Happy }
    }

    pub fn create_room(&mut self) {
        self.pending_host = None;
        self.pending_opened = None;
        self.net_error = None;
        self.toasts.resolve("net");
        self.creating = true;
        self.net.send(Cmd::Open { invite: None });
        self.link = Link::Connecting;
    }

    /// Keep the code to come back to this room, with everyone who has been in it.
    pub fn remember_room(&mut self) {
        let Link::InRoom { invite } = &self.link else { return };
        let ids: Vec<String> = self.room_people.keys().cloned().collect();
        let Some(code) = net::rejoin_code(invite, &ids) else { return };
        let title = self.movie.as_ref().map(|m| m.title.clone()).or_else(|| self.file.as_ref().map(|f| media::title_from_name(&f.name))).unwrap_or_default();
        let with: Vec<String> = self.room_people.values().cloned().collect();
        let last = settings::LastRoom { code, title, with, at: chrono::Utc::now().timestamp(), host: self.room_host.clone(), opened: self.opened.clone() };
        if self.prefs.last_room.as_ref().is_none_or(|old| (&old.code, &old.title, &old.with, &old.host, &old.opened) != (&last.code, &last.title, &last.with, &last.host, &last.opened)) {
            self.prefs.last_room = Some(last);
            self.save_prefs();
        }
    }

    /// Back to the last room: whoever is already there is found again.
    pub fn rejoin_room(&mut self) {
        if let Some(last) = &self.prefs.last_room {
            self.join_code = last.code.clone();
            let (host, opened) = (last.host.clone(), last.opened.clone());
            self.join_room();
            self.pending_host = host;
            self.pending_opened = opened;
        }
    }

    /// Open a film from the history at a spot, and start a room with it.
    pub fn resume_together(&mut self, path: &str, position: f64) {
        self.open_path(path);
        if self.file.is_some() {
            self.pending_seek = (position > 0.0).then_some(position);
            self.toast("Opening a room at your spot. Send the invite; everyone starts there.".into());
        }
    }

    /// Pin a reaction to this second of the film, for everyone in the room.
    pub fn pin_moment(&mut self, sticker: Sticker) {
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

    pub fn join_room(&mut self) {
        let code = std::mem::take(&mut self.join_code);
        if code.trim().is_empty() {
            return;
        }
        self.net_error = None;
        self.toasts.resolve("net");
        // What was known of another room's host says nothing about this one.
        self.pending_host = None;
        self.pending_opened = None;
        self.net.send(Cmd::Open { invite: Some(code.trim().to_string()) });
        self.link = Link::Connecting;
    }

    pub fn leave_room(&mut self) {
        crate::report::note("leaving the room");
        self.record_history();
        // Where we stopped stays on the film for everyone, until we leave again.
        if let (Some(at), true) = (self.my_position(), self.file.is_some()) {
            if at > 1.0 {
                let place = settings::LastPlace { id: self.me.clone(), who: self.name.clone(), identity: self.my_identity(), at, when: chrono::Utc::now().timestamp() };
                self.keep_last_place(place);
                self.net.send(Cmd::Send(Body::LastPlace { at }));
            }
        }
        self.net.send(Cmd::Leave);
    }

    pub fn copy_invite(&mut self, from: u8) {
        if let Link::InRoom { invite } = &self.link {
            let people = self.members.len().max(1);
            let poster = self.movie.as_ref().and_then(|m| m.poster.clone());
            let link = net::invite_link_with_poster(invite, &self.name, self.film_title().as_deref(), people, poster.as_deref());
            self.ctx.copy_text(link);
            self.copied = Some((Instant::now(), from));
            if from > 2 {
                self.toasts.success("Invite copied. Send it to your friends.");
            }
        }
    }

    /// How far the "copied" slide has gone for this control, while it shows.
    pub fn copied_at(&self, from: u8) -> Option<Instant> {
        self.copied.filter(|(at, which)| *which == from && at.elapsed() < Duration::from_millis(2200)).map(|(at, _)| at)
    }

    pub fn toggle_mute(&self) {
        if let Some(p) = &self.player {
            let _ = p.mpv.set_property("mute", !p.get_bool("mute"));
        }
    }

    pub fn send_message(&mut self) {
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let movie_time = self.my_position().unwrap_or(0.0);
        let (id, at, author) = (rand::random(), chrono::Utc::now().timestamp(), self.prefs.user_id.clone());
        self.send_or_hold(Body::Chat { id, author: author.clone(), text: text.clone(), movie_time, at });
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

    pub fn add_message(&mut self, message: Message) {
        if self.messages.iter().any(|m| m.id == message.id) {
            return;
        }
        // In the order they were written, even when one arrives late (sent while its writer
        // was offline): it slots in before the lines written after it.
        let at = self.messages.iter().rposition(|m| m.at <= message.at).map_or(0, |i| i + 1);
        self.messages.insert(at, message);
        if self.messages.len() > MOST_LINES {
            self.messages.remove(0);
        }
        self.chat_unsaved = true;
        self.save_chat_when_due();
    }

    /// Save the chat with the film now if a line is waiting and the last save was not just
    /// a moment ago. Lines written at a person's speed are each saved at once.
    fn save_chat_when_due(&mut self) {
        if self.chat_unsaved && self.chat_saved_at.is_none_or(|at| at.elapsed() >= SAVE_CHAT_EVERY) {
            self.persist_chat();
        }
    }

    /// Whatever chat is not saved yet is saved now: before the film changes, on leaving, on closing.
    fn save_waiting_chat(&mut self) {
        if self.chat_unsaved {
            self.persist_chat();
        }
    }

    /// The open show's key in the shows store.
    pub fn show_key(&self) -> Option<String> {
        match (&self.episode, &self.show) {
            (_, Some(show)) => Some(shows::key_for(Some(show.id), "")),
            (Some(ep), None) => Some(shows::key_for(None, &ep.show)),
            (None, None) => None,
        }
    }

    /// (season, episode) of what is open: TMDB's numbering once known, else the file name's.
    pub fn episode_numbers(&self) -> Option<(u32, u32)> {
        match (&self.show, &self.episode) {
            (Some(show), _) => Some((show.season, show.episode)),
            (None, Some(ep)) => Some((ep.season_or_one(), ep.episode)),
            (None, None) => None,
        }
    }

    /// "Season 1 · Episode 3 · Name", for an episode.
    pub fn episode_line(&self) -> Option<String> {
        let (season, episode) = self.episode_numbers()?;
        Some(self.show.as_ref().map_or_else(|| format!("Season {season} · Episode {episode}"), tmdb::ShowCard::line))
    }

    pub fn intro(&self) -> Option<shows::Intro> {
        self.shows.shows.get(&self.show_key()?)?.intro
    }

    pub fn save_shows(&self) {
        if let Some(folder) = &self.data_folder {
            self.shows.save(folder);
        }
    }

    pub fn save_intro(&mut self, intro: Option<shows::Intro>) {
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
    pub fn set_show(&mut self, card: tmdb::ShowCard) {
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
    pub fn mark_intro(&mut self) {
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
    pub fn skip_intro(&mut self) {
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
    pub fn next_episode(&mut self) {
        let Some((path, ep)) = self.next_file.clone() else { return };
        if self.in_room() && !self.can_control() {
            self.toast("Only the person steering this room can move to the next episode".into());
            return;
        }
        if let Some(from) = self.next_spot.filter(|_| !self.reduced_motion) {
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
    pub fn follow_to_episode(&mut self, season: u32, episode: u32, who: &str, from: &str) {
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
                if !self.reduced_motion {
                    let centre = self.ctx.screen_rect().center_top() + egui::vec2(0.0, 52.0);
                    self.film_reveal = Some((Instant::now(), self.next_spot.unwrap_or(egui::Rect::from_center_size(centre, egui::vec2(260.0, 48.0)))));
                }
                self.open_path(&path);
                self.toasts.about(identity, format!("{who} started episode {episode}. Press play when everyone is set."));
            }
            None => {
                // Not on this computer: step out to the lobby, where it can be opened (or fetched).
                self.record_history();
                self.set_paused(true);
                self.stage = Stage::Lobby;
                self.ready = false;
                self.send_presence();
                let how = if self.films_open() { "Fetch it here, or open your copy." } else { "Open your own copy to go on together." };
                self.toasts.about(identity, format!("{who} started episode {episode}, which is not on this computer. {how}"));
            }
        }
    }

    pub fn can_control(&self) -> bool {
        !self.in_room() || self.room.controller.as_ref().is_none_or(|c| *c == self.me)
    }

    pub fn save_prefs(&self) {
        if let Some(folder) = &self.data_folder {
            self.prefs.save(folder);
        }
    }

    /// Change a shared room setting here and tell the room.
    pub fn change_room(&mut self, change: impl FnOnce(&mut RoomSettings)) {
        let mut next = self.room.clone();
        change(&mut next);
        let mut next = next.tidy();
        if next == self.room {
            return;
        }
        next.rev = next.next_rev();
        if self.in_room() {
            self.net.send(Cmd::Send(Body::Settings(next.clone())));
        }
        self.adopt_room(next, "You");
        self.prefs.room = self.room.clone();
        self.save_prefs();
    }

    /// Take on new room settings, ours or someone else's, and say what changed.
    pub fn adopt_room(&mut self, next: RoomSettings, who: &str) {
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
    pub fn persist_chat(&mut self) {
        self.chat_unsaved = false;
        self.chat_saved_at = Some(Instant::now());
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
    pub fn load_moments(&mut self) {
        self.moments = match (&self.data_folder, &self.file) {
            (Some(folder), Some(file)) => settings::load_moments(folder, &file.fingerprint),
            _ => Vec::new(),
        };
        self.last_places = match (&self.data_folder, &self.file) {
            (Some(folder), Some(file)) => settings::load_last_places(folder, &file.fingerprint),
            _ => Vec::new(),
        };
    }

    /// Keep someone's last place in this film (ours or a friend's).
    pub fn keep_last_place(&mut self, place: settings::LastPlace) {
        self.keep_last_places(vec![place]);
    }

    /// Several people's last places at once, saved with the film in one go.
    fn keep_last_places(&mut self, places: Vec<settings::LastPlace>) {
        let film = self.file.as_ref().map_or("", |file| file.fingerprint.as_str());
        let folder = self.data_folder.as_deref().filter(|_| self.file.is_some());
        self.last_places = settings::save_last_places(folder, film, &self.last_places, places, chrono::Utc::now().timestamp());
    }

    /// Where the room would continue from: the earliest of everyone's last places, so nobody
    /// misses anything. `None` when nobody left part-way through.
    pub fn continue_point(&self) -> Option<f64> {
        let duration = self.my_duration();
        self.last_places.iter().map(|p| p.at).filter(|at| *at > 10.0 && (duration <= 0.0 || *at < duration * 0.95)).reduce(f64::min)
    }

    /// Start (or continue) the whole room from `position` once everyone is ready.
    pub fn choose_start(&mut self, position: f64) {
        self.start_at = Some(position);
        self.pending_seek = Some(position);
        if self.in_room() {
            self.net.send(Cmd::Send(Body::StartAt { position }));
        }
    }

    /// Chat and reactions go out at once, or wait while we are cut off from the room.
    pub fn send_or_hold(&mut self, body: Body) {
        if self.cut_off.is_some() {
            self.outbox.push(body);
        } else if self.in_room() {
            self.net.send(Cmd::Send(body));
        }
    }

    /// Notice being cut off from everyone (and coming back), and the friends who are.
    pub fn watch_connections(&mut self) {
        if !self.in_room() {
            self.cut_off = None;
            for id in std::mem::take(&mut self.troubled).into_keys() {
                self.toasts.resolve(&format!("trouble-{id}"));
            }
            self.waiting_for.clear();
            return;
        }
        let anyone = !self.members.is_empty();
        let heard = self.members.values().any(Member::fresh);
        // Nobody to hear us: chat and reactions wait, and go out when someone is back. With
        // two or more friends all gone quiet at once, it is most likely our own connection.
        let alone_with_one = self.members.len() == 1;
        match (anyone && !heard, self.cut_off) {
            (true, None) => {
                self.cut_off = Some(Instant::now());
                if !alone_with_one {
                    self.toasts.error("cut-off", "You seem to be offline. Your messages and reactions will be sent when you're back.");
                }
            }
            (false, Some(_)) => {
                self.cut_off = None;
                self.toasts.resolve("cut-off");
                for body in std::mem::take(&mut self.outbox) {
                    self.net.send(Cmd::Send(body));
                }
                self.send_presence();
            }
            _ => {}
        }
        if self.cut_off.is_some() && !alone_with_one {
            return;
        }
        // A friend we stopped hearing from has not left (leaving says goodbye): they have
        // connection trouble. The notice stays until they are back and in step with us.
        let margin = f64::from(self.room.margin);
        let watching = self.stage == Stage::Watching;
        let mut now: Vec<(String, Trouble)> = Vec::new();
        for (id, m) in &self.members {
            let state = if !m.fresh() {
                Trouble::Out
            } else if !self.troubled.contains_key(id) {
                continue;
            } else {
                match self.offset_of(m).filter(|_| watching && m.watching) {
                    Some(d) if d.abs() > margin => Trouble::Behind(d),
                    _ => continue,
                }
            };
            now.push((id.clone(), state));
        }
        for (id, state) in &now {
            let name = self.members[id].name.clone();
            match (self.troubled.get(id), state) {
                (Some(Trouble::Out), Trouble::Out) | (Some(Trouble::Behind(_)), Trouble::Behind(_)) => {}
                (_, Trouble::Out) => {
                    // With just the two of you, it could be either connection.
                    let text = if alone_with_one {
                        format!("Lost touch with {name}. They haven't left. Press to wait for them")
                    } else {
                        format!("{name} has connection trouble. They haven't left. Press to wait for them")
                    };
                    self.toasts.action(format!("trouble-{id}"), text, self.identity_of(id));
                }
                (_, Trouble::Behind(_)) => {
                    // Back, but not with us yet: the usual "fallen behind" notice takes over,
                    // and their face keeps the bad-network sign until they are in step.
                    self.toasts.resolve(&format!("trouble-{id}"));
                    let identity = self.identity_of(id);
                    self.toasts.about(identity, format!("{name} is back"));
                }
            }
            self.troubled.insert(id.clone(), *state);
        }
        let over: Vec<String> = self.troubled.keys().filter(|id| !now.iter().any(|(n, _)| n == *id)).cloned().collect();
        for id in over {
            let was_out = self.troubled.remove(&id).is_some_and(|t| matches!(t, Trouble::Out));
            self.toasts.resolve(&format!("trouble-{id}"));
            if let (Some(m), true) = (self.members.get(&id), was_out) {
                let identity = self.identity_of(&id);
                self.toasts.about(identity, format!("{} is back with you", m.name));
            }
        }
        // Someone pressed Sync (or the notice) to wait: play again once everyone is back.
        if !self.waiting_for.is_empty() && self.waiting_for.iter().all(|id| self.members.get(id).is_none_or(Member::fresh)) {
            let names: Vec<String> = self.waiting_for.iter().filter_map(|id| self.members.get(id)).map(|m| m.name.clone()).collect();
            self.waiting_for.clear();
            if watching {
                self.set_paused(false);
                self.toast(format!("{} is back: playing", names.join(" and ")));
                self.send_presence();
            }
        }
    }

    /// Everyone still fetching this film (you included), each with how much has arrived
    /// (0 to 1), most first: drawn on the timeline in each person's colour.
    pub fn fetch_fills(&self) -> Vec<(Identity, f32)> {
        let mut fills = Vec::new();
        if let Some(f) = self.fetch.as_ref().filter(|f| !f.finished) {
            let (done, total) = f.download.progress();
            fills.push((self.my_identity(), (done as f64 / total.max(1) as f64) as f32));
        }
        let mine = self.file.as_ref().map(|f| f.fingerprint.as_str());
        for (id, m) in &self.members {
            if let Some((file, pct)) = m.file.as_ref().and_then(|f| Some((f, f.fetching?))) {
                if m.fresh() && Some(file.fingerprint.as_str()) == mine.or(Some(file.fingerprint.as_str())) {
                    fills.push((self.identity_of(id), f32::from(pct.min(100)) / 100.0));
                }
            }
        }
        fills.sort_by(|a, b| b.1.total_cmp(&a.1));
        fills
    }

    /// The player takes on this person's colour (`None`: yours), gliding from the old one.
    pub fn wear_colour_of(&mut self, who: Option<Identity>) {
        let from = self.accent();
        self.accent_by = who;
        self.accent_since = Instant::now();
        self.accent_from = from;
    }

    /// The player's colour right now: the play button, the seek bar, the volume.
    pub fn accent(&self) -> Color32 {
        let to = self.accent_by.map_or_else(|| self.my_identity().badge, |i| i.badge).color();
        let t = if self.reduced_motion { 1.0 } else { (self.accent_since.elapsed().as_secs_f32() / 0.45).min(1.0) };
        if self.accent_from == Color32::TRANSPARENT || t >= 1.0 {
            return to;
        }
        let t = 1.0 - (1.0 - t).powi(3);
        self.accent_from.lerp_to_gamma(to, t)
    }

    /// Everyone watching right now, whoever last did something first. Coming in counts too.
    pub fn watching_lately(&self) -> Vec<String> {
        let mut all: Vec<(&String, Instant)> = self.members.iter().filter(|(_, m)| m.fresh() && m.watching).map(|(id, m)| (id, self.last_act.get(id).copied().map_or(m.joined, |at| at.max(m.joined)))).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        all.into_iter().map(|(id, _)| id.clone()).collect()
    }

    /// Is the player's colour still gliding (keep drawing)?
    pub fn accent_moving(&self) -> bool {
        !self.reduced_motion && self.accent_since.elapsed().as_secs_f32() < 0.45
    }

    /// Pause here until the friends with connection trouble are back.
    pub fn wait_for_troubled(&mut self, who: &str) -> bool {
        let out: Vec<String> = self.troubled.iter().filter(|(_, t)| matches!(t, Trouble::Out)).map(|(id, _)| id.clone()).collect();
        if out.is_empty() || self.stage != Stage::Watching {
            return false;
        }
        let names: Vec<String> = out.iter().filter_map(|id| self.members.get(id)).map(|m| m.name.clone()).collect();
        self.set_paused(true);
        self.hold_until = None;
        self.waiting_for = out;
        self.toast(format!("{who} pressed Sync: waiting for {}", names.join(" and ")));
        self.send_presence();
        true
    }

    pub fn load_saved_chat(&mut self) {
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
    pub fn offset_of(&self, m: &Member) -> Option<f64> {
        Self::offset_from(m, self.my_position()?)
    }

    /// The same, when our own place is already known.
    pub fn offset_from(m: &Member, mine: f64) -> Option<f64> {
        Some(m.position_now()? - mine)
    }

    /// The widest gap between any two people in the movie, and who is last.
    pub fn spread(&self) -> Option<(f64, String)> {
        Self::spread_of(&self.positions())
    }

    /// The same, for positions already gathered.
    pub fn spread_of(all: &[(String, f64, bool)]) -> Option<(f64, String)> {
        let lo = all.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let hi = all.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        (all.len() > 1).then(|| (hi.1 - lo.1, lo.0.clone()))
    }

    /// Someone paused while the others play, or the other way round.
    pub fn odd_one_out(&self) -> Option<(String, bool)> {
        Self::odd_one_of(&self.positions())
    }

    fn odd_one_of(all: &[(String, f64, bool)]) -> Option<(String, bool)> {
        let (paused, playing) = (all.iter().filter(|m| m.2).count(), all.iter().filter(|m| !m.2).count());
        if paused > 0 && playing > 0 { all.iter().find(|m| m.2 == (paused <= playing)).map(|m| (m.0.clone(), m.2)) } else { None }
    }

    /// A drift the room should fix stays on screen until Sync fixes it.
    pub fn watch_drift(&mut self) {
        let mut problem = None;
        if self.in_room() && self.stage == Stage::Watching && self.hold_until.is_none() {
            let all = self.positions();
            if let Some((name, paused)) = Self::odd_one_of(&all) {
                let (is, state) = (if name == "You" { "are" } else { "is" }, if paused { "paused" } else { "playing" });
                problem = Some(format!("{name} {is} {state} while the others aren't. Press Sync to line up."));
            } else if let Some((gap, behind)) = Self::spread_of(&all).filter(|(gap, _)| *gap > f64::from(self.room.margin)) {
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

    /// True when the film (not the home screen or the lobby) fills the window.
    pub fn player_showing(&self) -> bool {
        // Lamma is for watching together: the film is only ever on screen inside a room.
        self.in_room() && self.stage != Stage::Lobby
    }
}

/// The same film by its title and, where both are known, its year.
fn same_title(a: &str, a_year: &str, b: &str, b_year: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    (a_year.is_empty() || b_year.is_empty() || a_year == b_year) && norm(a) == norm(b)
}

/// Whether a film we have watched is still here to open: all of it, so not while it is being
/// fetched again under the same name. On a phone a film is an address ("content://…") that
/// Android lends out, not a path that can be looked for on disk.
fn at_hand(path: &str) -> bool {
    let file = std::path::Path::new(path);
    path.starts_with("content://") || file.exists() && !fetch::marker_path(file).exists()
}

pub fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The time on this computer's clock, in its own time zone.
pub fn wall_clock() -> String {
    chrono::Local::now().format("%-I:%M %p").to_string()
}

/// A date on this computer's calendar, e.g. "14 Dec 2026".
pub fn stamp(unix_seconds: i64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds, 0).map(|t| t.with_timezone(&chrono::Local).format("%-d %b, %-I:%M %p").to_string()).unwrap_or_default()
}

/// Search for each guess at a title in turn, keeping every different result, best first.
fn search_guesses(key: &str, guesses: &[String]) -> Result<Vec<tmdb::Found>, String> {
    let mut all: Vec<tmdb::Found> = Vec::new();
    let mut last_error = None;
    for guess in guesses.iter().take(4) {
        match tmdb::search_any(key, guess) {
            Ok(found) => {
                for f in found {
                    if !all.iter().any(|a| a.id == f.id && a.series == f.series) {
                        all.push(f);
                    }
                }
            }
            Err(error) => last_error = Some(error),
        }
        if all.len() >= 6 {
            break;
        }
    }
    match (all.is_empty(), last_error) {
        (true, Some(error)) => Err(error),
        _ => Ok(all.into_iter().take(8).collect()),
    }
}
