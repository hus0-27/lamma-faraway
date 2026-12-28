//! Watch lists shared with friends: films and series someone suggested (often from a reel or
//! a screenshot), a vote from each person, and who already has a copy.
//!
//! Every member keeps the whole list. Lists travel between friends' apps directly (see
//! `knock`) and are merged so nothing is lost when two people change them at once: each
//! person's vote, the list's name and whether an entry was watched keep the newest change. An
//! entry that was removed stays removed: a film added back is a new entry.

use lamma_design::identity::Identity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Limits on what a friend can send, so a broken or hostile list can't swamp anyone.
const MAX_LISTS: usize = 40;
const MAX_ENTRIES: usize = 400;
const MAX_MEMBERS: usize = 24;
/// Of those lists, at most this many are shared with any one friend.
const MAX_WITH_ONE: usize = 12;
/// A list's, an entry's or a person's id is never longer than this (ours have 16 and 64 letters).
const MAX_ID: usize = 80;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vote {
    In,
    Drop,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub identity: Identity,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub series: bool,
    /// TMDB's id; 0 when typed by hand and not found.
    pub tmdb: u64,
    pub title: String,
    pub year: String,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub overview: String,
    #[serde(deserialize_with = "crate::saved::number")]
    pub rating: f32,
    pub genres: Vec<String>,
    /// Minutes for a film, seasons for a series.
    pub length: u32,
    /// YouTube id of the trailer.
    pub trailer: Option<String>,
    /// Where it came from: the reel's or post's link, or the words it was found by.
    pub source: Option<String>,
    pub added_by: String,
    pub added_at: i64,
    /// Each person's vote and when they gave it.
    pub votes: BTreeMap<String, (Vote, i64)>,
    /// When it was taken off the list (0: it's on it). That is for good: adding the film
    /// back makes a new entry, which every version of Lamma understands.
    pub removed_at: i64,
    /// When it was watched together (0: not yet). Below 0: it was marked "not watched" at
    /// that time, written with a minus, so that this too has a date to go by. Lamma 0.4.1
    /// and older read anything below 0 as 0. Set it with `set_watched`.
    pub watched_at: i64,
}

impl Entry {
    pub fn vote_of(&self, id: &str) -> Option<Vote> {
        self.votes.get(id).map(|v| v.0)
    }

    pub fn is_watched(&self) -> bool {
        self.watched_at > 0
    }

    /// Mark it watched or not, as of `now`; always later than what was said before, also
    /// within the same second.
    pub fn set_watched(&mut self, watched: bool, now: i64) {
        let at = now.max(self.watched_at.saturating_abs().saturating_add(1));
        self.watched_at = if watched { at } else { -at };
    }

    /// What a friend's copy says about it being watched: the newer word wins, and of two
    /// from the same second "not watched" does, so that every copy ends up the same.
    fn hear_watched(&mut self, theirs: i64) {
        let (mine, other) = (self.watched_at.unsigned_abs(), theirs.unsigned_abs());
        if other > mine || (other == mine && theirs < 0) {
            self.watched_at = theirs;
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WatchList {
    pub id: String,
    pub name: String,
    pub name_at: i64,
    pub members: Vec<Person>,
    /// People who left the list (they stop getting it).
    pub left: Vec<String>,
    pub entries: Vec<Entry>,
    /// Which entries each person has a copy of, and when they said so.
    pub has: BTreeMap<String, (Vec<String>, i64)>,
}

/// Where an entry stands for the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Everyone still in the list said "I'm in".
    Ready,
    /// Not everyone has voted, or votes differ.
    Voting,
    /// Everyone who voted dropped it.
    Dropped,
    Watched,
}

impl WatchList {
    pub fn new(id: String, name: &str, members: Vec<Person>, now: i64) -> Self {
        Self { id, name: name.chars().take(40).collect(), name_at: now, members, left: Vec::new(), entries: Vec::new(), has: BTreeMap::new() }
    }

    /// The people still in it.
    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.members.iter().filter(|p| !self.left.contains(&p.id))
    }

    pub fn includes(&self, id: &str) -> bool {
        self.people().any(|p| p.id == id)
    }

    /// Entries on the list, newest first.
    pub fn shown(&self) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self.entries.iter().filter(|e| e.removed_at == 0).collect();
        all.sort_by(|a, b| b.added_at.cmp(&a.added_at));
        all
    }

    pub fn standing(&self, entry: &Entry) -> Standing {
        if entry.is_watched() {
            return Standing::Watched;
        }
        let people: Vec<&Person> = self.people().collect();
        let votes: Vec<Option<Vote>> = people.iter().map(|p| entry.vote_of(&p.id)).collect();
        if !votes.is_empty() && votes.iter().all(|v| *v == Some(Vote::In)) {
            Standing::Ready
        } else if votes.iter().any(Option::is_some) && votes.iter().flatten().all(|v| *v == Vote::Drop) && votes.iter().all(Option::is_some) {
            Standing::Dropped
        } else {
            Standing::Voting
        }
    }

    /// Who has a copy of this entry.
    pub fn holders(&self, entry: &str) -> Vec<&Person> {
        self.people().filter(|p| self.has.get(&p.id).is_some_and(|(ids, _)| ids.iter().any(|e| e == entry))).collect()
    }

