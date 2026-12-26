//! The room check: `lamma --check-rooms 5 [FILM]` opens the real window, enters a room, watches
//! the film (or a small one of its own) with a stand-in friend, leaves, and does it again, the way a person would. At the
//! end it must still be in the library. It says how smoothly the film ran each time.
//! LAMMA_CHECK_WATCH and LAMMA_CHECK_REST are the seconds in the film and in the library.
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

/// A minute of a bar crossing a grey picture, for when no film is given.
pub fn own_film(folder: &std::path::Path) -> Option<String> {
    use std::io::Write;
    const W: usize = 160;
    const H: usize = 90;
    let path = folder.join("Check Film 2020.y4m");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).ok()?);
    file.write_all(b"YUV4MPEG2 W160 H90 F24:1 Ip A1:1 C420jpeg\n").ok()?;
    for frame in 0..24 * 60 {
        let mut picture = vec![90u8; W * H];
        for row in picture.chunks_mut(W) {
            let at = frame * 2 % (W - 8);
            row[at..at + 8].fill(230);
        }
        picture.resize(W * H + 2 * (W / 2) * (H / 2), 128);
        file.write_all(b"FRAME\n").ok()?;
        file.write_all(&picture).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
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
    /// Frames drawn since this step began, and the processor time used up to then.
    frames: u32,
    processor: Duration,
    /// How long to stay in the library between rooms.
    rest: Duration,
    /// Characters' sheets unpacked before this step.
    unpacked: u32,
}

impl RoomCheck {
    pub fn new(rooms: u32) -> Self {
        let watch = std::env::var("LAMMA_CHECK_WATCH").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
        let rest = std::env::var("LAMMA_CHECK_REST").ok().and_then(|v| v.parse().ok()).unwrap_or(1.5);
        Self { rooms, done: 0, step: Step::Entering, since: Instant::now(), film: None, watch: Duration::from_secs_f32(watch), friend: None, frames: 0, processor: diag::processor_time(), rest: Duration::from_secs_f32(rest), unpacked: 0 }
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.since = Instant::now();
        self.frames = 0;
        self.processor = diag::processor_time();
        self.unpacked = crate::ld::avatar::sheets_unpacked();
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
                    // From the beginning each time (the film may be shorter than all the rooms
                    // together), and ready only once it is really there.
                    if self.my_position().is_some_and(|at| at < 1.0) {
                        self.act(Act::ToggleReady);
                    } else if let Some(p) = &self.player {
                        p.seek_to(0.0);
                    }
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
                    say(&format!("room {}: {:.0}% of one processor · at {:.0} of {:.0} s · {} · memory {all} MB ({own} MB its own)", check.done + 1, (diag::processor_time() - check.processor).as_secs_f32() / check.since.elapsed().as_secs_f32() * 100.0, self.my_position().unwrap_or(-1.0), self.my_duration(), self.diag.line()));
                    if self.diag.film_frames < 5 {
                        say("NO FILM: the room was open, but the film did not run");
                        std::process::exit(4);
                    }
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
                if check.since.elapsed() > check.rest && check.frames > 3 {
                    say(&format!("library {}: window {:.0}/s, {:.0}% of one processor", check.done + 1, check.frames as f32 / check.since.elapsed().as_secs_f32(), (diag::processor_time() - check.processor).as_secs_f32() / check.since.elapsed().as_secs_f32() * 100.0));
                    let again = crate::ld::avatar::sheets_unpacked() - check.unpacked;
                    if again > 20 {
                        say(&format!("TOO BUSY: the library unpacked {again} characters' sheets; it should need each only once"));
                        std::process::exit(3);
                    }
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
