//! Tonight: a film everyone on a watch list agreed on gets an evening. One person presses
//! "Tonight", the others are asked once, and whoever has no copy gets one in the background,
//! so by night everyone holds the same file. An hour is optional: it is there to warn early
//! when a copy will be late, and to call everyone in with the normal invitation.
//!
//! Every person's app keeps the whole evening. Apps tell each other what changed (see
//! `knock`), and the newest word wins: each person speaks for themselves, and the plan (the
//! hour, the open room, called off) is whoever changed it last. What a friend's app sends is
//! first cut to what an evening can honestly hold (`tidied`), as watch lists are. What the
//! apps do about it is in `session/evenings.rs`; every word people read is in `words`, below.

use crate::lists::Person;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Limits on what a friend can send.
const MAX_EVENINGS: usize = 20;
const MAX_PEOPLE: usize = 24;
/// An evening's, a list's, an entry's or a person's id is never longer than this.
const MAX_ID: usize = 80;
/// A film's fingerprint is never longer than this.
const MAX_FINGERPRINT: usize = 40;
/// Two clocks may disagree by a day at most: what is dated later than that is not taken.
const AHEAD: i64 = 24 * 3600;
/// No hour is further away than this (the screens offer the next 24 hours).
const FARTHEST: i64 = 8 * 24 * 3600;
/// How long after its hour an evening is still an evening.
const AFTER: i64 = 8 * 3600;
/// Someone who opens Lamma this long after the call is still called in.
const CALL_LASTS: i64 = 2 * 3600;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    /// Tonight, whenever everyone is there.
    #[default]
    NoTime,
    /// Unix seconds.
    At(i64),
    /// Not tonight after all; the copies keep coming.
    Later,
}

/// When it is, and whether it still is. The stamp comes first, so the newest plan is the
/// greatest one, and two apps always settle on the same.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(default)]
pub struct Plan {
    pub at: i64,
    pub when: When,
    /// Who opened the room, and when: everyone is called in then, whatever the hour.
    pub open: Option<(String, i64)>,
    /// Called off.
    pub over: bool,
}

/// The copy everybody gets.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(default)]
pub struct Film {
    pub at: i64,
    pub fingerprint: String,
    pub name: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Answer {
    #[default]
    Asked,
    In,
    Out,
}

/// Why a copy isn't coming right now.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Wait {
    #[default]
    No,
    Paused,
    Wifi,
    Room,
    /// Whoever has the film is asleep or away.
    Giver,
}

/// Where one person stands, in their own words.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(default)]
pub struct Part {
    pub at: i64,
    pub answer: Answer,
    /// Which copy this is about: the evening's, or one they had already.
    pub film: String,
    pub got: u64,
    /// The whole film is there.
    pub whole: bool,
    /// Others can get it from them.
    pub gives: bool,
    /// When it should be there (unix seconds; 0: can't tell yet).
    pub due: i64,
    /// Bytes a second lately, what `due` was worked out from.
    pub rate: u64,
    /// It goes through a relay, because the two homes can't connect directly.
    pub slow: bool,
    pub wait: Wait,
}

/// New fields may be added here (they travel as JSON, and `default` fills in what an older
/// app didn't send), unlike in everything else friends' apps exchange.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Evening {
    pub id: String,
    /// The watch list and the entry it came from.
    pub list: String,
    pub entry: String,
    pub title: String,
    pub year: String,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    /// How long the film is.
    pub minutes: u32,
    pub series: bool,
    pub people: Vec<Person>,
    /// Who set it, and when.
    pub by: String,
    pub made: i64,
    /// The evening's own room: everyone has the way in from the start, so it works whoever
    /// is there first. And the proof that `by` opened it (`net::opened_by`).
    pub code: String,
    pub proof: Vec<u8>,
    pub plan: Plan,
    pub film: Option<Film>,
    pub parts: BTreeMap<String, Part>,
}

/// A new stamp, newer than the one it replaces even where two clocks disagree.
pub fn stamp(old: i64, now: i64) -> i64 {
    now.max(old.saturating_add(1))
}

impl Evening {
    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn part(&self, id: &str) -> Part {
        self.parts.get(id).cloned().unwrap_or_default()
    }

    pub fn answer(&self, id: &str) -> Answer {
        self.parts.get(id).map_or(Answer::Asked, |p| p.answer)
    }