    /// Fold a friend's copy of the same list into this one. Nothing is lost: every entry
    /// either side knows stays, what was removed stays removed, and for each vote, the name
    /// and "watched" or "not watched", the newer wins.
    pub fn merge(&mut self, other: &WatchList) {
        if other.id != self.id {
            return;
        }
        if other.name_at > self.name_at {
            self.name = other.name.chars().take(40).collect();
            self.name_at = other.name_at;
        }
        for person in &other.members {
            let room = self.members.len() < MAX_MEMBERS;
            match self.members.iter_mut().find(|p| p.id == person.id) {
                Some(known) => {
                    // Names and faces change; take theirs for themselves only if it's theirs.
                    if known.name.is_empty() {
                        *known = person.clone();
                    }
                }
                None if room => self.members.push(person.clone()),
                None => {}
            }
        }
        // Only the list's own people vote, hold a copy or leave.
        let members = &self.members;
        let member = |id: &str| members.iter().any(|p| p.id == id);
        for gone in &other.left {
            if !self.left.contains(gone) && member(gone) {
                self.left.push(gone.clone());
            }
        }
        for theirs in &other.entries {
            let room = self.entries.len() < MAX_ENTRIES;
            match self.entries.iter_mut().find(|e| e.id == theirs.id) {
                Some(mine) => {
                    for (who, vote) in &theirs.votes {
                        if member(who) && mine.votes.get(who).is_none_or(|v| v.1 < vote.1) {
                            mine.votes.insert(who.clone(), *vote);
                        }
                    }
                    mine.removed_at = mine.removed_at.max(theirs.removed_at);
                    mine.hear_watched(theirs.watched_at);
                    // Details filled in later (a trailer found) travel too.
                    if mine.trailer.is_none() {
                        mine.trailer.clone_from(&theirs.trailer);
                    }
                    if mine.length == 0 {
                        mine.length = theirs.length;
                    }
                    if mine.genres.is_empty() {
                        mine.genres.clone_from(&theirs.genres);
                    }
                    if mine.backdrop.is_none() {
                        mine.backdrop.clone_from(&theirs.backdrop);
                    }
                }
                None if room => {
                    let mut new = theirs.clone();
                    clean(&mut new);
                    new.votes.retain(|who, _| member(who));
                    self.entries.push(new);
                }
                None => {}
            }
        }
        for (who, (ids, at)) in &other.has {
            if member(who) && self.has.get(who).is_none_or(|(_, mine)| mine < at) {
                self.has.insert(who.clone(), (ids.iter().take(MAX_ENTRIES).cloned().collect(), *at));
            }
        }
    }

    /// What `from` says about themselves in their own copy is taken as they say it,
    /// whatever anyone said about them before: their votes, the copies they hold, and
    /// that they are still on the list.
    fn takes_their_word(&mut self, theirs: &WatchList, from: &str) {
        if !self.members.iter().any(|p| p.id == from) {
            return;
        }
        for entry in &theirs.entries {
            if let (Some(vote), Some(mine)) = (entry.votes.get(from), self.entries.iter_mut().find(|e| e.id == entry.id)) {
                mine.votes.insert(from.to_string(), *vote);
            }
        }
        if let Some(has) = theirs.has.get(from) {
            self.has.insert(from.to_string(), has.clone());
        }
        if !theirs.left.iter().any(|id| id == from) {
            self.left.retain(|id| id != from);
        }
    }
}

fn an_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID
}

fn cut(text: &mut String, most: usize) {
    if text.chars().count() > most {
        *text = text.chars().take(most).collect();
    }
}

/// Whether this is a web address to hand a browser: http or https, then a site's name (not
/// a number on the home network, not this computer), and nothing a person would not see.
pub fn is_web_address(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    };
    let last = name.rsplit('.').next().unwrap_or_default();
    name.contains('.')
        && name.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && last.chars().any(|c| c.is_ascii_alphabetic())
        && !text.chars().any(|c| c.is_whitespace() || unseen(c))
}

/// Marks that change how a line reads without showing themselves: control characters,
/// switches of writing direction, joins and spaces of no width.
fn unseen(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{061C}')
}

/// A friend's copy of a list as it arrived, cut to what a list can honestly hold: ids and
/// names of a sensible length, only so many people and entries, votes only by its own
/// people, and no date later than now. `None` when it has no id to go by.
fn tidied(mut list: WatchList, now: i64) -> Option<WatchList> {
    if !an_id(&list.id) {
        return None;
    }
    let then = |at: i64| at.clamp(0, now.max(0));
    cut(&mut list.name, 40);
    list.name_at = then(list.name_at);
    let mut seen = std::collections::HashSet::new();
    list.members.retain(|p| an_id(&p.id) && seen.insert(p.id.clone()));
    list.members.truncate(MAX_MEMBERS);
    for person in &mut list.members {
        cut(&mut person.name, 40);
    }
    let WatchList { members, left, entries, has, .. } = &mut list;
    let member = |id: &str| members.iter().any(|p| p.id == id);
    let mut seen = std::collections::HashSet::new();
    left.retain(|id| member(id) && seen.insert(id.clone()));
    entries.retain(|e| an_id(&e.id));
    entries.truncate(MAX_ENTRIES);
    for e in entries.iter_mut() {
        clean(e);
        (e.added_at, e.removed_at) = (then(e.added_at), then(e.removed_at));
        // Below 0 is a date too: when it was marked "not watched".
        e.watched_at = e.watched_at.clamp(-now.max(0), now.max(0));
        e.votes = std::mem::take(&mut e.votes).into_iter().filter(|(who, _)| member(who)).map(|(who, (vote, at))| (who, (vote, then(at)))).collect();
    }
    *has = std::mem::take(has)
        .into_iter()
        .filter(|(who, _)| member(who))
        .map(|(who, (ids, at))| (who, (ids.into_iter().filter(|id| an_id(id)).take(MAX_ENTRIES).collect(), then(at))))
        .collect();
    Some(list)
}

