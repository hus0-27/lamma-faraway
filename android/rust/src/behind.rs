//! The room while Lamma isn't on the screen: the film goes on as sound, the room stays open,
//! and a notification says what plays and has its buttons. Android keeps us running for as long
//! as that notification is up (`RoomService.java`), and calls `unseen` a few times a second in
//! place of the frames that aren't drawn.

use crate::app::{App, Ask};
use crate::home::names;
use crate::room::Phone;
use egui::Context;
use lamma_core::session::{Act, Link, Stage};
use std::path::PathBuf;
use std::time::Instant;

/// A button on the notification, the lock screen or a pair of headphones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Play,
    Pause,
    Back,
    Ahead,
    Sync,
    To(f64),
}

impl Press {
    /// As `RoomService` numbers them.
    pub fn from_number(what: i32, seconds: f64) -> Option<Self> {
        Some(match what {
            1 => Press::Play,
            2 => Press::Pause,
            3 => Press::Back,
            4 => Press::Ahead,
            5 => Press::Sync,
            6 => Press::To(seconds),
            _ => return None,
        })
    }
}

/// What reaches us whether or not the app is on the screen.
#[derive(Default)]
pub struct Outside {
    pub presses: Vec<Press>,
    /// A phone call, or another app's sound, has the speaker now (or gave it back).
    pub quiet: Option<bool>,
    /// Lamma was swiped away from the recent apps.
    pub swiped: bool,
    /// How much room there is, and what kind of connection, when it was asked for.
    pub phone: Option<Phone>,
    /// Buttons on the notification of an evening's film.
    pub evening: Vec<i32>,
}

/// What the notification shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub title: String,
    pub with: String,
    pub poster: Option<PathBuf>,
    /// The film is on, so it has buttons; otherwise the room waits in the lobby.
    pub on: bool,
    pub playing: bool,
    /// Seconds into the film, and how long it is.
    pub at: f64,
    pub long: f64,
}

#[derive(Default)]
pub struct Behind {
    told: Option<(Card, Instant)>,
    /// The picture's track, put away while nobody sees it.
    picture: Option<String>,
    /// What Android was last told about staying reachable.
    reach: bool,
}

/// Android counts the seconds itself, so it only hears about real changes: anything but the
/// position, or a position that isn't where its own counting has got to.
fn news(told: &(Card, Instant), now: &Card) -> bool {
    let (card, since) = told;
    let expected = card.at + if card.playing { since.elapsed().as_secs_f64() } else { 0.0 };
    (expected - now.at).abs() > 1.5 || Card { at: now.at, ..card.clone() } != *now
}

impl App {
    fn card(&self) -> Card {
        let s = &self.session;
        let title = self.film_title().unwrap_or_else(|| "Lamma".into());
        let title = s.episode_numbers().map_or(title.clone(), |(_, e)| format!("{title} · E{e}"));
        let friends: Vec<String> = s.members.values().map(|m| m.name.clone()).collect();
        let on = s.stage == Stage::Watching;
        let with = if friends.is_empty() { "Just you".to_string() } else { format!("With {}", names(&friends)) };
        Card {
            title,
            with: if on { with } else { format!("In the lobby · {with}") },
            poster: s.movie.as_ref().and_then(|m| m.poster.as_ref()).map(|p| lamma_core::history::poster_file(&self.folder, p)).filter(|p| p.exists()),
            on,
            playing: on && s.player.as_ref().is_some_and(|p| !p.get_bool("pause")),
            at: if on { s.my_position().unwrap_or(0.0) } else { 0.0 },
            long: s.my_duration(),
        }
    }

    /// Keep the notification saying what is true; it goes when the room does.
    pub fn tell_android(&mut self) {
        // In a room we are reachable anyway.
        let reach = matches!(self.session.link, Link::Solo) && self.session.prefs.show_online && !self.session.friends.list.is_empty();
        if reach != self.behind.reach {
            self.behind.reach = reach;
            self.asks.push(Ask::Reach(reach));
        }
        self.tell_android_tonight();
        if !self.session.in_room() {
            if self.behind.told.take().is_some() {
                self.asks.push(Ask::RoomOver);
            }
            return;
        }
        let card = self.card();
        if self.behind.told.as_ref().is_none_or(|told| news(told, &card)) {
            self.behind.told = Some((card.clone(), Instant::now()));
            self.asks.push(Ask::Room(card));
        }
    }