    /// Everyone who hasn't said "not tonight".
    pub fn still_in(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| self.answer(&p.id) != Answer::Out)
    }

    pub fn hour(&self) -> Option<i64> {
        match self.plan.when {
            When::At(hour) => Some(hour),
            _ => None,
        }
    }

    /// When it stops being anybody's evening (unix seconds).
    pub fn ends(&self) -> i64 {
        let told = self.plan.at.max(self.made);
        let planned = match self.plan.when {
            When::At(hour) => hour + AFTER,
            When::NoTime => told + 24 * 3600,
            When::Later => told + 7 * 24 * 3600,
        };
        self.plan.open.as_ref().map_or(planned, |(_, at)| planned.max(at + AFTER))
    }

    pub fn live(&self, now: i64) -> bool {
        !self.plan.over && now < self.ends()
    }

    /// Everyone called in so far was called at this moment. An hour that has passed and a
    /// room that was opened are one call, not two.
    pub fn called_at(&self, now: i64) -> Option<i64> {
        let hour = self.hour().filter(|h| *h <= now);
        let open = self.plan.open.as_ref().map(|(_, at)| *at);
        let at = match (hour, open) {
            (Some(h), Some(o)) => h.min(o),
            (h, o) => h.or(o)?,
        };
        (now - at < CALL_LASTS).then_some(at)
    }

    /// Who has the evening's copy and lets others get it.
    pub fn givers(&self) -> impl Iterator<Item = &Person> {
        self.still_in().filter(|p| {
            let part = self.part(&p.id);
            part.answer == Answer::In && part.whole && part.gives && self.film.as_ref().is_some_and(|f| f.fingerprint == part.film)
        })
    }

    /// Who said they're in and has no copy yet.
    pub fn getting(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| self.parts.get(&p.id).is_some_and(|p| p.answer == Answer::In && !p.whole))
    }

    /// Everyone who is coming holds the film.
    pub fn everyone_has_it(&self) -> bool {
        self.still_in().count() > 1 && self.still_in().all(|p| self.parts.get(&p.id).is_some_and(|p| p.answer == Answer::In && p.whole))
    }

    /// Whose copy won't be there by the hour, and when it should be: the latest first.
    pub fn late(&self) -> Vec<(&Person, i64)> {
        let Some(hour) = self.hour() else { return Vec::new() };
        let mut late: Vec<(&Person, i64)> = self.getting().map(|p| (p, self.part(&p.id).due)).filter(|(_, due)| *due > hour).collect();
        late.sort_by_key(|(_, due)| -due);
        late
    }

    /// Change the plan: everyone is told, and the newest change counts.
    pub fn replan(&mut self, now: i64, change: impl FnOnce(&mut Plan)) {
        change(&mut self.plan);
        self.plan.at = stamp(self.plan.at, now);
    }

    /// Take in the copy of this evening that `from` sent (see `tidied`). `me` speaks for
    /// themselves here only, and `from` for themselves: about the others the newest word is
    /// taken only from someone who heard it, until they have `spoken` here themselves.
    fn merge(&mut self, theirs: &Evening, me: &str, from: &str, spoken: &HashSet<(String, String)>) {
        if theirs.plan > self.plan {
            self.plan = theirs.plan.clone();
        }
        if let Some(film) = &theirs.film {
            if self.film.as_ref().is_none_or(|mine| film > mine) {
                self.film = Some(film.clone());
            }
        }
        for (who, part) in theirs.parts.iter().filter(|(who, _)| *who != me) {
            let hearsay = !spoken.contains(&(self.id.clone(), who.clone()));
            let newer = self.parts.get(who).is_none_or(|mine| part > mine);
            if self.person(who).is_some() && if who == from { newer || hearsay } else { newer && hearsay } {
                self.parts.insert(who.clone(), part.clone());
            }
        }
    }
}

/// What a friend's app sent, cut to what an evening can honestly hold. `None`: it isn't one.
fn tidied(mut e: Evening, now: i64) -> Option<Evening> {
    let an_id = |id: &str| !id.is_empty() && id.len() <= MAX_ID;
    let told = |at: i64| (0..=now + AHEAD).contains(&at);
    let people: HashSet<String> = e.people.iter().map(|p| p.id.clone()).collect();
    let an_evening = an_id(&e.id) && an_id(&e.list) && e.entry.len() <= MAX_ID && e.code.len() <= 8000 && e.proof.len() <= 64;
    let its_people = e.people.len() <= MAX_PEOPLE && people.len() == e.people.len() && people.iter().all(|id| an_id(id)) && people.contains(&e.by);
    let its_plan = told(e.made)
        && told(e.plan.at)
        && !matches!(e.plan.when, When::At(hour) if !(0..=now + FARTHEST).contains(&hour))
        && e.plan.open.as_ref().is_none_or(|(who, at)| people.contains(who) && told(*at));
    if !(an_evening && its_people && its_plan) {
        return None;
    }
    let cut = |text: &mut String, most: usize| *text = text.chars().take(most).collect();
    cut(&mut e.title, 200);
    cut(&mut e.year, 8);
    e.poster = e.poster.filter(|path| path.len() <= 120);
    e.backdrop = e.backdrop.filter(|path| path.len() <= 120);
    for person in &mut e.people {
        cut(&mut person.name, 40);
    }
    let a_film = |f: &Film| told(f.at) && f.size > 0 && f.size <= crate::fetch::LARGEST && f.fingerprint.len() <= MAX_FINGERPRINT && f.name.chars().count() <= 300;
    e.film = e.film.filter(a_film);
    e.parts.retain(|who, part| people.contains(who) && told(part.at) && part.film.len() <= MAX_FINGERPRINT);
    for part in e.parts.values_mut() {
        // Any year a clock can show.
        part.due = part.due.clamp(0, 1 << 36);
    }
    Some(e)
}

/// What only this device knows about an evening. It is never sent.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Mine {
    /// Our copy, once whole: where it is, which one it is, and how big.
    pub path: Option<String>,
    pub film: String,
    pub size: u64,
    pub paused: bool,
    /// The copy we said yes to getting, and its size. Another one is asked about again.
    pub agreed: Option<(String, u64)>,
    /// Mobile data is fine for this one.
    pub mobile: bool,
    /// Whether others get it from here (`None`: as Settings says).
    pub gives: Option<bool>,
    /// The call we were last given (see `Evening::called_at`).
    pub called: i64,
    /// Late people already warned about, for which hour.
    pub warned: Vec<(String, i64)>,
    /// "Go on" without these people.
    pub went_on: Vec<String>,
    /// "Everyone has it" was announced.
    pub told_ready: bool,
    /// We watched it.
    pub watched: bool,
}

/// Every evening, kept in the profile folder.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Tonight {
    pub all: Vec<Evening>,
    pub mine: BTreeMap<String, Mine>,
    /// Keep this computer awake while a film is on its way.
    pub awake: bool,
    /// (evening, person): who told us about themselves since Lamma opened.
    #[serde(skip)]
    pub spoken: HashSet<(String, String)>,
}