/// Trim whatever a friend's app sent to sensible sizes.
fn clean(e: &mut Entry) {
    cut(&mut e.title, 200);
    cut(&mut e.overview, 1200);
    // Stars are a number from 0 to 10; anything else (not a number at all, say) is no stars.
    if !(0.0..=10.0).contains(&e.rating) {
        e.rating = 0.0;
    }
    cut(&mut e.year, 8);
    cut(&mut e.added_by, MAX_ID);
    e.genres.truncate(4);
    for genre in &mut e.genres {
        cut(genre, 40);
    }
    // Pictures are TMDB's short paths, and a trailer is YouTube's short name for it.
    e.poster = e.poster.take().filter(|path| path.len() <= 120);
    e.backdrop = e.backdrop.take().filter(|path| path.len() <= 120);
    e.trailer = e.trailer.take().filter(|key| !key.is_empty() && key.len() <= 20 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    // Where it came from is words, or a web address that really is one: the screens offer
    // to open whatever begins with "http".
    e.source = e.source.take().and_then(|mut source| {
        cut(&mut source, 600);
        (!source.starts_with("http") || is_web_address(&source)).then_some(source)
    });
    while e.votes.len() > MAX_MEMBERS {
        e.votes.pop_last();
    }
}

/// All the lists, kept in the profile folder.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Lists {
    pub all: Vec<WatchList>,
}