    pub fn from_outside(&mut self, outside: Outside) {
        if let (Some(quiet), Some(player)) = (outside.quiet, &self.session.player) {
            // Only here: pausing would stop the film for everyone.
            let _ = player.mpv.set_property("volume", if quiet { 0.0 } else { 100.0 });
        }
        let watching = self.session.in_room() && self.session.stage == Stage::Watching;
        for press in outside.presses.into_iter().filter(|_| watching) {
            let paused = self.session.player.as_ref().is_none_or(|p| p.get_bool("pause"));
            let at = self.session.my_position().unwrap_or(0.0);
            match press {
                Press::Play if !paused => {}
                Press::Pause if paused => {}
                Press::Play | Press::Pause => self.session.act(Act::TogglePause),
                Press::Back => self.session.act(Act::Seek(at - 10.0)),
                Press::Ahead => self.session.act(Act::Seek(at + 10.0)),
                Press::Sync => self.session.act(Act::SyncNow),
                Press::To(to) => self.session.act(Act::Seek(to)),
            }
        }
        self.phone = outside.phone.or(self.phone);
        for what in outside.evening {
            self.noticed(what);
        }
        if outside.swiped && self.session.in_room() {
            self.session.leave_room();
        }
    }

    /// Lamma left the screen: the film goes on without its picture, which nobody sees and the
    /// battery would pay for. A film without sound keeps it, or it would have nothing to play.
    pub fn leave_screen(&mut self) {
        let Some(player) = &self.session.player else { return };
        let on = |track: &str| player.get_string(track).filter(|t| t != "no" && t != "auto");
        if let (Some(picture), Some(_), None) = (on("vid"), on("aid"), &self.behind.picture) {
            self.behind.picture = Some(picture);
            let _ = player.mpv.set_property("vid", "no");
        }
    }

    /// And back: the picture returns with the first frame.
    pub fn on_screen(&mut self) {
        if let (Some(picture), Some(player)) = (self.behind.picture.take(), &self.session.player) {
            let _ = player.mpv.set_property("vid", picture.as_str());
            self.draw_paused();
        }
    }

    /// A paused film brings no next frame, so its picture would stay black: go to where it already
    /// is. Only here, the room hears nothing of it.
    pub fn draw_paused(&self) {
        let Some(player) = &self.session.player else { return };
        if player.get_bool("pause") {
            let _ = player.mpv.command("seek", &["0", "relative+exact"]);
        }
    }

    /// A film plays or is on its way: the phone must not fall asleep over it.
    pub fn busy(&self) -> bool {
        let s = &self.session;
        let playing = s.in_room() && s.stage == Stage::Watching && s.player.as_ref().is_some_and(|p| !p.get_bool("pause"));
        playing || s.fetch.as_ref().is_some_and(|f| !f.finished) || s.film_moves()
    }

    /// What a frame does besides drawing, while there is nothing to draw on.
    pub fn unseen(&mut self, ctx: &Context, outside: Outside) {
        // Nobody is reading: what is written now is new when they come back.
        self.session.chat_open = false;
        self.before_ringing();
        self.look_at_phone();
        self.session.tick(ctx);
        self.from_outside(outside);
        self.ring();
        self.evening_unseen();
        self.tell_android();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn android_hears_only_what_it_cannot_work_out() {
        let card = Card { title: "Harbour Lights · E5".into(), with: "With Yacine".into(), poster: None, on: true, playing: true, at: 100.0, long: 2650.0 };
        let told = (card.clone(), Instant::now() - Duration::from_secs(4));
        assert!(!news(&told, &Card { at: 104.0, ..card.clone() }), "playing on is no news");
        assert!(news(&told, &Card { at: 114.0, ..card.clone() }), "a jump is");
        assert!(news(&told, &Card { at: 104.0, playing: false, ..card.clone() }), "so is a pause");
        assert!(news(&told, &Card { at: 104.0, with: "With Yacine and Rania".into(), ..card.clone() }));
        let paused = (Card { playing: false, ..card.clone() }, Instant::now() - Duration::from_secs(60));
        assert!(!news(&paused, &paused.0), "standing still is no news either");
    }
}