impl Default for Tonight {
    fn default() -> Self {
        Self { all: Vec::new(), mine: BTreeMap::new(), awake: true, spoken: HashSet::new() }
    }
}

impl Tonight {
    pub fn load(folder: &Path) -> Self {
        crate::saved::read(&folder.join("tonight.json"))
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        crate::saved::write(&folder.join("tonight.json"), self)
    }

    pub fn get(&self, id: &str) -> Option<&Evening> {
        self.all.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Evening> {
        self.all.iter_mut().find(|e| e.id == id)
    }

    pub fn mine(&self, id: &str) -> Mine {
        self.mine.get(id).cloned().unwrap_or_default()
    }

    pub fn mine_mut(&mut self, id: &str) -> &mut Mine {
        self.mine.entry(id.to_string()).or_default()
    }

    /// Forget evenings that are long over. A called-off one stays until then, so a friend's
    /// older copy can't bring it back.
    pub fn prune(&mut self, now: i64) -> bool {
        let before = self.all.len();
        self.all.retain(|e| now < e.ends());
        let all = &self.all;
        self.mine.retain(|id, _| all.iter().any(|e| e.id == *id));
        self.spoken.retain(|(id, _)| all.iter().any(|e| e.id == *id));
        self.all.len() != before
    }

    /// Forget this person: the evenings they set go, and in the others they get nothing more
    /// from here and are told nothing more. True when something changed.
    pub fn forget(&mut self, person: &str) -> bool {
        if !self.all.iter().any(|e| e.person(person).is_some()) {
            return false;
        }
        self.all.retain(|e| e.by != person);
        for e in &mut self.all {
            e.people.retain(|p| p.id != person);
            e.parts.remove(person);
        }
        true
    }

    /// Take in evenings from `from`: ones we know, and new ones they and we are both in, whose
    /// people are all on a watch list we share. True when something changed.
    pub fn receive(&mut self, from: &str, me: &str, now: i64, on_a_shared_list: impl Fn(&Evening) -> bool, theirs: Vec<Evening>) -> bool {
        let mut changed = false;
        for mut evening in theirs.into_iter().take(MAX_EVENINGS).filter_map(|e| tidied(e, now)) {
            if evening.person(from).is_none() || evening.person(me).is_none() || now >= evening.ends() {
                continue;
            }
            let room = self.all.len() < MAX_EVENINGS;
            match self.all.iter_mut().find(|e| e.id == evening.id) {
                Some(mine) if mine.person(from).is_some() => {
                    let before = mine.clone();
                    mine.merge(&evening, me, from, &self.spoken);
                    changed |= *mine != before;
                }
                None if room && !evening.plan.over && on_a_shared_list(&evening) => {
                    // Our own part is ours to write.
                    evening.parts.remove(me);
                    self.all.push(evening.clone());
                    changed = true;
                }
                _ => continue,
            }
            if evening.parts.contains_key(from) {
                self.spoken.insert((evening.id, from.to_string()));
            }
        }
        changed
    }
}

/// Evenings travel as JSON, so later versions can add to them.
pub fn pack(evenings: &[Evening]) -> String {
    serde_json::to_string(evenings).unwrap_or_default()
}

/// Each on its own: one we can't read (from a newer Lamma, say) doesn't cost us the others.
pub fn unpack(text: &str) -> Vec<Evening> {
    let all: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    all.into_iter().filter_map(|e| serde_json::from_value(e).ok()).collect()
}

/// The hours offered first: this evening's at 20, 21 and 22, or the next three when it is
/// late already.
pub fn hours(now: chrono::DateTime<chrono::Local>) -> [i64; 3] {
    use chrono::Timelike;
    let midnight = now.timestamp() - i64::from(now.num_seconds_from_midnight());
    let first = if now.hour() < 19 { 20 } else { (now + chrono::Duration::minutes(30)).hour() as i64 + 1 };
    // Half past eleven at night gives 1: the next day's.
    let first = if first < i64::from(now.hour()) { first + 24 } else { first };
    [0, 1, 2].map(|i| midnight + (first + i) * 3600)
}

/// The next quarter of an hour that leaves a few minutes after `due`.
pub fn after(due: i64) -> i64 {
    (due + 5 * 60 + 899).div_euclid(900) * 900
}

/// Everything people read about an evening, for both apps. Change it here.
pub mod words {
    use super::*;
    use crate::media::{size_text, speed_text};

