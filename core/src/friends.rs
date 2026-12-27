//! Friends: the people you have watched with, found again by their lasting network id.
//!
//! Like the watch history this is private and stays on this computer. Nobody is added by
//! hand: watching a film in the same room makes someone a friend, and every evening
//! together is noted with the film.

use lamma_design::identity::Identity;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Watching the same film again within this many seconds is the same evening.
const SAME_EVENING: i64 = 6 * 3600;
/// The list holds this many friends. Someone new is not added to a full list (forget
/// someone first); nobody is ever dropped from it to make room.
pub const MOST: usize = 500;

/// One film watched together, with when it was last watched.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Together {
    pub fingerprint: String,
    pub title: String,
    #[serde(default)]
    pub poster: Option<String>,
    /// Unix seconds.
    pub first: i64,
    pub last: i64,
    /// How many evenings it was watched together.
    pub evenings: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Friend {
    /// Their lasting network id: the same in every room.
    pub id: String,
    /// The name and character they had the last time.
    pub name: String,
    pub identity: Identity,
    /// When you first and last watched together (unix seconds).
    pub first: i64,
    pub last: i64,
    /// Newest first.
    pub films: Vec<Together>,
    /// Where their Lamma was last reached (an address code from the network), to find them
    /// again quickly; they are found by id alone too.
    #[serde(default)]
    pub hint: Option<String>,
    /// Their Lamma signs what it says in a room (0.3.1 and later): since it first did,
    /// nothing unsigned is taken as theirs.
    #[serde(default)]
    pub signs: bool,
}

impl Friend {
    /// Evenings together, over every film.
    pub fn evenings(&self) -> u32 {
        self.films.iter().map(|f| f.evenings).sum()
    }
}

/// What is known of the film being watched, for noting it with the people in the room.
pub struct Film<'a> {
    pub fingerprint: &'a str,
    pub title: &'a str,
    pub poster: Option<&'a str>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Friends {
    /// Most recently together first.
    pub list: Vec<Friend>,
}

impl Friends {
    pub fn load(folder: &Path) -> Self {
        crate::saved::read(&folder.join("friends.json"))
    }

    /// Written to a side file and swapped in, so a crash cannot leave a broken list (see `saved`).
    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        crate::saved::write(&folder.join("friends.json"), self)
    }

    pub fn get(&self, id: &str) -> Option<&Friend> {
        self.list.iter().find(|f| f.id == id)
    }

    /// Note that we are watching `film` with this person right now (`time`, unix seconds).
    /// Called every few seconds while watching; the same evening only counts once.
    pub fn note(&mut self, id: &str, name: &str, identity: Identity, film: &Film, time: i64) {
        let index = match self.list.iter().position(|f| f.id == id) {
            Some(index) => index,
            None if self.list.len() >= MOST => return,
            None => {
                self.list.push(Friend { id: id.to_string(), name: name.to_string(), identity, first: time, last: time, films: Vec::new(), hint: None, signs: false });
                self.list.len() - 1
            }
        };
        let friend = &mut self.list[index];
        friend.name = name.chars().take(40).collect();
        friend.identity = identity;
        friend.last = friend.last.max(time);
        match friend.films.iter_mut().find(|f| f.fingerprint == film.fingerprint) {
            Some(seen) => {
                if time - seen.last > SAME_EVENING {
                    seen.evenings += 1;
                }
                seen.last = seen.last.max(time);
                seen.title = film.title.to_string();
                if film.poster.is_some() {
                    seen.poster = film.poster.map(str::to_string);
                }
            }
            None => friend.films.push(Together {
                fingerprint: film.fingerprint.to_string(),
                title: film.title.to_string(),
                poster: film.poster.map(str::to_string),
                first: time,
                last: time,
                evenings: 1,
            }),
        }
        friend.films.sort_by(|a, b| b.last.cmp(&a.last));
        self.list.sort_by(|a, b| b.last.cmp(&a.last));
    }

    /// Keep where a friend's Lamma can be reached. True when it changed.
    pub fn set_hint(&mut self, id: &str, code: &str) -> bool {
        match self.list.iter_mut().find(|f| f.id == id) {
            Some(friend) if friend.hint.as_deref() != Some(code) => {
                friend.hint = Some(code.to_string());
                true
            }
            _ => false,
        }
    }

    /// Note that a friend's Lamma signs what it says. True when that is news.
    pub fn set_signs(&mut self, id: &str) -> bool {
        match self.list.iter_mut().find(|f| f.id == id) {
            Some(friend) if !friend.signs => {
                friend.signs = true;
                true
            }
            _ => false,
        }
    }

    /// Forget someone: they stay gone until you watch together again.
    pub fn forget(&mut self, id: &str) {
        self.list.retain(|f| f.id != id);
    }

    /// The friends, most recently together first.
    pub fn iter(&self) -> impl Iterator<Item = &Friend> {
        self.list.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watching_together_makes_a_friend_and_counts_evenings() {
        let mut friends = Friends::default();
        let id = Identity::default();
        let dusk = Film { fingerprint: "a", title: "Dusk", poster: None };
        let sunset = Film { fingerprint: "b", title: "Sunset", poster: Some("p.jpg") };
        friends.note("rania", "Rania", id, &dusk, 1000);
        friends.note("rania", "Rania", id, &dusk, 1030);
        friends.note("yacine", "Yacine", id, &dusk, 1040);
        // The next day: a second evening with the same film, and a new film.
        friends.note("rania", "Rania K", id, &dusk, 1000 + 86_400);
        friends.note("rania", "Rania K", id, &sunset, 1000 + 86_500);
        let rania = friends.get("rania").unwrap();
        assert_eq!(rania.name, "Rania K");
        assert_eq!(rania.films.len(), 2);
        assert_eq!(rania.films[0].title, "Sunset");
        assert_eq!(rania.films[1].evenings, 2);
        assert_eq!(rania.evenings(), 3);
        assert_eq!(friends.list[0].id, "rania", "most recent first");
        friends.forget("yacine");
        assert!(friends.get("yacine").is_none());
    }
}
