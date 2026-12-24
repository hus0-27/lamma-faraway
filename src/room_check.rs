//! The room check: `lamma --check-rooms 5 FILM` opens the real window, enters a room, watches
//! the film with a stand-in friend, leaves, and does it again, the way a person would. At the
//! end it must still be in the library. It says how smoothly the film ran each time.
//!
//! For tests only. Nothing leaves this computer, and it keeps its own empty profile.

use crate::App;
use eframe::egui;
use lamma_core::diag;
use lamma_core::session::{Act, Link, Page, Session, Stage};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Longer than this on one step means it is stuck.
const PATIENCE: Duration = Duration::from_secs(90);

/// The words on the command line: how many rooms.
pub fn asked() -> Option<u32> {
    let mut args = std::env::args().skip_while(|a| a != "--check-rooms");
    args.next()?;
    Some(args.next().and_then(|n| n.parse().ok()).unwrap_or(5))
}

/// Before anything else starts: keep the check to this computer and away from the real profile.
pub fn prepare() -> Option<std::path::PathBuf> {
    asked()?;
    // SAFETY: called first thing in main, while there is only one thread.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    let folder = std::env::temp_dir().join(format!("lamma-room-check-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    Some(folder)
}

enum Step {
    Entering,
    Waiting,
    Watching,
    Leaving,
    Library,
}

/// Someone to watch with: a whole Lamma without a window, on a thread of its own.
struct Friend {
    stop: Arc<AtomicBool>,
}

impl Friend {
    fn join(invite: String, film: String) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let told = stop.clone();
        std::thread::spawn(move || {
            let ctx = egui::Context::default();
            let mut friend = Session::new(ctx.clone(), None, None);
            friend.name = "Friend".into();
            friend.join_code = invite;
            friend.join_room();
            while !told.load(Ordering::Relaxed) {
                friend.tick(&ctx);
                if friend.in_room() && friend.file.is_none() {
                    friend.open_path(&film);
                }
                if friend.stage == Stage::Lobby && !friend.ready && friend.file.is_some() {
                    friend.act(Act::ToggleReady);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            friend.leave_room();
            std::thread::sleep(Duration::from_millis(600));
        });
        Self { stop }
    }
}

impl Drop for Friend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct RoomCheck {
    rooms: u32,
    done: u32,
    step: Step,
    since: Instant,
    film: Option<String>,
    watch: Duration,
    friend: Option<Friend>,
    /// Frames drawn since this step began.
    frames: u32,
}

impl RoomCheck {
    pub fn new(rooms: u32) -> Self {
        let watch = std::env::var("LAMMA_CHECK_WATCH").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
        Self { rooms, done: 0, step: Step::Entering, since: Instant::now(), film: None, watch: Duration::from_secs_f32(watch), friend: None, frames: 0 }
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.since = Instant::now();
        self.frames = 0;
    }
}

fn say(words: &str) {
    println!("room check: {words}");
    // A Windows app has no console to print to: LAMMA_CHECK_LOG=<file> keeps the words.
    if let Some(path) = std::env::var_os("LAMMA_CHECK_LOG") {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "room check: {words}");
        }
    }
}

impl App {
    /// Once per frame: take the next step of the check, if one is running.
    pub(crate) fn mind_room_check(&mut self, ctx: &egui::Context) {
        let Some(mut check) = self.room_check.take() else { return };
        check.frames += 1;
        // Looks in on the app now and then without making it draw more than it would by itself.
        ctx.request_repaint_after(Duration::from_millis(200));
        if check.since.elapsed() > PATIENCE + check.watch {
            let at = match check.step {
                Step::Entering => "entering the room",
                Step::Waiting => "waiting in the lobby",
                Step::Watching => "watching",
                Step::Leaving => "leaving the room",
                Step::Library => "in the library",
            };
            say(&format!("STUCK {at}, after {} rooms", check.done));
            std::process::exit(2);
        }
        match check.step {
            Step::Entering => {
                if let Link::InRoom { invite } = &self.link {
                    let film = check.film.clone().or_else(|| self.file.as_ref().map(|f| f.path.clone()));
                    let Some(film) = film else {
                        say("give it a film to open");
                        std::process::exit(2);
                    };
                    check.film = Some(film.clone());
                    check.friend = Some(Friend::join(invite.clone(), film));
                    check.go(Step::Waiting);
                }
            }
            Step::Waiting => {
                if self.stage == Stage::Lobby && !self.ready && !self.members.is_empty() && self.my_duration() > 0.0 {
                    self.act(Act::ToggleReady);
                }
                if self.stage == Stage::Watching {
                    // Every other time in full screen, as people do.
                    if check.done % 2 == 1 {
                        self.toggle_fullscreen();
                    }
                    check.go(Step::Watching);
                }
            }
            Step::Watching => {
                if check.since.elapsed() >= check.watch {
                    let (all, own) = diag::memory().unwrap_or_default();
                    say(&format!("room {}: {} · memory {all} MB ({own} MB its own)", check.done + 1, self.diag.line()));
                    // The same thing the room menu's "Leave room" does.
                    self.leave_room();
                    check.go(Step::Leaving);
                }
            }
            Step::Leaving => {
                if matches!(self.link, Link::Solo) && self.home && self.page == Page::Main && !self.player_showing() {
                    if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
                        self.toggle_fullscreen();
                    }
                    check.friend = None;
                    check.go(Step::Library);
                }
            }
            Step::Library => {
                // Some time in the library, drawn more than once: a crash on the way there counts.
                if check.since.elapsed() > Duration::from_millis(1500) && check.frames > 3 {
                    check.done += 1;
                    if check.done >= check.rooms {
                        say(&format!("OK: left {} rooms and still in the library", check.done));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    // "Start a room with" the film that is open.
                    self.create_room();
                    check.go(Step::Entering);
                }
            }
        }
        self.room_check = Some(check);
    }
}