    pub const TONIGHT: &str = "Tonight";
    pub const YOU: &str = "You";
    pub const GETTING: &str = "Getting the film";
    pub const ASK: &str = "Ask everyone";
    pub const NOT_NOW: &str = "Not now";
    pub const NOT_TONIGHT: &str = "Not tonight";
    pub const GET_IT: &str = "Get it";
    pub const IM_IN: &str = "I'm in";
    pub const WHAT_TIME: &str = "At what time?";
    pub const WHY_A_TIME: &str = "With a time, Lamma warns early if a copy will be late, and invites everyone when it's time.";
    pub const NO_TIME: &str = "No time";
    pub const OTHER: &str = "Other…";
    pub const CHANGE_TIME: &str = "Change the time";
    pub const SAVE_TIME: &str = "Tell everyone";
    pub const CALL_OFF: &str = "Call it off";
    pub const OPEN_NOW: &str = "Open the room now";
    pub const START_NOW: &str = "Start now";
    pub const JOIN: &str = "Join the room";
    pub const MISSED: &str = "Tonight's film is on";
    pub const PAUSE: &str = "Pause";
    pub const GO_AHEAD: &str = "Carry on";
    pub const STOP: &str = "Stop";
    pub const STOP_GIVING: &str = "Stop giving it";
    pub const GIVE_AGAIN: &str = "Give it again";
    pub const ANOTHER_EVENING: &str = "Another evening";
    pub const CHOOSE_FILE: &str = "Choose the file";
    pub const ANYWAY: &str = "Set the time anyway";
    pub const DONE: &str = "Done";
    pub const GO_ON: &str = "Go on";
    pub const TRY_AGAIN: &str = "Try again";
    pub const WAIT_WIFI: &str = "Wait for Wi-Fi";
    pub const USE_MOBILE: &str = "Use mobile data";
    pub const KEEP_WAITING: &str = "Keep waiting";
    pub const AWAKE: &str = "Keep this computer awake";
    pub const AWAKE_NOTE: &str = "Until everyone has it. Keep it plugged in.";
    pub const CAN_LEAVE: &str = "You can leave Lamma while it comes.";
    pub const EVERYONE_HAS_IT: &str = "Everyone has it";
    pub const NOT_ON_WIFI: &str = "You're not on Wi-Fi";
    pub const NO_ROOM: &str = "Not enough room on this phone";
    pub const NO_ROOM_COMPUTER: &str = "Not enough room on this computer";
    pub const CLOSING: &str = "The film is still on its way";
    pub const CLOSING_NOTE: &str = "The window goes away, but the film keeps coming. Quit stops it.";
    pub const CLOSING_GIVER_NOTE: &str = "The window goes away, and your friends keep getting it. Quit stops it.";
    pub const CLOSE_WINDOW: &str = "Close the window";
    pub const QUIT: &str = "Quit Lamma";

    /// "21:00", on this device's clock.
    pub fn clock(at: i64) -> String {
        chrono::DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default()
    }

    /// "2 h 11".
    pub fn long(minutes: u32) -> String {
        match (minutes / 60, minutes % 60) {
            (0, 0) => String::new(),
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m:02}"),
        }
    }

    /// The copy everybody gets is another one than we said yes to, or a very large one.
    pub fn other_copy(title: &str, size: u64) -> String {
        format!("The copy of {title} is {}. Press \"{GO_AHEAD}\" to get it.", size_text(size))
    }

    /// "Rania", "Rania and Amine", "Rania, Amine and 2 more".
    pub fn names(people: &[String]) -> String {
        match people {
            [] => String::new(),
            [a] => a.clone(),
            [a, b] => format!("{a} and {b}"),
            [a, b, c] => format!("{a}, {b} and {c}"),
            [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
        }
    }

    fn number(n: usize) -> String {
        ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"].get(n).map_or(n.to_string(), |w| (*w).to_string())
    }

    /// "The Long Ridge, tonight?"
    pub fn ask(title: &str) -> String {
        format!("{title}, tonight?")
    }

    /// Under it: "2 h 11 · 2.1 GB · everyone said they're in".
    pub fn facts(minutes: u32, size: u64, agreed: bool) -> String {
        let size = if size > 0 { size_text(size) } else { String::new() };
        let agreed = if agreed { "everyone said they're in" } else { "" };
        [long(minutes), size, agreed.into()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// Someone's line before they are asked.
    pub fn before(has: bool, me: bool, here: &str) -> String {
        match (has, me) {
            (true, true) => format!("On this {here}"),
            (true, false) => "Has a copy".into(),
            (false, _) => "Needs a copy".into(),
        }
    }

    /// "Tonight at 21:00".
    pub fn heading(e: &Evening) -> String {
        match e.plan.when {
            When::At(hour) => format!("Tonight at {}", clock(hour)),
            When::NoTime => TONIGHT.to_string(),
            When::Later => ANOTHER_EVENING.to_string(),
        }
    }

    /// Under the question: what the others will see.
    pub fn how_it_goes(need: usize, here: bool) -> &'static str {
        match (need, here) {
            (0, _) => "Everyone has a copy already. They each get a question, and press once to say they're in.",
            (_, true) => "They each get a question, and press once to start getting it from you. Then they can leave Lamma.",
            (_, false) => "They each get a question, and press once to start getting it. Then they can leave Lamma.",
        }
    }

    /// "Hussam says tonight at 21:00".
    pub fn says(e: &Evening) -> String {
        let who = e.person(&e.by).map_or("A friend", |p| p.name.as_str());
        match e.plan.when {
            When::At(hour) => format!("{who} says tonight at {}", clock(hour)),
            _ => format!("{who} says tonight"),
        }
    }

    /// What the question tells someone about their copy. `due`: when it should be here, when
    /// that is known; `slow`: it goes through a relay.
    pub fn your_copy(e: &Evening, whole: bool, due: Option<i64>, slow: bool) -> String {
        let Some(film) = &e.film else {
            return if whole { "You have it already.".into() } else { "Nobody has a copy yet. Yours starts coming when one of you does.".into() };
        };
        let size = size_text(film.size);
        match (whole, due, slow) {
            (true, ..) => "You have it already. Those who don't can get it from you.".into(),
            (_, Some(at), true) => format!("You need a copy first. It's {size}, and your homes can't connect directly, so it goes slowly: about {}.", clock(at)),
            (_, Some(at), false) => format!("You need a copy first. It's {size} and should be here at about {}.", clock(at)),
            _ => format!("You need a copy first. It's {size}."),
        }
    }

    /// "0.6 of 2.1 GB".
    pub fn so_far(got: u64, size: u64) -> String {
        let whole = size_text(size);
        let (number, unit) = whole.split_once(' ').unwrap_or((&whole, ""));
        let part = if unit == "GB" { format!("{:.1}", got as f64 / 1e9) } else { format!("{:.0}", got as f64 / 1e6) };
        format!("{part} of {number} {unit}")
    }

    /// How a line in the evening's list of people is coloured.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Tone {
        Plain,
        Good,
        Warn,
    }

    /// One person's line: under the name, at the end (when it should be there, and the speed
    /// on a line below), and its colour.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Line {
        pub note: String,
        pub end: String,
        pub tone: Tone,
        /// How much of the film they have, 0 to 1.
        pub part: f32,
    }