impl Lists {
    pub fn load(folder: &Path) -> Self {
        crate::saved::read(&folder.join("watch-lists.json"))
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        crate::saved::write(&folder.join("watch-lists.json"), self)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut WatchList> {
        self.all.iter_mut().find(|l| l.id == id)
    }

    /// The lists to send a friend: the ones they're in (and the people who left, so they
    /// learn it).
    pub fn for_friend(&self, friend: &str) -> Vec<WatchList> {
        self.all.iter().filter(|l| l.members.iter().any(|p| p.id == friend)).cloned().collect()
    }

    /// Take in lists from `from`: only lists they belong to, and only if `me` is in them.
    /// Returns true when something changed.
    ///
    /// Each copy is first cut to what a list can honestly hold, with no date later than
    /// `now` (see `tidied`). In a list that is already here, nobody but me speaks for me:
    /// my votes, the copies I hold and whether I left are mine to say. What `from` says
    /// about themselves is taken as they say it. For everything else the newest wins.
    pub fn receive(&mut self, from: &str, me: &str, theirs: Vec<WatchList>, now: i64) -> bool {
        let before = self.all.clone();
        for list in theirs.into_iter().take(MAX_LISTS) {
            let Some(mut list) = tidied(list, now) else { continue };
            if from == me || !list.members.iter().any(|p| p.id == from) || !list.members.iter().any(|p| p.id == me) {
                continue;
            }
            let room = self.all.len() < MAX_LISTS && self.all.iter().filter(|l| l.members.iter().any(|p| p.id == from)).count() < MAX_WITH_ONE;
            match self.all.iter_mut().find(|l| l.id == list.id) {
                Some(mine) => {
                    list.left.retain(|id| id != me);
                    list.has.remove(me);
                    for entry in &mut list.entries {
                        entry.votes.remove(me);
                    }
                    mine.merge(&list);
                    mine.takes_their_word(&list, from);
                }
                None if room && !list.left.contains(&me.to_string()) => {
                    let mut fresh = WatchList::new(list.id.clone(), &list.name, Vec::new(), 0);
                    fresh.merge(&list);
                    self.all.push(fresh);
                }
                None => {}
            }
        }
        self.all != before
    }
}

/// What someone pasted or shared, as something to look up.
#[derive(Clone, Debug, PartialEq)]
pub enum Clue {
    /// An IMDb id (tt1234567).
    Imdb(String),
    /// A TMDB film or series id.
    Tmdb { series: bool, id: u64 },
    /// A page to read a title from (a reel, a video, an article).
    Link(String),
    /// Words that may name the film.
    Words(Vec<String>),
}

/// Read what was pasted: a known film site's link, another link, or words.
pub fn clue(text: &str) -> Clue {
    let text = text.trim();
    if let Some(start) = text.find("/title/tt").filter(|_| text.contains("imdb.")) {
        let id: String = text[start + 7..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if id.len() >= 9 && id[2..].chars().all(|c| c.is_ascii_digit()) {
            return Clue::Imdb(id);
        }
    }
    if text.contains("themoviedb.org/") {
        for (marker, series) in [("/movie/", false), ("/tv/", true)] {
            if let Some(rest) = text.split(marker).nth(1) {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(id) = digits.parse() {
                    return Clue::Tmdb { series, id };
                }
            }
        }
    }
    if let Some(rest) = text.split("letterboxd.com/film/").nth(1) {
        let slug = rest.split('/').next().unwrap_or("");
        return Clue::Words(vec![slug.replace('-', " ")]);
    }
    if text.starts_with("http://") || text.starts_with("https://") {
        return Clue::Link(text.split_whitespace().next().unwrap_or(text).to_string());
    }
    Clue::Words(guesses(text))
}

/// Words that probably aren't part of a title, as they appear around film suggestions.
const FILLER: &[&str] = &[
    "movie", "movies", "film", "films", "series", "show", "tv", "netflix", "prime", "hbo", "disney", "trailer", "official", "teaser", "clip", "scene",
    "recommendation", "recommendations", "recommend", "must", "watch", "watching", "you", "your", "need", "this", "that", "best", "top", "part", "full",
    "hd", "4k", "the end", "fyp", "foryou", "foryoupage", "viral", "edit", "movieclips", "explained", "review", "reaction", "شاهد", "فيلم", "مسلسل",
];

/// Small words a title may hold between its capitalised ones ("The Lord of the Rings").
const JOINING: &[&str] = &["of", "the", "a", "an", "and", "in", "on", "to", "for", "with", "at", "from", "de", "la", "le", "du", "des", "et", "el", "&", "vs"];

/// The capitalised words at the end of `before`, read backwards until an ordinary word, a
/// filler word or a comma: "you HAVE to watch Interstellar" gives "Interstellar".
fn title_run(before: &str) -> Option<String> {
    let mut run: Vec<&str> = Vec::new();
    for word in before.split_whitespace().rev() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        let capital = word.chars().find(|c| c.is_alphanumeric()).is_some_and(|c| c.is_uppercase() || c.is_numeric());
        let joining = JOINING.contains(&bare.as_str());
        if (!run.is_empty() && word.ends_with(',')) || FILLER.contains(&bare.as_str()) || !(capital || joining) {
            break;
        }
        run.push(word);
    }
    // A title doesn't start with a small joining word left over from the sentence.
    while run.last().is_some_and(|w| w.chars().next().is_some_and(char::is_lowercase)) {
        run.pop();
    }
    run.reverse();
    (!run.is_empty() && run.len() < before.split_whitespace().count()).then(|| run.join(" "))
}

/// Guesses at the title inside a caption or a message, best first: quoted words,
/// "Title (2019)", then the caption with tags, emoji and filler words taken out.
pub fn guesses(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        let s = s.trim().trim_matches(|c: char| !c.is_alphanumeric() && c != ')' && c != '\'').trim();
        if s.chars().count() >= 2 && !out.iter().any(|o| o.eq_ignore_ascii_case(s)) {
            out.push(s.chars().take(80).collect());
        }
    };
    // Quoted: "Title", “Title”, «Title».
    for (open, close) in [('"', '"'), ('“', '”'), ('«', '»'), ('\'', '\'')] {
        let mut rest = text;
        while let Some(a) = rest.find(open) {
            let after = &rest[a + open.len_utf8()..];
            let Some(b) = after.find(close) else { break };
            add(&after[..b]);
            rest = &after[b + close.len_utf8()..];
        }
    }
    // Title (2019)
    for (i, _) in text.match_indices('(') {
        let year: String = text[i + 1..].chars().take(4).collect();
        if year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()) && text[i + 1..].chars().nth(4) == Some(')') {
            let before = &text[..i];
            let start = before.rfind(['\n', '.', '!', '?', ':', '|', '-', '#']).map_or(0, |p| p + 1);
            // "you HAVE to watch Interstellar (2014)": the title is the run of capitalised
            // words that ends at the year, so that goes first.
            if let Some(run) = title_run(&before[start..]) {
                add(&run);
            }
            add(&before[start..]);
        }
    }
    // Each line and sentence, cleaned of tags, mentions, links, emoji and filler.
    for part in text.split(['\n', '.', '!', '?', '|', '·', '•']) {
        let words: Vec<&str> = part
            .split_whitespace()
            .filter(|w| !w.starts_with('#') && !w.starts_with('@') && !w.starts_with("http"))
            .filter(|w| w.chars().any(char::is_alphanumeric))
            .filter(|w| !FILLER.contains(&w.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).as_ref()))
            .collect();
        if !words.is_empty() && words.len() <= 8 {
            add(&words.join(" "));
        }
    }
    // Hashtags last: #inception, #breakingbad.
    for tag in text.split_whitespace().filter_map(|w| w.strip_prefix('#')) {
        let tag: String = tag.chars().take_while(|c| c.is_alphanumeric()).collect();
        if !FILLER.contains(&tag.to_lowercase().as_str()) {
            add(&tag);
        }
    }
    out.truncate(5);
    out
}

/// The address to ask for a link that was pasted or shared: a real website's (see
/// `is_web_address`), and always over https, so a link can never make Lamma call on a
/// device at home or ask for anything in the clear. An older "http://" link is asked over https.
pub fn link_to_read(url: &str) -> Option<String> {
    let url = url.trim();
    let url = url.strip_prefix("http://").map_or_else(|| url.to_string(), |rest| format!("https://{rest}"));
    (url.starts_with("https://") && is_web_address(&url)).then_some(url)
}

