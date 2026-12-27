//! Watch lists shared with friends: films and series someone suggested (often from a reel or
//! a screenshot), a vote from each person, and who already has a copy.
//!
//! Every member keeps the whole list. Lists travel between friends' apps directly (see
//! `knock`) and are merged so nothing is lost when two people change them at once: each
//! person's vote, the list's name and an entry's removal keep the newest change.

use lamma_design::identity::Identity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Limits on what a friend can send, so a broken or hostile list can't swamp anyone.
const MAX_LISTS: usize = 40;
const MAX_ENTRIES: usize = 400;
const MAX_MEMBERS: usize = 24;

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
    /// When it was taken off the list (0: it's on it), and watched together (0: not yet).
    pub removed_at: i64,
    pub watched_at: i64,
}

impl Entry {
    pub fn vote_of(&self, id: &str) -> Option<Vote> {
        self.votes.get(id).map(|v| v.0)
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
        if entry.watched_at > 0 {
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
    /// either side knows stays, and for each vote, the name and a removal, the newer wins.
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
        for gone in &other.left {
            if !self.left.contains(gone) {
                self.left.push(gone.clone());
            }
        }
        for theirs in &other.entries {
            let room = self.entries.len() < MAX_ENTRIES;
            match self.entries.iter_mut().find(|e| e.id == theirs.id) {
                Some(mine) => {
                    for (who, vote) in &theirs.votes {
                        if mine.votes.get(who).is_none_or(|v| v.1 < vote.1) {
                            mine.votes.insert(who.clone(), *vote);
                        }
                    }
                    mine.removed_at = mine.removed_at.max(theirs.removed_at);
                    mine.watched_at = mine.watched_at.max(theirs.watched_at);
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
                None if room => self.entries.push(clean(theirs.clone())),
                None => {}
            }
        }
        for (who, (ids, at)) in &other.has {
            if self.has.get(who).is_none_or(|(_, mine)| mine < at) {
                self.has.insert(who.clone(), (ids.iter().take(MAX_ENTRIES).cloned().collect(), *at));
            }
        }
    }
}

/// Trim whatever a friend's app sent to sensible sizes.
fn clean(mut e: Entry) -> Entry {
    let cut = |s: &mut String, n: usize| {
        if s.chars().count() > n {
            *s = s.chars().take(n).collect();
        }
    };
    cut(&mut e.title, 200);
    cut(&mut e.overview, 1200);
    // Stars are a number from 0 to 10; anything else (not a number at all, say) is no stars.
    if !(0.0..=10.0).contains(&e.rating) {
        e.rating = 0.0;
    }
    cut(&mut e.year, 8);
    if let Some(s) = &mut e.source {
        cut(s, 600);
    }
    e.genres.truncate(4);
    e.votes = e.votes.into_iter().take(MAX_MEMBERS).collect();
    e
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
    pub fn receive(&mut self, from: &str, me: &str, theirs: Vec<WatchList>) -> bool {
        let before = self.all.clone();
        for list in theirs.into_iter().take(MAX_LISTS) {
            if !list.members.iter().any(|p| p.id == from) || !list.members.iter().any(|p| p.id == me) {
                continue;
            }
            let room = self.all.len() < MAX_LISTS;
            match self.all.iter_mut().find(|l| l.id == list.id) {
                Some(mine) => mine.merge(&list),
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

/// Read the words a link carries: a TikTok or YouTube video's caption through their public
/// embed service, or any page's title. Never sends anything about the person.
pub fn read_link(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).redirects(5).build();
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

    #[test]
    fn lists_only_come_from_their_members() {
        let mut lists = Lists::default();
        let list = WatchList::new("L".into(), "Us", vec![person("a"), person("me")], 1);
        assert!(!lists.receive("stranger", "me", vec![list.clone()]));
        assert!(lists.receive("a", "me", vec![list.clone()]));
        assert_eq!(lists.all.len(), 1);
        let other = WatchList::new("M".into(), "Not mine", vec![person("a"), person("b")], 1);
        assert!(!lists.receive("a", "me", vec![other]));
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
        lists.receive("a", "me", vec![theirs]);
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
