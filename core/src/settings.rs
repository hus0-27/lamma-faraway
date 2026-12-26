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
    pub fn is_older_than(&self, theirs: &RoomSettings, my_id: &str, their_id: &str) -> bool {
        (theirs.rev, their_id) > (self.rev, my_id)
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
}

/// A reaction pinned to a second of a film. Everyone in the room keeps a copy.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Moment {
    pub id: u64,
    /// Film time, seconds.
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
    pub at: f64,
    /// Unix time they left, seconds.
    pub when: i64,
}

fn places_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("places").join(format!("{name}.json"))
}

pub fn load_last_places(folder: &Path, fingerprint: &str) -> Vec<LastPlace> {
    std::fs::read(places_file(folder, fingerprint)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Keep `place` as that person's last place in this film, replacing an older one. Returns the
/// whole list. A place older than the one kept is ignored.
pub fn save_last_place(folder: &Path, fingerprint: &str, place: LastPlace) -> Vec<LastPlace> {
    let mut all = load_last_places(folder, fingerprint);
    if all.iter().any(|p| p.id == place.id && p.when > place.when) {
        return all;
    }
    all.retain(|p| p.id != place.id);
    all.push(place);
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let file = places_file(folder, fingerprint);
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(file, bytes);
    }
    all
}

fn moments_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("moments").join(format!("{name}.json"))
}

pub fn load_moments(folder: &Path, fingerprint: &str) -> Vec<Moment> {
    std::fs::read(moments_file(folder, fingerprint)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Add a moment to a film's file; one already there is not added twice.
pub fn save_moment(folder: &Path, fingerprint: &str, moment: &Moment) {
    let mut all = load_moments(folder, fingerprint);
    if all.iter().any(|m| m.id == moment.id) {
        return;
    }
    all.push(moment.clone());
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let file = moments_file(folder, fingerprint);
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(file, bytes);
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self { user_id: String::new(), name: String::new(), overlay_seconds: 6, room: RoomSettings::default(), share_file: true, identity: Default::default(), identity_since: 0, reduce_motion: None, chat_over_film: false, emoji_noto: false, recent_emoji: Vec::new(), ui_scale: 1.0, last_room: None, show_online: true, relay: String::new(), look_for_updates: true, last_version: String::new() }
    }
}

impl Prefs {
    pub fn load(folder: &Path) -> Self {
        std::fs::read(folder.join("settings.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) {
        let _ = std::fs::create_dir_all(folder);
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(folder.join("settings.json"), bytes);
        }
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
    pub movie_time: f64,
    /// Unix time, in seconds.
    pub at: i64,
}

fn chat_file(folder: &Path, fingerprint: &str) -> PathBuf {
    let name: String = fingerprint.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    folder.join("saved-chat").join(format!("{name}.json"))
}

pub fn load_chat(folder: &Path, fingerprint: &str) -> Vec<SavedMessage> {
    std::fs::read(chat_file(folder, fingerprint)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Add messages to a movie's saved chat. What is already in the file stays;
/// a message is never stored twice.
pub fn save_chat(folder: &Path, fingerprint: &str, messages: &[SavedMessage]) {
    let mut all = load_chat(folder, fingerprint);
    for message in messages {
        if !all.iter().any(|m| m.id == message.id) {
            all.push(message.clone());
        }
    }
    all.sort_by_key(|m| m.at);
    let messages = &all;
    let file = chat_file(folder, fingerprint);
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(messages) {
        let _ = std::fs::write(file, bytes);
    }
}

/// Forget a film's saved chat and its moments.
pub fn delete_chat(folder: &Path, fingerprint: &str) {
    let _ = std::fs::remove_file(chat_file(folder, fingerprint));
    let _ = std::fs::remove_file(moments_file(folder, fingerprint));
}

pub fn delete_all_chats(folder: &Path) {
    let _ = std::fs::remove_dir_all(folder.join("saved-chat"));
    let _ = std::fs::remove_dir_all(folder.join("moments"));
    // Left over from the first version of this feature.
    let _ = std::fs::remove_dir_all(folder.join("chats"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_last_place_per_person_and_the_newest_wins() {
        let folder = std::env::temp_dir().join(format!("lamma-places-{}", std::process::id()));
        let id = lamma_design::identity::Identity::default();
        let place = |who: &str, at: f64, when: i64| LastPlace { id: who.into(), who: who.into(), identity: id, at, when };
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
}