/// Read the words a link carries: a TikTok or YouTube video's caption through their public
/// embed service, or any page's title. Never sends anything about the person.
pub fn read_link(url: &str) -> Result<String, String> {
    let Some(url) = link_to_read(url) else { return Err("Couldn't open that link. Type the film's name instead.".to_string()) };
    let url = url.as_str();
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).redirects(5).https_only(true).build();
    let oembed = if url.contains("tiktok.com") {
        Some("https://www.tiktok.com/oembed")
    } else if url.contains("youtube.com") || url.contains("youtu.be") {
        Some("https://www.youtube.com/oembed")
    } else {
        None
    };
    if let Some(service) = oembed {
        if let Ok(reply) = agent.get(service).query("url", url).query("format", "json").call() {
            if let Ok(json) = reply.into_json::<serde_json::Value>() {
                let title = json["title"].as_str().unwrap_or_default();
                if !title.is_empty() {
                    return Ok(title.to_string());
                }
            }
        }
    }
    // Any other page (or the embed service said nothing): its title and description.
    let page = agent.get(url).set("User-Agent", "Mozilla/5.0 (Lamma)").call().map_err(|_| "Couldn't open that link. Type the film's name instead.".to_string())?;
    let mut body = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(page.into_reader(), 512 * 1024), &mut body).ok();
    let meta = |name: &str| -> Option<String> {
        let at = body.find(&format!("property=\"{name}\"")).or_else(|| body.find(&format!("name=\"{name}\"")))?;
        let tag_start = body[..at].rfind('<')?;
        let tag_end = at + body[at..].find('>')?;
        let tag = &body[tag_start..tag_end];
        let c = tag.find("content=\"")? + 9;
        Some(html_text(&tag[c..c + tag[c..].find('"')?]))
    };
    let title = meta("og:title").or_else(|| {
        let a = body.find("<title")?;
        let a = a + body[a..].find('>')? + 1;
        Some(html_text(&body[a..a + body[a..].find("</title>")?]))
    });
    let description = meta("og:description").unwrap_or_default();
    match title {
        Some(t) if !t.trim().is_empty() => Ok(format!("{t}\n{description}")),
        _ if !description.is_empty() => Ok(description),
        _ => Err("That link doesn't say which film it is. Type the name instead.".into()),
    }
}

