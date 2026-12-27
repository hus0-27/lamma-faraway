//! Settings: the ones a room shares, the ones that are personal, and the
//! chat saved with a movie when the room has agreed to keep it.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Settings everyone in a room shares. Whoever changes one sends the whole
/// set to the room; the newest change wins.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct RoomSettings {
    /// Friends within this many seconds of each other count as together.
    pub margin: u8,
    /// If set, only this member (by room id) can play, pause and seek.
    pub controller: Option<String>,
    /// Keep the chat with the movie, so "Continue" brings it back.
    pub save_chat: bool,
    /// Counts changes, to tell which set is newest.
    pub rev: u64,
    /// Seconds counted down before the movie starts; 0 starts at once.
    pub countdown: u8,
    /// Nobody in the room shares a character. Off: only the full set must differ.
    pub one_character: bool,
}

impl Default for RoomSettings {
    fn default() -> Self {
        Self { margin: 2, controller: None, save_chat: false, rev: 0, countdown: 3, one_character: true }
    }
}

impl RoomSettings {
    /// Whether a set of settings received from `their_id` should replace ours.
    ///
    /// The count goes round like the hand of a clock: newer means up to half the way ahead, so
    /// no count, however large, is the last one, and nobody can use the counting up. A count of 0
    /// means "nothing was ever changed": whoever has that takes the room's settings as they
    /// are, and settings that claim it are nobody's.
    pub fn is_older_than(&self, theirs: &RoomSettings, my_id: &str, their_id: &str) -> bool {
        match theirs.rev.wrapping_sub(self.rev) {
            _ if theirs.rev == 0 => false,
            _ if self.rev == 0 => true,
            0 => their_id > my_id,
            ahead => ahead < u64::MAX / 2,
        }
    }

    /// The count after one more change. Never 0.
    pub fn next_rev(&self) -> u64 {
        self.rev.wrapping_add(1).max(1)
    }

    /// The same settings with only the numbers the screens offer: a drift of 1 to 3 s, and a
    /// countdown of 3 or 5 s or none.
    pub fn tidy(mut self) -> Self {
        self.margin = self.margin.clamp(1, 3);
        self.countdown = match self.countdown {
            0 => 0,
            1..=3 => 3,
            _ => 5,
        };
        self
    }
}

/// What this computer remembers between launches.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    /// A lasting id for this person on this computer, made on first launch.
    /// It marks which saved chat messages are their own.
    pub user_id: String,
    pub name: String,
    /// How long a message stays over the video; 0 turns the overlay off.
    pub overlay_seconds: u64,
    /// The room settings this person last chose, used for rooms they create.
    pub room: RoomSettings,
    /// Let friends in the room fetch the movie file from this computer.
    pub share_file: bool,
    /// Character, colour and face this person picked, and when (ms since 1970).
    pub identity: lamma_design::identity::Identity,
    pub identity_since: u64,
    /// Reduce motion: None follows the system setting.
    pub reduce_motion: Option<bool>,
    /// Chat panel floats over the film instead of sitting beside it.
    pub chat_over_film: bool,
    /// Quick emojis and reactions: Noto emoji instead of your character.
    pub emoji_noto: bool,
    /// Emoji used lately, newest first.
    pub recent_emoji: Vec<String>,
    /// Size of the whole interface (1.0 is the design's own size).
    pub ui_scale: f32,
    /// The last room this person was in, to come back to.
    pub last_room: Option<LastRoom>,
    /// Friends (people you have watched with) can see when your Lamma is open, what you're
    /// watching, and ask you over. Off: you are invisible, and you don't see them either.
    pub show_online: bool,
    /// Our own relay server (an https address), used before the free public ones. Empty:
    /// the one this build came with, if any.
    pub relay: String,
    /// Ask Lamma's website now and then whether there is a new version.
    pub look_for_updates: bool,
    /// The version last opened here, to say so when it has become a newer one.
    pub last_version: String,
}

/// Enough to come back to a room: its code (with everyone who was in it), what was
/// on, who was there, and when.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LastRoom {
    pub code: String,
    pub title: String,
    pub with: Vec<String>,
    /// Unix time, seconds.
    pub at: i64,
    /// The network id of whoever started the room.
    #[serde(default)]
    pub host: Option<String>,
    /// Who opened the room, with the proof of it (`net::opened_by`), when the room has one.
    #[serde(default)]
    pub opened: Option<(String, Vec<u8>)>,
}