    pub fn line(e: &Evening, id: &str, me: &str, here: &str) -> Line {
        let part = e.part(id);
        let size = e.film.as_ref().map_or(0, |f| f.size);
        let plain = |note: &str| Line { note: note.into(), end: String::new(), tone: Tone::Plain, part: 0.0 };
        match part.answer {
            Answer::Out => return plain(NOT_TONIGHT),
            Answer::Asked if id == me => return plain("You haven't answered yet"),
            Answer::Asked => return plain("Hasn't answered yet"),
            Answer::In => {}
        }
        if part.whole {
            let gives = part.gives && e.getting().next().is_some();
            let needed = part.wait == Wait::Wifi && e.getting().next().is_some();
            let note = match (id == me, gives) {
                (true, _) if needed => format!("On this {here}, given on Wi-Fi"),
                (true, _) => format!("On this {here}"),
                (_, true) => "Giving it".into(),
                _ if needed => "Has it, waiting for Wi-Fi".into(),
                _ => "Has a copy".into(),
            };
            return Line { note, end: if id == me { "ready" } else { "has it" }.into(), tone: Tone::Good, part: 1.0 };
        }
        if size == 0 {
            return plain("Needs a copy");
        }
        let so_far = so_far(part.got, size);
        let share = part.got as f32 / size as f32;
        let why = match part.wait {
            Wait::Paused => ", paused",
            Wait::Wifi => ", waiting for Wi-Fi",
            Wait::Room => ", no room left",
            Wait::Giver => ", waiting",
            // A phone's row has no room for it.
            Wait::No if part.slow && here != "phone" => ", on the slow road",
            Wait::No => "",
        };
        let late = e.hour().is_some_and(|h| part.due > h);
        let end = match (part.due, late) {
            (0, _) => String::new(),
            (due, true) => format!("late, {}", clock(due)),
            (due, false) => format!("about {}", clock(due)),
        };
        // An app from before this says no speed.
        let speed = if part.due == 0 { String::new() } else { speed_text(part.rate as f64) };
        let end = if speed.is_empty() { end } else { format!("{end}\n{speed}") };
        Line { note: format!("{so_far}{why}"), end, tone: if late || part.wait == Wait::Room { Tone::Warn } else { Tone::Plain }, part: share }
    }