fn html_text(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_before_its_year_comes_first() {
        assert_eq!(guesses("you HAVE to watch Interstellar (2014) #movies #scifi")[0], "Interstellar");
        assert_eq!(guesses("ok i finally saw The Lord of the Rings (2001)")[0], "The Lord of the Rings");
        assert_eq!(guesses("MUST WATCH: Past Lives (2023)")[0], "Past Lives");
        assert_eq!(guesses("interstellar (2014)")[0], "interstellar");
    }

    fn person(id: &str) -> Person {
        Person { id: id.into(), name: id.into(), identity: Identity::default() }
    }

    /// The time the tests take place at.
    const NOW: i64 = 1_800_000_000;

    fn entry(id: &str, at: i64) -> Entry {
        Entry {
            id: id.into(),
            series: false,
            tmdb: 1,
            title: format!("Film {id}"),
            year: "2020".into(),
            poster: None,
            backdrop: None,
            overview: String::new(),
            rating: 7.0,
            genres: vec![],
            length: 0,
            trailer: None,
            source: None,
            added_by: "a".into(),
            added_at: at,
            votes: BTreeMap::new(),
            removed_at: 0,
            watched_at: 0,
        }
    }

    #[test]
    fn two_copies_merge_without_losing_anything() {
        let mut mine = WatchList::new("L".into(), "Us", vec![person("a"), person("b")], 1);
        let mut theirs = mine.clone();
        mine.entries.push(entry("x", 10));
        theirs.entries.push(entry("y", 11));
        mine.entries[0].votes.insert("a".into(), (Vote::In, 20));
        let mut x = entry("x", 10);
        x.votes.insert("a".into(), (Vote::Drop, 15));
        x.votes.insert("b".into(), (Vote::In, 16));
        theirs.entries.push(x);
        theirs.name = "Us two".into();
        theirs.name_at = 5;
        mine.merge(&theirs);
        assert_eq!(mine.entries.len(), 2);
        let x = mine.entries.iter().find(|e| e.id == "x").unwrap();
        assert_eq!(x.vote_of("a"), Some(Vote::In), "the newer vote wins");
        assert_eq!(x.vote_of("b"), Some(Vote::In));
        assert_eq!(mine.name, "Us two");
        assert_eq!(mine.standing(x), Standing::Ready);
        // And the other way round gives the same.
        theirs.merge(&mine);
        let y = theirs.entries.iter().find(|e| e.id == "x").unwrap();
        assert_eq!(y.vote_of("a"), Some(Vote::In));
    }

    /// "Watched" and "not watched" have a date each, and whichever copy is joined into which,
    /// the later word is what both end up with. No date (0) never wins over one.
    #[test]
    fn the_later_word_on_watched_wins_both_ways() {
        let list = |watched_at| {
            let mut list = WatchList::new("L".into(), "Us", vec![person("a"), person("b")], 1);
            list.entries.push(Entry { watched_at, ..entry("x", 10) });
            list
        };
        for (one, other, end) in [(20, -30, -30), (-20, 30, 30), (20, 0, 20), (-20, 0, -20), (20, -20, -20), (20, 30, 30), (-20, -30, -30), (0, 0, 0)] {
            for (mine, theirs) in [(one, other), (other, one)] {
                let mut joined = list(mine);
                joined.merge(&list(theirs));
                assert_eq!(joined.entries[0].watched_at, end, "{theirs} joined into {mine}");
            }
        }
        // Each press is later than the one before, even within a second or with a clock set back.
        let mut x = entry("x", 10);
        for (watched, now, at) in [(true, 50, 50), (false, 50, -51), (true, 40, 52), (false, 60, -60)] {
            x.set_watched(watched, now);
            assert_eq!((x.watched_at, x.is_watched()), (at, watched));
        }
    }

    #[test]
    fn lists_only_come_from_their_members() {
        let mut lists = Lists::default();
        let list = WatchList::new("L".into(), "Us", vec![person("a"), person("me")], 1);
        assert!(!lists.receive("stranger", "me", vec![list.clone()], NOW));
        assert!(lists.receive("a", "me", vec![list.clone()], NOW));
        assert_eq!(lists.all.len(), 1);
        let other = WatchList::new("M".into(), "Not mine", vec![person("a"), person("b")], 1);
        assert!(!lists.receive("a", "me", vec![other], NOW));
    }

    /// A friend's copy of a list is taken in as it comes. Whatever is in it, the lists
    /// kept on this computer are still there the next time Lamma opens.
    #[test]
    fn the_lists_are_still_there_after_an_odd_copy_arrives() {
        let folder = std::env::temp_dir().join(format!("lamma-lists-odd-{}", std::process::id()));
        let mut lists = Lists::default();
        let mut list = WatchList::new("L".into(), "Us", vec![person("a"), person("me")], 1);
        list.entries.push(entry("x", 10));
        lists.all.push(list.clone());
        lists.save(&folder).unwrap();

        let mut theirs = list.clone();
        for (id, stars) in [("y", f32::NAN), ("z", f32::INFINITY), ("w", -3.0), ("v", 11.0)] {
            let mut odd = entry(id, 11);
            odd.rating = stars;
            theirs.entries.push(odd);
        }
        lists.receive("a", "me", vec![theirs], NOW);
        lists.save(&folder).unwrap();
        let back = Lists::load(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(back.all.len(), 1, "every watch list was gone after a restart");
        assert_eq!(back.all[0].entries.iter().map(|e| (e.id.as_str(), e.rating)).collect::<Vec<_>>(), [("x", 7.0), ("y", 0.0), ("z", 0.0), ("w", 0.0), ("v", 0.0)]);
        assert_eq!(back, lists);
    }

    /// Lists hurt by an earlier version (stars written as `null`) are read again, and a
    /// friend's app still reads ours exactly as before.
    #[test]
    fn lists_hurt_before_are_read_again() {
        let folder = std::env::temp_dir().join(format!("lamma-lists-hurt-{}", std::process::id()));
        let mut list = WatchList::new("L".into(), "Us", vec![person("a"), person("me")], 1);
        list.entries.push(entry("x", 10));
        let mut odd = entry("y", 11);
        odd.rating = f32::NAN;
        list.entries.push(odd);
        // Written the way an earlier version wrote it, odd stars and all.
        Lists { all: vec![list.clone()] }.save(&folder).unwrap();
        assert!(std::fs::read_to_string(folder.join("watch-lists.json")).unwrap().contains("\"rating\": null"));
        let back = Lists::load(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(back.all[0].entries.iter().map(|e| (e.id.as_str(), e.rating)).collect::<Vec<_>>(), [("x", 7.0), ("y", 0.0)]);

        // Between apps: the bytes are what they always were.
        list.entries[1].rating = 6.5;
        let bytes = postcard::to_stdvec(&list).unwrap();
        assert_eq!(postcard::from_bytes::<WatchList>(&bytes).unwrap(), list);
    }

    /// Votes, removals and a list's name carry the time they were made, and the newest
    /// wins. A time far in the future, written by someone else's app, is taken as "now":
    /// it settles nothing for good.
    #[test]
    fn a_time_from_the_future_does_not_win_for_ever() {
        let mut mine = WatchList::new("L".into(), "Us", vec![person("a"), person("b"), person("me")], 1);
        mine.entries.push(entry("x", 10));
        mine.entries.push(entry("y", 11));
        let mut theirs = mine.clone();
        theirs.name = "Mine now".into();
        theirs.name_at = i64::MAX;
        theirs.entries[0].votes.insert("b".into(), (Vote::Drop, i64::MAX));
        theirs.entries[1].removed_at = i64::MAX;
        theirs.entries[1].watched_at = i64::MIN;
        theirs.has.insert("b".into(), (vec!["x".into()], i64::MAX));
        let mut lists = Lists { all: vec![mine] };
        assert!(lists.receive("a", "me", vec![theirs], NOW));
        let list = &lists.all[0];
        assert_eq!((list.name.as_str(), list.name_at), ("Mine now", NOW));
        assert_eq!(list.entries[0].votes["b"], (Vote::Drop, NOW));
        assert_eq!((list.entries[1].removed_at, list.entries[1].watched_at), (NOW, -NOW));
        assert_eq!(list.has["b"].1, NOW);

        // A minute later the name is changed here, and b's vote reaches us by way of a: both
        // are newer than "now" was, so both win.
        lists.all[0].name = "Us again".into();
        lists.all[0].name_at = NOW + 60;
        let mut later = lists.all[0].clone();
        later.entries[0].votes.insert("b".into(), (Vote::In, NOW + 30));
        later.entries[1].set_watched(true, NOW + 30);
        lists.receive("a", "me", vec![later], NOW + 60);
        assert!(lists.all[0].entries[1].is_watched(), "\"not watched\" dated in the far future could not be changed any more");
        assert_eq!(lists.all[0].name, "Us again");
        assert_eq!(lists.all[0].entries[0].vote_of("b"), Some(Vote::In), "a vote dated in the far future could not be changed any more");
    }

    /// On my own computer nobody else votes for me, holds copies for me or makes me leave.
    /// And what a friend says about themselves, straight from their own app, is what counts
    /// for them, whatever someone else said in their name.
    #[test]
    fn everyone_speaks_for_themselves() {
        let mut mine = WatchList::new("L".into(), "Us", vec![person("a"), person("b"), person("me")], 1);
        mine.entries.push(entry("x", 10));
        mine.entries.push(entry("y", 11));
        mine.entries[0].votes.insert("me".into(), (Vote::In, 20));
        mine.has.insert("me".into(), (vec!["x".into()], 20));
        let mut lists = Lists { all: vec![mine.clone()] };

        // a's copy says things in my name and in b's.
        let mut from_a = mine.clone();
        from_a.entries[0].votes.insert("me".into(), (Vote::Drop, NOW));
        from_a.entries[1].votes.insert("me".into(), (Vote::Drop, NOW));
        from_a.has.insert("me".into(), (vec![], NOW));
        from_a.left.push("me".into());
        from_a.entries[0].votes.insert("b".into(), (Vote::Drop, NOW));
        from_a.left.push("b".into());
        from_a.left.push("nobody on the list".into());
        lists.receive("a", "me", vec![from_a], NOW);
        let list = &lists.all[0];
        assert_eq!(list.entries[0].vote_of("me"), Some(Vote::In), "someone else changed my vote");
        assert_eq!(list.entries[1].vote_of("me"), None, "someone else voted for me");
        assert_eq!(list.has["me"].0, ["x"], "someone else said which films I have");
        assert!(list.includes("me"), "someone else made me leave the list");
        assert_eq!((list.entries[0].vote_of("b"), list.includes("b")), (Some(Vote::Drop), false), "what a says about b counts until b says otherwise");
        assert_eq!(list.left, ["b"]);

        // b's own copy, from b: an older vote than the one a wrote, and b has not left.
        let mut from_b = mine.clone();
        from_b.entries[0].votes.insert("b".into(), (Vote::In, 30));
        from_b.has.insert("b".into(), (vec!["y".into()], 30));
        lists.receive("b", "me", vec![from_b], NOW + 5);
        let list = &lists.all[0];
        assert_eq!(list.entries[0].votes["b"], (Vote::In, 30), "b's own word about b's vote did not count");
        assert!(list.includes("b"), "b was still off the list after b's own app said otherwise");
        assert_eq!(list.has["b"].0, ["y"]);
        assert_eq!(list.entries[0].vote_of("me"), Some(Vote::In));

        // When b does leave, b's own word is taken too.
        let mut from_b = lists.all[0].clone();
        from_b.left.push("b".into());
        lists.receive("b", "me", vec![from_b], NOW + 6);
        assert!(!lists.all[0].includes("b"));
    }

    /// Whatever a copy holds, what is kept of it has a size: ids and names of a sensible
    /// length, votes only by the list's own people, pictures and trailers that are what
    /// they say, and a source that is words or a real web address.
    #[test]
    fn a_copy_is_cut_to_what_a_list_can_hold() {
        let mine = WatchList::new("L".into(), "Us", vec![person("a"), person("me")], 1);
        let mut lists = Lists { all: vec![mine.clone()] };
        let long = "x".repeat(100_000);
        let mut theirs = mine.clone();
        theirs.name = long.clone();
        theirs.name_at = 5;
        theirs.members.push(person(&long));
        theirs.members[0].name = long.clone();
        theirs.left.push(long.clone());
        theirs.entries.push(entry(&long, 10));
        let mut odd = entry("odd", 11);
        (odd.poster, odd.backdrop, odd.trailer) = (Some(long.clone()), Some(long.clone()), Some("dQw4w9WgXcQ&list=x".into()));
        (odd.added_by, odd.genres) = (long.clone(), vec![long.clone(); 9]);
        odd.source = Some("http-or-so it says".into());
        for n in 0..500 {
            odd.votes.insert(format!("voter-{n}-{long}"), (Vote::In, 5));
        }
        odd.votes.insert("a".into(), (Vote::In, 5));
        theirs.entries.push(odd);
        let mut fine = entry("fine", 12);
        (fine.poster, fine.trailer, fine.source) = (Some("/kqjL17yufvn9OVLyXYpvtyrFfak.jpg".into()), Some("dQw4w9WgXcQ".into()), Some("https://www.tiktok.com/@someone/video/1".into()));
        theirs.entries.push(fine.clone());
        for n in 0..300 {
            theirs.has.insert(format!("holder-{n}"), (vec![long.clone()], 5));
        }
        theirs.has.insert("a".into(), (vec!["fine".into(), long.clone()], 5));
        assert!(lists.receive("a", "me", vec![theirs], NOW));

        let list = &lists.all[0];
        assert_eq!(list.name.chars().count(), 40);
        assert_eq!(list.members.len(), 2);
        assert!(list.left.is_empty());
        assert_eq!(list.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["odd", "fine"]);
        let odd = &list.entries[0];
        assert_eq!((odd.poster.as_ref(), odd.backdrop.as_ref(), odd.trailer.as_ref(), odd.source.as_ref()), (None, None, None, None));
        assert_eq!((odd.added_by.len(), odd.genres.len(), odd.genres[0].len()), (MAX_ID, 4, 40));
        assert_eq!(odd.votes.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(list.entries[1], fine);
        assert_eq!(list.has.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(list.has["a"].0, ["fine"]);
        let kept = serde_json::to_string(&lists).unwrap().len();
        assert!(kept < 4000, "{kept} bytes were kept of a copy that says very little");
    }

    /// One friend shares a dozen lists with you at most, so their app cannot use up all
    /// the room there is for lists.
    #[test]
    fn one_friend_brings_only_so_many_lists() {
        let mut lists = Lists::default();
        let copies: Vec<WatchList> = (0..30).map(|n| WatchList::new(format!("list-{n}"), "More", vec![person("a"), person("me")], 1)).collect();
        lists.receive("a", "me", copies, NOW);
        assert_eq!(lists.all.len(), MAX_WITH_ONE);
        // Another friend's list still finds room, and a known list is still kept up to date.
        let other = WatchList::new("theirs".into(), "Film club", vec![person("b"), person("me")], 1);
        let mut known = lists.all[0].clone();
        known.entries.push(entry("x", 10));
        assert!(lists.receive("b", "me", vec![other], NOW));
        assert!(lists.receive("a", "me", vec![known], NOW));
        assert_eq!((lists.all.len(), lists.all[0].entries.len()), (MAX_WITH_ONE + 1, 1));
    }

    /// A link that was shared or pasted is read only from a real website, over https. One
    /// that names this computer or a device at home is not visited at all.
    #[test]
    fn a_shared_link_is_only_read_from_a_real_website() {
        assert_eq!(link_to_read(" https://boxd.it/29Zk "), Some("https://boxd.it/29Zk".to_string()));
        assert_eq!(link_to_read("http://vm.tiktok.com/ZMabc/"), Some("https://vm.tiktok.com/ZMabc/".to_string()));
        for not_one in ["http://192.168.1.1/reboot", "https://192.168.1.1/", "http://localhost:8080/", "https://router/", "https://[::1]/", "ftp://example.com/a", "file:///etc/hosts", "https://someone@example.com/", "example.com", ""] {
            assert_eq!(link_to_read(not_one), None, "{not_one:?}");
        }
        // Something on this computer that notices a visit.
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        door.set_nonblocking(true).unwrap();
        let port = door.local_addr().unwrap().port();
        for address in [format!("http://127.0.0.1:{port}/visit"), format!("http://localhost:{port}/visit")] {
            assert!(read_link(&address).is_err());
        }
        assert!(door.accept().is_err(), "a shared link made Lamma call on this computer");
    }

    #[test]
    fn only_a_real_web_address_is_one() {
        for good in ["https://www.tiktok.com/@a/video/1?x=1#t", "http://youtu.be/abc", "https://letterboxd.com/film/past-lives/", "https://example.org:8443/a"] {
            assert!(is_web_address(good), "{good}");
        }
        for bad in [
            "http",
            "httpfile.html",
            "http:/one-slash.com",
            "https://",
            "https://localhost/x",
            "http://192.168.1.1/reboot",
            "https://[::1]/",
            "https://tiktok.com@elsewhere.example/",
            "https://exa mple.com/",
            "https://example.com/a\u{202e}gpj.exe",
            "https://example.com/\n",
            "the long ridge",
        ] {
            assert!(!is_web_address(bad), "{bad:?}");
        }
    }

    #[test]
    fn reads_what_was_pasted() {
        assert_eq!(clue("https://www.imdb.com/title/tt1375666/?ref_=nv"), Clue::Imdb("tt1375666".into()));
        assert_eq!(clue("https://www.themoviedb.org/tv/1396-breaking-bad"), Clue::Tmdb { series: true, id: 1396 });
        assert_eq!(clue("https://letterboxd.com/film/past-lives/"), Clue::Words(vec!["past lives".into()]));
        assert_eq!(clue("https://vm.tiktok.com/ZSabc/"), Clue::Link("https://vm.tiktok.com/ZSabc/".into()));
        let Clue::Words(w) = clue("You NEED to watch \"Past Lives\" 😭 #movie #fyp") else { panic!() };
        assert_eq!(w[0], "Past Lives");
        let Clue::Words(w) = clue("Prisoners (2013) is a masterpiece") else { panic!() };
        assert_eq!(w[0], "Prisoners");
        let Clue::Words(w) = clue("this movie broke me #inception") else { panic!() };
        assert!(w.contains(&"inception".to_string()));
    }
}