/// A reaction pinned to a second of a film. Everyone in the room keeps a copy.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Moment {
    pub id: u64,
    /// Film time, seconds.
    #[serde(deserialize_with = "crate::saved::number")]
    pub at: f64,
    pub sticker: crate::net::Sticker,
    pub who: String,
    pub character: lamma_design::identity::Character,
    /// Unix time it was pinned, seconds.
    pub when: i64,
}

/// Where someone stopped the last time they left this film. One per person: leaving again
/// moves it. Kept with the film, like moments, after the film is over.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LastPlace {
    /// The member's network id (lasting for a profile).
    pub id: String,
    pub who: String,
    pub identity: lamma_design::identity::Identity,
    /// Film time, seconds.
    #[serde(deserialize_with = "crate::saved::number")]
    pub at: f64,
    /// Unix time they left, seconds.
    pub when: i64,
}

fn places_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("places").join(format!("{name}.json"))
}

pub fn load_last_places(folder: &Path, fingerprint: &str) -> Vec<LastPlace> {
    crate::saved::read(&places_file(folder, fingerprint))
}

/// A film keeps this many people's last places, this many moments and this many lines of
/// saved chat: far more than friends make, so that a program in the room cannot fill the
/// disk. When moments or chat are full, nothing more is added (what is there stays).
pub const MOST_PLACES: usize = 64;
pub const MOST_MOMENTS: usize = 500;
pub const MOST_CHAT: usize = 5000;

/// Keep each of `places` as that person's last place in this film, replacing an older one.
/// Returns the whole list. A place older than the one kept is ignored, and one said to be
/// from later than `now` counts as from now. Of more than `MOST_PLACES`, the newest stay.
pub fn save_last_places(folder: Option<&Path>, fingerprint: &str, had: &[LastPlace], places: Vec<LastPlace>, now: i64) -> Vec<LastPlace> {
    let mut all = match folder {
        Some(folder) => load_last_places(folder, fingerprint),
        None => had.to_vec(),
    };
    let before = all.clone();
    for mut place in places {
        place.when = place.when.min(now);
        if all.iter().any(|p| p.id == place.id && p.when > place.when) {
            continue;
        }
        all.retain(|p| p.id != place.id);
        all.push(place);
    }
    if all.len() > MOST_PLACES {
        all.sort_by_key(|p| std::cmp::Reverse(p.when));
        all.truncate(MOST_PLACES);
    }
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    if let (Some(folder), true) = (folder, all != before) {
        let _ = crate::saved::write(&places_file(folder, fingerprint), &all);
    }
    all
}

fn moments_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("moments").join(format!("{name}.json"))
}

pub fn load_moments(folder: &Path, fingerprint: &str) -> Vec<Moment> {
    crate::saved::read(&moments_file(folder, fingerprint))
}

/// Add a moment to a film's file; one already there is not added twice.
pub fn save_moment(folder: &Path, fingerprint: &str, moment: &Moment) {
    let mut all = load_moments(folder, fingerprint);
    if all.len() >= MOST_MOMENTS || all.iter().any(|m| m.id == moment.id) {
        return;
    }
    all.push(moment.clone());
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let _ = crate::saved::write(&moments_file(folder, fingerprint), &all);
}

impl Default for Prefs {
    fn default() -> Self {
        Self { user_id: String::new(), name: String::new(), overlay_seconds: 6, room: RoomSettings::default(), share_file: true, identity: Default::default(), identity_since: 0, reduce_motion: None, chat_over_film: false, emoji_noto: false, recent_emoji: Vec::new(), ui_scale: 1.0, last_room: None, show_online: true, relay: String::new(), look_for_updates: true, last_version: String::new() }
    }
}

impl Prefs {
    pub fn load(folder: &Path) -> Self {
        crate::saved::read(&folder.join("settings.json"))
    }

    pub fn save(&self, folder: &Path) {
        let _ = crate::saved::write(&folder.join("settings.json"), self);
    }
}

/// One chat message kept with a movie.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SavedMessage {
    /// The same on every member's computer, so copies can be compared.
    pub id: u64,
    /// The sender's lasting id; ours means the message is our own.
    pub author: String,
    /// The sender's name at the time.
    pub who: String,
    pub text: String,
    #[serde(deserialize_with = "crate::saved::number")]
    pub movie_time: f64,
    /// Unix time, in seconds.
    pub at: i64,
}

fn chat_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("saved-chat").join(format!("{name}.json"))
}

pub fn load_chat(folder: &Path, fingerprint: &str) -> Vec<SavedMessage> {
    crate::saved::read(&chat_file(folder, fingerprint))
}

