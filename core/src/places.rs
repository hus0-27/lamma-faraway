//! How many people one room holds.
//!
//! A room is a link, and whoever holds the link can come in. So that one program cannot
//! come in as thousands of people, a room holds `MOST` others at once, and after the first
//! `MOST` new people are let in one at a time. Friends always find a place: a friend who
//! arrives at a full room takes the place of the stranger who came last.
//!
//! This is asked for every message, before anything else is done with it: whoever has no
//! place is not heard, not answered and not handed the film.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// The others one room holds at once (you are not counted).
pub const MOST: usize = 32;
/// After the first `MOST`, one more new person is let in every this long.
const ONE_MORE_EVERY: Duration = Duration::from_secs(2);
/// Someone who spoke but never said who they are keeps their place this long.
const UNSEEN_FOR: Duration = Duration::from_secs(30);
/// Someone silent this long is taken to have gone (the room's own rule, see `session`).
const SILENT_FOR: Duration = Duration::from_secs(20 * 60);
/// A ping is answered at most this often for each person: everyone hears every answer.
const ANSWER_EVERY: Duration = Duration::from_millis(250);

struct Place {
    came: Instant,
    heard: Instant,
    /// They said who they are, so everyone sees them.
    seen: bool,
    friend: bool,
    answered: Option<Instant>,
}

/// Who has a place in the room this app is in.
pub struct Places<Id> {
    here: HashMap<Id, Place>,
    /// How many new people may come in right now.
    spare: f32,
    topped_up: Instant,
}

/// What asking for a place came to.
#[derive(Debug, PartialEq)]
pub struct Asked<Id> {
    /// Whether they have a place: if not, what they said is not heard.
    pub has_place: bool,
    /// A stranger who made room for a friend: they are out, as if they had left.
    pub made_room: Option<Id>,
    /// People whose place ran out, because they were silent for too long.
    pub gone: Vec<Id>,
}

impl<Id: Clone + Eq + Hash> Places<Id> {
    pub fn new(now: Instant) -> Self {
        Self { here: HashMap::new(), spare: MOST as f32, topped_up: now }
    }

    /// Something that `who` said has arrived: do they have a place, or get one?
    pub fn asks(&mut self, who: &Id, friend: bool, now: Instant) -> Asked<Id> {
        if let Some(place) = self.here.get_mut(who) {
            place.heard = now;
            place.friend |= friend;
            return Asked { has_place: true, made_room: None, gone: Vec::new() };
        }
        let gone: Vec<Id> = self.here.iter().filter(|(_, p)| now.saturating_duration_since(p.heard) >= if p.seen { SILENT_FOR } else { UNSEEN_FOR }).map(|(id, _)| id.clone()).collect();
        for id in &gone {
            self.here.remove(id);
        }
        self.spare = (self.spare + now.saturating_duration_since(self.topped_up).as_secs_f32() / ONE_MORE_EVERY.as_secs_f32()).min(MOST as f32);
        self.topped_up = now;
        let mut made_room = None;
        if friend {
            if self.here.len() >= MOST {
                let Some(last) = self.here.iter().filter(|(_, p)| !p.friend).max_by_key(|(_, p)| p.came).map(|(id, _)| id.clone()) else {
                    return Asked { has_place: false, made_room: None, gone };
                };
                // Only someone everyone saw is told to have left.
                made_room = self.here.remove(&last).filter(|place| place.seen).map(|_| last);
            }
        } else if self.here.len() >= MOST || self.spare < 1.0 {
            return Asked { has_place: false, made_room: None, gone };
        } else {
            self.spare -= 1.0;
        }
        self.here.insert(who.clone(), Place { came: now, heard: now, seen: false, friend, answered: None });
        Asked { has_place: true, made_room, gone }
    }

    /// They said who they are.
    pub fn seen(&mut self, who: &Id) {
        if let Some(place) = self.here.get_mut(who) {
            place.seen = true;
        }
    }

    /// They said goodbye: their place is free.
    pub fn left(&mut self, who: &Id) {
        self.here.remove(who);
    }

    /// Whether a ping of theirs is answered now, or one of theirs was answered a moment ago.
    pub fn answers(&mut self, who: &Id, now: Instant) -> bool {
        let Some(place) = self.here.get_mut(who) else { return false };
        if place.answered.is_some_and(|at| now.saturating_duration_since(at) < ANSWER_EVERY) {
            return false;
        }
        place.answered = Some(now);
        true
    }

