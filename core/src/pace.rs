//! How much one person in a room may say.
//!
//! Everything a friend's app sends costs every other app a little: a line of chat is kept
//! and saved, a film card fetches a poster, a shared file is put together. Each person may
//! say so much of each kind at once, and a little more every second: far more than anyone
//! does by hand or than a Lamma ever sends, and far less than a program needs to keep
//! every app in the room busy. What goes over is not heard.
//!
//! Play, pause, seek and Sync are never held back (they act for the whole room, and a key
//! held down sends many), and neither is a goodbye.

use crate::net::Body;
use std::collections::HashMap;
use std::time::Instant;

/// The kinds that are counted, each with its own allowance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// "Here I am", about once a second.
    Seat,
    Chat,
    Moment,
    /// A film's or an episode's details.
    Card,
    /// A piece of a shared subtitle or skip file.
    Piece,
    /// A shared subtitle or skip file as a whole, counted when its first piece arrives.
    File,
    /// Everything else the room is told: settings, the host, addresses, last places.
    Word,
}

impl Kind {
    /// The kind a message is counted as; `None` is never held back.
    pub fn of(body: &Body) -> Option<Kind> {
        match body {
            Body::Presence { .. } => Some(Kind::Seat),
            Body::Chat { .. } => Some(Kind::Chat),
            Body::Moment { .. } => Some(Kind::Moment),
            Body::Movie(_) | Body::Show(_) => Some(Kind::Card),
            Body::Subtitle { .. } | Body::Skips { .. } => Some(Kind::Piece),
            Body::Settings(_) | Body::Intro { .. } | Body::NextEpisode { .. } | Body::Host { .. } | Body::OpenedBy { .. } => Some(Kind::Word),
            Body::LastPlace { .. } | Body::LastPlaces { .. } | Body::StartAt { .. } | Body::Start { .. } | Body::Address { .. } | Body::Cover { .. } | Body::SkipFilter { .. } => Some(Kind::Word),
            Body::Play | Body::Pause | Body::Seek { .. } | Body::SyncNow | Body::SkipIntro { .. } | Body::Reaction { .. } => None,
            Body::Ping | Body::Pong { .. } | Body::Bye => None,
        }
    }

    /// (how many at once, how many more each second).
    ///
    /// A Lamma tells each newcomer about the room: up to nine words, a card, and the shared
    /// files in pieces (at most 667 and 285 of them), no more often than every three
    /// seconds. Every allowance leaves room for that going on for as long as people arrive.
    fn allowance(self) -> (f32, f32) {
        match self {
            Kind::Seat => (30.0, 5.0),
            Kind::Chat => (60.0, 0.5),
            Kind::Moment => (20.0, 0.5),
            Kind::Card => (6.0, 0.5),
            Kind::Piece => (2000.0, 400.0),
            Kind::File => (3.0, 0.1),
            Kind::Word => (60.0, 6.0),
        }
    }
}

/// What each person in the room has said lately.
#[derive(Default)]
pub struct Pace {
    /// (how many more they may say right now, as of when)
    left: HashMap<(String, Kind), (f32, Instant)>,
}

impl Pace {
    /// `who` said something of this kind: is it heard?
    pub fn hears(&mut self, who: &str, kind: Kind, now: Instant) -> bool {
        let (at_once, each_second) = kind.allowance();
        let (left, as_of) = self.left.entry((who.to_string(), kind)).or_insert((at_once, now));
        *left = (*left + now.saturating_duration_since(*as_of).as_secs_f32() * each_second).min(at_once);
        *as_of = now;
        if *left < 1.0 {
            return false;
        }
        *left -= 1.0;
        true
    }

    /// Keep only what is known about these people.
    pub fn keep(&mut self, here: impl Fn(&str) -> bool) {
        self.left.retain(|(who, _), _| here(who));
    }

    pub fn len(&self) -> usize {
        self.left.len()
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    pub fn clear(&mut self) {
        self.left.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn chat() -> Body {
        Body::Chat { id: 1, author: String::new(), text: String::new(), movie_time: 0.0, at: 0 }
    }

    /// A program that writes ten thousand lines in a second is heard for sixty of them,
    /// and then for one line every two seconds. Someone else is heard as before.
    #[test]
    fn a_flood_of_lines_is_heard_only_so_far() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let kind = Kind::of(&chat()).unwrap();
        let heard = (0..10_000u32).filter(|n| pace.hears("carl", kind, start + Duration::from_micros(u64::from(*n) * 100))).count();
        assert_eq!(heard, 60);
        assert!(pace.hears("ben", kind, start + Duration::from_secs(1)));
        let later = (0..600u32).filter(|n| pace.hears("carl", kind, start + Duration::from_secs(1) + Duration::from_millis(u64::from(*n) * 100))).count();
        assert_eq!(later, 30, "a minute gives thirty more lines");
    }

    /// What a Lamma itself sends is never held back: a shared subtitle file and a skip file
    /// of the largest size, told again to a newcomer every three seconds for ten minutes,
    /// with the room's words and the film's card each time.
    #[test]
    fn what_a_lamma_sends_is_always_heard() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let piece = Kind::of(&Body::Skips { id: 1, name: String::new(), index: 0, total: 1, data: Vec::new() }).unwrap();
        let word = Kind::of(&Body::Cover { on: true }).unwrap();
        let card = Kind::Card;
        for greeting in 0..200u64 {
            let now = start + Duration::from_secs(greeting * 3);
            assert!((0..667 + 285).all(|_| pace.hears("ana", piece, now)), "a piece of a shared file was not heard (greeting {greeting})");
            assert!((0..9).all(|_| pace.hears("ana", word, now)), "a word about the room was not heard (greeting {greeting})");
            assert!(pace.hears("ana", card, now));
            // And once a second, where they are.
            assert!((0..3).all(|second| pace.hears("ana", Kind::Seat, now + Duration::from_secs(second))));
        }
    }

    /// Steering the film and saying goodbye are never counted.
    #[test]
    fn steering_is_never_held_back() {
        for body in [Body::Play, Body::Pause, Body::Seek { position: 1.0 }, Body::SyncNow, Body::SkipIntro { position: 1.0 }, Body::Bye] {
            assert_eq!(Kind::of(&body), None, "{body:?}");
        }
    }
}