/// Add messages to a movie's saved chat. What is already in the file stays;
/// a message is never stored twice.
pub fn save_chat(folder: &Path, fingerprint: &str, messages: &[SavedMessage]) {
    let mut all = load_chat(folder, fingerprint);
    let mut known: std::collections::HashSet<u64> = all.iter().map(|m| m.id).collect();
    let before = all.len();
    for message in messages {
        if all.len() < MOST_CHAT && known.insert(message.id) {
            all.push(message.clone());
        }
    }
    // Nothing new: the file is left as it is.
    if all.len() == before {
        return;
    }
    all.sort_by_key(|m| m.at);
    let _ = crate::saved::write(&chat_file(folder, fingerprint), &all);
}

/// Forget a film's saved chat and its moments. This is what taking a film out of the
/// history calls, so a history that was set aside as unreadable goes too: it may name the film.
pub fn delete_chat(folder: &Path, fingerprint: &str) {
    crate::saved::forget(&chat_file(folder, fingerprint));
    crate::saved::forget(&moments_file(folder, fingerprint));
    crate::saved::forget_set_aside(&folder.join("history.json"));
}

/// Forget every saved chat and moment. This is what "Erase all" calls, so whatever was set
/// aside as unreadable from the history and the friends list goes too.
pub fn delete_all_chats(folder: &Path) {
    let _ = std::fs::remove_dir_all(folder.join("saved-chat"));
    let _ = std::fs::remove_dir_all(folder.join("moments"));
    // Left over from the first version of this feature.
    let _ = std::fs::remove_dir_all(folder.join("chats"));
    crate::saved::forget_set_aside(&folder.join("history.json"));
    crate::saved::forget_set_aside(&folder.join("friends.json"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_last_place_per_person_and_the_newest_wins() {
        let folder = std::env::temp_dir().join(format!("lamma-places-{}", std::process::id()));
        let id = lamma_design::identity::Identity::default();
        let place = |who: &str, at: f64, when: i64| LastPlace { id: who.into(), who: who.into(), identity: id, at, when };
        let save_last_place = |folder: &std::path::Path, film: &str, place: LastPlace| save_last_places(Some(folder), film, &[], vec![place], 100);
        save_last_place(&folder, "film", place("a", 600.0, 10));
        save_last_place(&folder, "film", place("b", 300.0, 11));
        save_last_place(&folder, "film", place("a", 900.0, 12));
        // An older report of a's place does not undo the newer one.
        let all = save_last_place(&folder, "film", place("a", 100.0, 5));
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].id.as_str(), all[0].at), ("b", 300.0));
        assert_eq!((all[1].id.as_str(), all[1].at), ("a", 900.0));
        assert_eq!(load_last_places(&folder, "film"), all);
        let _ = std::fs::remove_dir_all(folder);
    }

    use super::*;

    #[test]
    fn no_count_of_changes_is_the_last_one() {
        // The largest number there is: the next change still counts as newer, on both sides.
        let top = RoomSettings { rev: u64::MAX, ..Default::default() };
        let next = RoomSettings { rev: top.next_rev(), margin: 1, ..Default::default() };
        assert_eq!(next.rev, 1);
        assert!(top.is_older_than(&next, "aaa", "bbb") && !next.is_older_than(&top, "bbb", "aaa"));
        // A count from far ahead is not a newer one, wherever the room stands.
        for rev in [1, 2, 700, 1 << 40, u64::MAX - 3] {
            let mine = RoomSettings { rev, ..Default::default() };
            let far = RoomSettings { rev: rev.wrapping_add(u64::MAX / 2), ..Default::default() };
            assert!(!mine.is_older_than(&far, "aaa", "zzz"), "{rev}");
            let one_more = RoomSettings { rev: mine.next_rev(), ..Default::default() };
            assert!(mine.is_older_than(&one_more, "zzz", "aaa") && !one_more.is_older_than(&mine, "aaa", "zzz"), "{rev}");
        }
        // A guest who has changed nothing takes the room's settings, whatever their count;
        // settings that were never changed are not sent, so none are taken.
        let guest = RoomSettings::default();
        assert!(guest.is_older_than(&RoomSettings { rev: u64::MAX - 3, ..Default::default() }, "zzz", "aaa"));
        assert!(!guest.is_older_than(&RoomSettings { margin: 3, ..Default::default() }, "aaa", "zzz"));
        assert!(!top.is_older_than(&RoomSettings { margin: 3, ..Default::default() }, "aaa", "zzz"));
    }

    #[test]
    fn room_settings_keep_to_the_numbers_the_screens_offer() {
        for (margin, countdown, tidy) in [(2, 3, (2, 3)), (1, 0, (1, 0)), (3, 5, (3, 5)), (0, 1, (1, 3)), (255, 255, (3, 5)), (9, 4, (3, 5)), (2, 2, (2, 3))] {
            let room = RoomSettings { margin, countdown, ..Default::default() }.tidy();
            assert_eq!((room.margin, room.countdown), tidy);
        }
    }

    #[test]
    fn newest_room_settings_win_and_ties_are_settled_the_same_everywhere() {
        let mine = RoomSettings { rev: 3, ..Default::default() };
        let newer = RoomSettings { rev: 4, margin: 3, ..Default::default() };
        assert!(mine.is_older_than(&newer, "bbb", "aaa"));
        assert!(!newer.is_older_than(&mine, "aaa", "bbb"));
        // Two people changing at once: both sides must pick the same winner.
        let other = RoomSettings { rev: 3, margin: 1, ..Default::default() };
        assert!(mine.is_older_than(&other, "aaa", "bbb"));
        assert!(!other.is_older_than(&mine, "bbb", "aaa"));
    }

    #[test]
    fn prefs_and_chat_survive_saving() {
        let folder = std::env::temp_dir().join(format!("lamma-settings-{}", std::process::id()));
        assert_eq!(Prefs::load(&folder), Prefs::default());
        let prefs = Prefs { user_id: "u1".into(), name: "Hussam".into(), overlay_seconds: 10, room: RoomSettings { margin: 3, save_chat: true, rev: 7, ..Default::default() }, share_file: false, ..Default::default() };
        prefs.save(&folder);
        assert_eq!(Prefs::load(&folder), prefs);

        let chat = vec![SavedMessage { id: 1, author: "u2".into(), who: "Karim".into(), text: "salam 😂".into(), movie_time: 912.0, at: 1_797_000_000 }];
        assert!(load_chat(&folder, "abcd-1234").is_empty());
        save_chat(&folder, "abcd-1234", &chat);
        assert_eq!(load_chat(&folder, "abcd-1234"), chat);
        assert_eq!(load_chat(&folder, "../abcd-1234"), chat, "odd characters are dropped from the file name");
        // Saving again, from another window or another evening, adds and never doubles.
        let later = SavedMessage { id: 2, author: "u1".into(), who: "Hussam".into(), text: "back again".into(), movie_time: 950.0, at: 1_797_090_000 };
        save_chat(&folder, "abcd-1234", &[later.clone(), chat[0].clone()]);
        assert_eq!(load_chat(&folder, "abcd-1234"), vec![chat[0].clone(), later]);
        delete_chat(&folder, "abcd-1234");
        assert!(load_chat(&folder, "abcd-1234").is_empty());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// A program in the room cannot make what is saved with a film grow without end: each
    /// file holds so much. What was saved first stays; a last place said to be from the
    /// far future counts as from now, so a real one after it still wins.
    #[test]
    fn what_is_saved_with_a_film_holds_only_so_much() {
        let folder = std::env::temp_dir().join(format!("lamma-holds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let line = |id: u64| SavedMessage { id, author: "u2".into(), who: "Carl".into(), text: "again and again".into(), movie_time: 1.0, at: id as i64 };
        save_chat(&folder, "film", &(0..MOST_CHAT as u64 + 500).map(line).collect::<Vec<_>>());
        save_chat(&folder, "film", &[line(999_999)]);
        let chat = load_chat(&folder, "film");
        assert_eq!((chat.len(), chat[0].id, chat.iter().any(|m| m.id == 999_999)), (MOST_CHAT, 0, false));

        let pin = |id: u64| Moment { id, at: id as f64, sticker: crate::net::Sticker::Character(lamma_design::identity::Reaction::ALL[0]), who: "Carl".into(), character: lamma_design::identity::Character::ALL[0], when: 1 };
        for id in 0..MOST_MOMENTS as u64 + 20 {
            save_moment(&folder, "film", &pin(id));
        }
        assert_eq!(load_moments(&folder, "film").len(), MOST_MOMENTS);

        let place = |who: &str, at: f64, when: i64| LastPlace { id: who.into(), who: who.into(), identity: Default::default(), at, when };
        let crowd: Vec<LastPlace> = (0..200).map(|n| place(&format!("guest-{n}"), 10.0, n)).collect();
        let kept = save_last_places(Some(&folder), "film", &[], crowd, 1000);
        assert_eq!(kept.len(), MOST_PLACES);
        assert!(kept.iter().all(|p| p.when >= 200 - MOST_PLACES as i64), "the newest places are the ones kept");
        save_last_places(Some(&folder), "film", &[], vec![place("ben", 10.0, i64::MAX)], 1000);
        let kept = save_last_places(Some(&folder), "film", &[], vec![place("ben", 700.0, 1001)], 1001);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(kept.iter().find(|p| p.id == "ben").map(|p| p.at), Some(700.0), "a place dated in the far future could not be moved any more");
    }

    /// Film times come from other people's apps. One that is not a number must not cost
    /// what was already saved with the film.
    #[test]
    fn what_was_saved_survives_a_time_that_is_not_a_number() {
        let folder = std::env::temp_dir().join(format!("lamma-odd-numbers-{}", std::process::id()));
        let line = |id: u64, movie_time: f64| SavedMessage { id, author: "u2".into(), who: "Karim".into(), text: "salam".into(), movie_time, at: id as i64 };
        save_chat(&folder, "film", &[line(1, 10.0)]);
        save_chat(&folder, "film", &[line(2, f64::NAN)]);
        save_chat(&folder, "film", &[line(3, 30.0)]);
        let chat = load_chat(&folder, "film");

        let pin = |id: u64, at: f64| Moment { id, at, sticker: crate::net::Sticker::Character(lamma_design::identity::Reaction::ALL[0]), who: "Karim".into(), character: lamma_design::identity::Character::ALL[0], when: 1 };
        save_moment(&folder, "film", &pin(1, 10.0));
        save_moment(&folder, "film", &pin(2, f64::INFINITY));
        save_moment(&folder, "film", &pin(3, 30.0));
        let moments = load_moments(&folder, "film");

        let place = |who: &str, at: f64| LastPlace { id: who.into(), who: who.into(), identity: Default::default(), at, when: 1 };
        let save_last_place = |folder: &std::path::Path, film: &str, place: LastPlace| save_last_places(Some(folder), film, &[], vec![place], 100);
        save_last_place(&folder, "film", place("a", 600.0));
        save_last_place(&folder, "film", place("b", f64::NAN));
        let places = save_last_place(&folder, "film", place("c", 30.0));
        let _ = std::fs::remove_dir_all(&folder);

        assert_eq!(chat.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2, 3], "the chat saved earlier is gone");
        assert_eq!(moments.iter().map(|m| m.id).collect::<Vec<_>>().len(), 3, "the moments saved earlier are gone");
        assert!(["a", "b", "c"].iter().all(|id| places.iter().any(|p| p.id == *id)), "the last places saved earlier are gone");
        assert!(chat.iter().chain([]).all(|m| m.movie_time.is_finite()) && moments.iter().all(|m| m.at.is_finite()) && places.iter().all(|p| p.at.is_finite()));
    }

    /// A chat file hurt by an earlier version (a time written as `null`) is read again, and
    /// a file nobody can read is set aside, not written over.
    #[test]
    fn a_file_hurt_before_is_read_again_and_an_unreadable_one_is_kept() {
        let folder = std::env::temp_dir().join(format!("lamma-hurt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("saved-chat")).unwrap();
        let hurt = r#"[{"id":1,"author":"u2","who":"Karim","text":"salam","movie_time":912.0,"at":5},{"id":2,"author":"u2","who":"Karim","text":"still here","movie_time":null,"at":6}]"#;
        std::fs::write(folder.join("saved-chat").join("film.json"), hurt).unwrap();
        let chat = load_chat(&folder, "film");
        assert_eq!(chat.iter().map(|m| (m.id, m.movie_time)).collect::<Vec<_>>(), [(1, 912.0), (2, 0.0)]);

        std::fs::write(folder.join("saved-chat").join("other.json"), "[{\"id\":1, and then the disk was full").unwrap();
        assert!(load_chat(&folder, "other").is_empty());
        let line = SavedMessage { id: 7, author: "u1".into(), who: "Hussam".into(), text: "a new line".into(), movie_time: 1.0, at: 9 };
        save_chat(&folder, "other", &[line.clone()]);
        assert_eq!(load_chat(&folder, "other"), [line]);
        let aside = folder.join("saved-chat").join("other.json.damaged");
        assert!(std::fs::read_to_string(&aside).unwrap().contains("and then the disk was full"), "the unreadable file was written over");
        // Erasing the film's chat erases what was set aside from it, too.
        std::fs::write(folder.join("history.json.damaged"), "names the film").unwrap();
        delete_chat(&folder, "other");
        assert!(!aside.exists() && !folder.join("history.json.damaged").exists());
        std::fs::remove_dir_all(&folder).ok();
    }
}