    pub fn len(&self) -> usize {
        self.here.len()
    }

    pub fn is_empty(&self) -> bool {
        self.here.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One program that comes as a thousand people gets `MOST` places and no more.
    #[test]
    fn a_room_holds_so_many_people_and_no_more() {
        let start = Instant::now();
        let mut places: Places<u32> = Places::new(start);
        let let_in = (0..1000).filter(|who| places.asks(who, false, start).has_place).count();
        assert_eq!((let_in, places.len()), (MOST, MOST));
        for who in 0..MOST as u32 {
            places.seen(&who);
        }
        // Whoever has a place keeps being heard; the others are not, however long they ask.
        assert!(places.asks(&0, false, start).has_place);
        assert!(!places.asks(&999, false, start + Duration::from_secs(600)).has_place);
        // A place comes free when someone leaves.
        places.left(&7);
        assert!(places.asks(&999, false, start + Duration::from_secs(601)).has_place);
        assert_eq!(places.len(), MOST);
    }

    /// A crowd where each one leaves at once and comes back as someone else is let in one
    /// at a time, so it cannot keep every app in the room busy greeting newcomers.
    #[test]
    fn after_the_first_new_people_come_in_one_at_a_time() {
        let start = Instant::now();
        let mut places: Places<u32> = Places::new(start);
        let mut crowd = |from: u32, now: Instant| {
            (from..from + 1000)
                .filter(|who| {
                    let has_place = places.asks(who, false, now).has_place;
                    places.left(who);
                    has_place
                })
                .count()
        };
        assert_eq!(crowd(0, start), MOST);
        assert_eq!(crowd(1000, start + Duration::from_secs(10)), 5, "ten seconds let five more in");
        assert_eq!(crowd(2000, start + Duration::from_secs(11)), 0);
        assert_eq!(crowd(3000, start + Duration::from_secs(12)), 1);
    }

    /// A friend is never kept out by strangers: the stranger who came last makes room.
    #[test]
    fn a_friend_always_finds_a_place() {
        let start = Instant::now();
        let mut places: Places<u32> = Places::new(start);
        for who in 0..MOST as u32 {
            assert!(places.asks(&who, false, start + Duration::from_millis(u64::from(who))).has_place);
            places.seen(&who);
        }
        let asked = places.asks(&100, true, start + Duration::from_secs(1));
        assert_eq!(asked, Asked { has_place: true, made_room: Some(MOST as u32 - 1), gone: Vec::new() });
        assert_eq!(places.len(), MOST);
        places.seen(&100);
        assert!(!places.asks(&(MOST as u32 - 1), false, start + Duration::from_secs(60)).has_place, "whoever made room is out");
        // Friends do not make room for each other: a room of friends is simply full.
        let mut friends: Places<u32> = Places::new(start);
        let let_in = (0..40).filter(|who| friends.asks(who, true, start).has_place).count();
        assert_eq!(let_in, MOST);
    }

    /// Places are not held for ever by people who have gone without a word.
    #[test]
    fn a_place_runs_out_when_its_holder_is_silent() {
        let start = Instant::now();
        let mut places: Places<u32> = Places::new(start);
        assert!(places.asks(&1, false, start).has_place);
        assert!(places.asks(&2, false, start).has_place);
        places.seen(&2);
        // Whoever never said who they are is forgotten soon; someone seen keeps their seat
        // through a long silence (connection trouble), as the room itself does.
        let asked = places.asks(&3, false, start + UNSEEN_FOR);
        assert_eq!((asked.has_place, asked.gone), (true, vec![1]));
        places.seen(&3);
        assert!(places.asks(&4, false, start + SILENT_FOR - Duration::from_secs(1)).gone.is_empty());
        assert_eq!(places.asks(&5, false, start + SILENT_FOR).gone, vec![2]);
    }

    #[test]
    fn a_ping_is_answered_only_so_often() {
        let start = Instant::now();
        let mut places: Places<u32> = Places::new(start);
        assert!(!places.answers(&1, start), "no place, no answer");
        places.asks(&1, false, start);
        let answered = (0..1000).filter(|ms| places.answers(&1, start + Duration::from_millis(*ms))).count();
        assert_eq!(answered, 4, "a thousand pings in a second get four answers");
    }
}