    /// Where a closed window goes, on this computer.
    fn stays() -> &'static str {
        if cfg!(windows) { "Lamma stays on the taskbar" } else { "Lamma stays in the Dock" }
    }

    /// The computer's few words beside the poster.
    pub fn whats_happening(e: &Evening, me: &str) -> String {
        let mine = e.part(me);
        let getting: Vec<String> = e.getting().filter(|p| p.id != me).map(|p| p.name.clone()).collect();
        let givers: Vec<String> = e.givers().filter(|p| p.id != me).map(|p| p.name.clone()).collect();
        if e.film.is_none() && !mine.whole {
            return "Nobody has a copy yet. As soon as one of you does, the others start getting it.".into();
        }
        if !mine.whole {
            return match mine.wait {
                Wait::Paused => "Your copy is paused.".into(),
                Wait::Giver => format!("Waiting for {}. The rest comes by itself.", if givers.is_empty() { "whoever has it".to_string() } else { names(&givers) }),
                _ if givers.is_empty() => "Nobody can give it right now. Your copy starts by itself when someone can.".into(),
                _ => format!("Your copy is coming from {}. You can close this window. {} and keeps going until it's here.", names(&givers), stays()),
            };
        }
        if mine.gives && !getting.is_empty() {
            let who = if getting.len() == 1 { format!("{} is", getting[0]) } else { format!("{} friends are", number(getting.len())) };
            return format!("{who} getting it from you. You can close this window. {} and keeps going until everyone has it.", stays());
        }
        let asked: Vec<String> = e.still_in().filter(|p| e.answer(&p.id) == Answer::Asked).map(|p| p.name.clone()).collect();
        match (e.everyone_has_it(), asked.is_empty()) {
            (true, _) => ready(e),
            (false, false) => format!("Waiting for {} to answer.", names(&asked)),
            (false, true) => format!("Waiting for {}.", names(&getting)),
        }
    }

    /// Under "Everyone has it".
    pub fn ready(e: &Evening) -> String {
        match e.plan.when {
            When::At(hour) if hour > chrono::Utc::now().timestamp() => format!("{}, tonight at {}. Lamma will call you all in.", e.title, clock(hour)),
            When::At(_) | When::NoTime => format!("{}, tonight. Start when you're all there.", e.title),
            When::Later => format!("{}, for another evening.", e.title),
        }
    }

    /// The early warning, for whoever set the evening: its title and what is under it.
    pub fn late(e: &Evening, me: &str) -> Option<(String, String)> {
        let late = e.late();
        let (last, due) = late.first()?;
        let who = late_names(e, me);
        let title = format!("{} won't have it by {}", names(&who), clock(e.hour()?));
        let why = if e.part(&last.id).slow { "Your homes can't connect directly, so it goes slowly." } else { "It's coming slowly." };
        Some((title, format!("{why} It should be there at about {}.", clock(*due))))
    }

    fn late_names(e: &Evening, me: &str) -> Vec<String> {
        e.late().iter().map(|(p, _)| if p.id == me { "You".to_string() } else { p.name.clone() }).collect()
    }

    /// The three ways out of being late: a title and a note each.
    pub fn leave_it(e: &Evening, me: &str) -> (String, String) {
        let who = late_names(e, me);
        let joins = match who.as_slice() {
            [one] if one != "You" => "joins when the copy is there",
            [_] => "join when the copy is there",
            _ => "join when their copies are there",
        };
        (format!("Leave it at {}", clock(e.hour().unwrap_or(0))), format!("{} {joins}", names(&who)))
    }

    pub fn move_it(to: i64) -> (String, String) {
        (format!("Move it to {}", clock(to)), "Everyone is told".into())
    }

    pub fn another_evening() -> (String, String) {
        (ANOTHER_EVENING.into(), "The copy keeps coming".into())
    }

    /// Someone said no: a title and what is under it.
    pub fn said_no(e: &Evening, who: &str) -> (String, String) {
        let name = e.person(who).map_or("A friend".to_string(), |p| p.name.clone());
        let rest = e.still_in().count();
        let others = match rest {
            0 | 1 => return (format!("{name} said not tonight"), "Nobody else is coming. Keep the film for another evening, or call it off.".into()),
            2 => "The other one is still in.".to_string(),
            n => format!("The other {} are still in.", number(n - 1).to_lowercase()),
        };
        (format!("{name} said not tonight"), format!("{others} Go on without {name}, or keep the film for another evening."))
    }

    /// Getting films from friends is locked, so an evening can't be held. `who`: the friend who
    /// set it, when it isn't ours.
    pub fn locked(title: &str, who: Option<&str>) -> String {
        match who {
            Some(who) => format!("{who} asked about {title} tonight. Tonight is coming soon, so your Lamma said not tonight."),
            None => format!("{title} is not set for tonight any more: Tonight is coming soon."),
        }
    }

    pub fn nobody_has(title: &str) -> (String, String) {
        (format!("Nobody has {title} yet"), "Add a copy from here, or wait: Lamma asks the others as soon as one of you has it.".into())
    }

    pub fn which_episode(title: &str) -> (String, String) {
        (format!("Which episode of {title}?"), "Choose its file here, and everyone gets that one.".into())
    }

    pub fn not_on_wifi(e: &Evening) -> String {
        format!("{} is {}. Lamma waits for Wi-Fi unless you say otherwise.", e.title, size_text(e.film.as_ref().map_or(0, |f| f.size)))
    }

    pub fn no_room(e: &Evening, free: Option<u64>) -> String {
        let size = size_text(e.film.as_ref().map_or(0, |f| f.size));
        match free {
            Some(free) => format!("The film needs {size} and there is {} free. Make some room, then press again.", size_text(free)),
            None => format!("The film needs {size}. Make some room, then press again."),
        }
    }

    /// Waiting for whoever has it: a title and what is under it.
    pub fn waiting(e: &Evening, giver: &str, me: &str) -> (String, String) {
        let size = e.film.as_ref().map_or(0, |f| f.size);
        (format!("Waiting for {giver}'s Lamma"), format!("It's asleep or closed. You have {}, and the rest comes by itself when it is back.", so_far(e.part(me).got, size)))
    }

    /// The call at the hour, or when the room opens.
    pub fn call(e: &Evening, from: &str, me: &str) -> String {
        match e.person(from) {
            Some(p) if from != me => format!("{} is asking you over", p.name),
            _ => "It's time".into(),
        }
    }

    /// The call as a notice that can still be pressed.
    pub fn call_later(e: &Evening) -> String {
        format!("{} is on tonight. Press to join", e.title)
    }

    pub fn here_now(title: &str) -> String {
        format!("{title} is here. You're ready for tonight.")
    }

    pub fn asked(people: &[String]) -> String {
        format!("Asking {}", names(people))
    }

    /// The phone's notification while a copy comes: a title and what is under it.
    pub fn notice(e: &Evening, me: &str) -> (String, String) {
        let line = line(e, me, me, "phone");
        let part = e.part(me);
        let end = match (part.due, speed_text(part.rate as f64)) {
            (0, _) => String::new(),
            (due, speed) if speed.is_empty() => format!(", here at about {}", clock(due)),
            (due, speed) => format!(" · {speed}, here at about {}", clock(due)),
        };
        (format!("Getting {}", e.title), format!("{}{end}", line.note))
    }

    /// The same while others get it from this phone.
    pub fn notice_giving(e: &Evening, me: &str) -> (String, String) {
        let who: Vec<String> = e.getting().filter(|p| p.id != me).map(|p| p.name.clone()).collect();
        (format!("Giving {}", e.title), format!("To {}, until they have it", names(&who)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use lamma_design::identity::{Badge, Character, Face, Identity};

    const NOW: i64 = 1_800_000_000;

    fn person(id: &str) -> Person {
        Person { id: id.into(), name: id.to_uppercase(), identity: Identity { character: Character::ALL[0], badge: Badge::ALL[0], face: Face::Happy } }
    }

    fn evening(when: When) -> Evening {
        let mut e = Evening { id: "e".into(), list: "l".into(), title: "The Long Ridge".into(), people: vec![person("a"), person("b"), person("c")], by: "a".into(), made: NOW, ..Default::default() };
        e.plan = Plan { at: NOW, when, ..Default::default() };
        e.film = Some(Film { at: NOW, fingerprint: "f-1".into(), name: "ridge.mkv".into(), size: 2_100_000_000 });
        e.parts.insert("a".into(), Part { at: NOW, answer: Answer::In, film: "f-1".into(), whole: true, gives: true, ..Default::default() });
        e
    }

    #[test]
    fn both_sides_end_up_with_the_same_evening() {
        let start = evening(When::At(NOW + 7200));
        let (mut a, mut b) = (Tonight { all: vec![start.clone()], ..Default::default() }, Tonight { all: vec![start], ..Default::default() });
        // At the same second one moves the hour and the other opens the room; b says yes.
        a.all[0].replan(NOW, |p| p.when = When::At(NOW + 9000));
        b.all[0].replan(NOW, |p| p.open = Some(("b".into(), NOW)));
        b.all[0].parts.insert("b".into(), Part { at: NOW, answer: Answer::In, ..Default::default() });
        let (from_a, from_b) = (unpack(&pack(&a.all)), unpack(&pack(&b.all)));
        assert!(a.receive("b", "a", NOW, |_| true, from_b.clone()));
        assert!(b.receive("a", "b", NOW, |_| true, from_a) || a.all[0].plan == b.all[0].plan);
        assert_eq!(a.all[0], b.all[0]);
        assert_eq!(a.all[0].answer("b"), Answer::In);
        assert!(!a.receive("b", "a", NOW, |_| true, from_b), "hearing it again changes nothing");
        // Nobody else can answer for us.
        let mut forged = a.all[0].clone();
        forged.parts.insert("a".into(), Part { at: NOW + 99, answer: Answer::Out, ..Default::default() });
        a.receive("b", "a", NOW, |_| true, vec![forged]);
        assert_eq!(a.all[0].answer("a"), Answer::In);
    }

    #[test]
    fn a_new_evening_only_comes_from_someone_in_it_on_a_list_we_share() {
        let e = evening(When::NoTime);
        let take = |from: &str, me: &str, shared: bool, e: &Evening| Tonight::default().receive(from, me, NOW, |_| shared, vec![e.clone()]);
        assert!(take("a", "b", true, &e));
        assert!(!take("a", "b", false, &e), "from a list we aren't on");
        assert!(!take("x", "b", true, &e), "from someone who isn't in it");
        assert!(!take("a", "x", true, &e), "we aren't in it");
        assert!(!take("a", "b", true, &Evening { made: NOW - 90_000, plan: Plan::default(), ..e.clone() }), "yesterday's");
        // A size nobody can have is dropped before anything is made to hold it.
        let mut broken = Tonight::default();
        broken.receive("a", "b", NOW, |_| true, vec![Evening { film: Some(Film { size: u64::MAX, ..e.film.clone().unwrap() }), ..e.clone() }]);
        assert_eq!(broken.all[0].film, None);
        // Called off here, a friend's older copy doesn't bring it back.
        let mut mine = Tonight { all: vec![e.clone()], ..Default::default() };
        mine.all[0].replan(NOW + 5, |p| p.over = true);
        assert!(!mine.receive("a", "b", NOW, |_| true, vec![e]) && !mine.all[0].live(NOW));
        assert!(mine.prune(NOW + 2 * 24 * 3600) && mine.all.is_empty());
    }

    /// What someone says about a third person counts only until that person says it themselves.
    #[test]
    fn everyone_speaks_for_themselves() {
        let start = evening(When::NoTime);
        let mut a = Tonight { all: vec![start.clone()], ..Default::default() };
        let says = |who: &str, at: i64, answer: Answer| {
            let mut e = start.clone();
            e.parts.insert(who.into(), Part { at, answer, ..Default::default() });
            e
        };
        assert!(a.receive("b", "a", NOW, |_| true, vec![says("c", NOW + 50, Answer::Out)]), "c is away: b's word will do");
        assert_eq!(a.all[0].answer("c"), Answer::Out);
        assert!(a.receive("c", "a", NOW, |_| true, vec![says("c", NOW + 9, Answer::In)]));
        assert_eq!(a.all[0].answer("c"), Answer::In, "c knows best");
        a.receive("b", "a", NOW, |_| true, vec![says("c", NOW + 60, Answer::Out)]);
        assert_eq!(a.all[0].answer("c"), Answer::In, "b no longer speaks for c");
        // Whoever said no gives nothing, whatever else their line says.
        a.all[0].parts.insert("c".into(), Part { at: NOW, answer: Answer::Out, film: "f-1".into(), whole: true, gives: true, ..Default::default() });
        assert_eq!(a.all[0].givers().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a"]);
    }

    /// Sizes and dates no evening has are not taken, for a new evening or for one we know.
    #[test]
    fn what_a_friend_sends_is_cut_to_an_evening() {
        let good = evening(When::At(NOW + 3600));
        let big = "x".repeat(100_000);
        let mut bad = vec![
            Evening { id: big.clone(), ..good.clone() },
            Evening { entry: big.clone(), ..good.clone() },
            Evening { made: NOW + 3 * 24 * 3600, ..good.clone() },
            Evening { people: vec![person("a"), person("b"), person("b")], ..good.clone() },
            Evening { people: vec![person("a"), person("b"), person(&big)], ..good.clone() },
        ];
        for plan in [
            Plan { when: When::At(i64::MAX - AFTER), ..good.plan.clone() },
            Plan { at: i64::MAX, ..good.plan.clone() },
            Plan { at: -5, ..good.plan.clone() },
            Plan { open: Some((big.clone(), NOW)), ..good.plan.clone() },
            Plan { open: Some(("b".into(), i64::MAX)), ..good.plan.clone() },
        ] {
            bad.push(Evening { plan, ..good.clone() });
        }
        for (n, e) in bad.into_iter().enumerate() {
            assert!(!Tonight::default().receive("b", "a", NOW, |_| true, vec![e.clone()]), "new, {n}");
            let mut known = Tonight { all: vec![good.clone()], ..Default::default() };
            assert!(!known.receive("b", "a", NOW, |_| true, vec![e]) && known.all[0] == good, "known, {n}");
        }
        // The rest is trimmed, and a whole house of evenings stays small.
        let mut long = Evening { title: big.clone(), year: big.clone(), poster: Some(big.clone()), backdrop: Some(big.clone()), ..good };
        long.people[1].name = big.clone();
        long.parts.insert("b".into(), Part { at: NOW, film: big.clone(), ..Default::default() });
        long.parts.insert("c".into(), Part { at: NOW, due: i64::MIN, ..Default::default() });
        long.parts.insert(big, Part::default());
        let mut a = Tonight::default();
        assert!(a.receive("b", "a", NOW, |_| true, vec![long]));
        assert!(pack(&a.all).len() < 4000 && a.all[0].part("c").due == 0);
        assert_eq!(stamp(i64::MAX, NOW), i64::MAX, "and no date runs over its end");
    }

    #[test]
    fn an_evening_from_a_newer_lamma_is_still_read() {
        let mut text: serde_json::Value = serde_json::from_str(&pack(&[evening(When::NoTime)])).unwrap();
        text[0]["bring"] = "popcorn".into();
        text[0].as_object_mut().unwrap().remove("minutes");
        text.as_array_mut().unwrap().push(serde_json::json!({ "plan": { "when": "Someday" } }));
        let read = unpack(&text.to_string());
        assert_eq!(read, vec![evening(When::NoTime)], "what it doesn't know is left out, and one it can't read costs nothing else");
        assert!(unpack("nonsense").is_empty());
    }

    #[test]
    fn everyone_is_called_once() {
        let mut e = evening(When::At(NOW + 3600));
        assert_eq!(e.called_at(NOW), None);
        assert_eq!(e.called_at(NOW + 3600), Some(NOW + 3600));
        // The first to come opens the room a moment later: that is the same call.
        e.replan(NOW + 3620, |p| p.open = Some(("b".into(), NOW + 3620)));
        assert_eq!(e.called_at(NOW + 3700), Some(NOW + 3600));
        // Opened before the hour, the hour itself doesn't call again.
        e.replan(NOW + 3621, |p| p.open = Some(("b".into(), NOW + 60)));
        assert_eq!((e.called_at(NOW + 61), e.called_at(NOW + 3600)), (Some(NOW + 60), Some(NOW + 60)));
        assert_eq!(e.called_at(NOW + 4 * 3600), None, "nobody is called in long after");
    }

    #[test]
    fn who_is_late_and_when_everyone_has_it() {
        let mut e = evening(When::At(NOW + 3600));
        assert!(!e.everyone_has_it());
        let coming = |got: u64, due: i64| Part { at: NOW, answer: Answer::In, film: "f-1".into(), got, due, ..Default::default() };
        e.parts.insert("b".into(), coming(1_100_000_000, NOW + 1800));
        e.parts.insert("c".into(), Part { slow: true, ..coming(200_000_000, NOW + 9000) });
        assert_eq!(e.late().iter().map(|(p, _)| p.id.as_str()).collect::<Vec<_>>(), ["c"]);
        assert!(after(NOW + 9000) >= NOW + 9000 + 300 && after(NOW + 9000) % 900 == 0);
        let line = words::line(&e, "c", "a", "computer");
        assert_eq!((line.note.as_str(), line.tone), ("0.2 of 2.1 GB, on the slow road", words::Tone::Warn));
        assert!(line.end.starts_with("late, ") && !line.end.contains('\n'), "no speed is known");
        e.parts.get_mut("b").unwrap().rate = 1_240_000;
        assert_eq!(words::line(&e, "b", "a", "computer").end, format!("about {}\n1.2 MB/s", words::clock(NOW + 1800)));
        assert_eq!(words::notice(&e, "b").1, format!("1.1 of 2.1 GB · 1.2 MB/s, here at about {}", words::clock(NOW + 1800)));
        assert!(words::whats_happening(&e, "a").starts_with("Two friends are getting it from you."));
        assert!(words::late(&e, "a").unwrap().0.starts_with("C won't have it by "));
        // c says no: only b still counts.
        e.parts.get_mut("c").unwrap().answer = Answer::Out;
        assert!(e.late().is_empty() && !e.everyone_has_it());
        e.parts.get_mut("b").unwrap().whole = true;
        assert!(e.everyone_has_it());
        e.plan.when = When::At(chrono::Utc::now().timestamp() + 600);
        assert!(words::ready(&e).ends_with("Lamma will call you all in."));
        e.plan.when = When::At(chrono::Utc::now().timestamp() - 60);
        assert!(words::ready(&e).ends_with("Start when you're all there."), "the call has been");
        assert_eq!(words::said_no(&e, "c").1, "The other one is still in. Go on without C, or keep the film for another evening.");
    }

    #[test]
    fn the_hours_offered() {
        let at = |h: u32, m: u32| chrono::Local.with_ymd_and_hms(2026, 12, 26, h, m, 0).unwrap();
        let offered = |h, m| hours(at(h, m)).map(words::clock);
        assert_eq!(offered(14, 5), ["20:00", "21:00", "22:00"]);
        assert_eq!(offered(19, 10), ["20:00", "21:00", "22:00"]);
        assert_eq!(offered(20, 45), ["22:00", "23:00", "00:00"], "a quarter of an hour is too soon");
        assert_eq!(offered(23, 40), ["01:00", "02:00", "03:00"]);
        assert!(hours(at(23, 40)).iter().all(|h| *h > at(23, 40).timestamp()));
    }
}
