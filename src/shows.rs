//! Series and anime: reading the show, season and episode from a file name, finding the
//! next episode's file, and remembering each show (its episodes and its intro) on this
//! computer. Nothing here is sent to the room except an intro, when someone marks one.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a file name says about the episode it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Episode {
    pub show: String,
    /// `None` when the name has only an episode number, as many anime files do.
    pub season: Option<u32>,
    pub episode: u32,
}

impl Episode {
    pub fn season_or_one(&self) -> u32 {
        self.season.unwrap_or(1)
    }
}

const VIDEO: [&str; 9] = ["mkv", "mp4", "avi", "mov", "webm", "m4v", "ts", "wmv", "flv"];

fn number(word: &str) -> Option<u32> {
    (!word.is_empty() && word.len() <= 4 && word.chars().all(|c| c.is_ascii_digit())).then(|| word.parse().ok()).flatten()
}

fn looks_like_year(word: &str) -> bool {
    word.len() == 4 && ("1900"..="2099").contains(&word)
}

/// "03" or "03v2": an episode number, perhaps with a release version after it.
fn episode_number(word: &str) -> Option<u32> {
    let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
    let rest = &word[digits.len()..];
    let versioned = rest.is_empty() || (rest.starts_with(['v', 'V']) && rest[1..].chars().all(|c| c.is_ascii_digit()));
    (versioned && !looks_like_year(&digits)).then(|| number(&digits)).flatten()
}

/// Drop "[group]" and "(2019)" pieces, and turn dots and underscores into spaces.
fn plain(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = (depth - 1).max(0),
            '.' | '_' if depth == 0 => out.push(' '),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// The same show spelled a little differently is still the same show.
pub fn normal(title: &str) -> String {
    title.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn tidy_title(words: &[&str]) -> String {
    let mut words: Vec<&str> = words.to_vec();
    while words.last().is_some_and(|w| *w == "-" || looks_like_year(w)) {
        words.pop();
    }
    words.join(" ").trim_matches(|c: char| c == '-' || c.is_whitespace()).to_string()
}

/// Season and episode out of words like "S01E03", "1x03", "Episode 3", "- 03".
/// Returns (words of the title before it, season, episode).
fn scan(words: &[&str]) -> Option<(usize, Option<u32>, u32)> {
    let mut season = None;
    let mut title_end = None;
    for (i, word) in words.iter().enumerate() {
        let w = word.to_ascii_lowercase();
        let next = words.get(i + 1).map(|n| n.to_ascii_lowercase());
        let end = title_end.unwrap_or(i);
        // S01E03, S1E3, S01E03E04, S01E03v2
        if let Some(rest) = w.strip_prefix('s') {
            let s: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let after = &rest[s.len()..];
            if let (Some(sn), Some(e)) = (number(&s), after.strip_prefix('e')) {
                let digits: String = e.chars().take_while(char::is_ascii_digit).collect();
                if let Some(en) = number(&digits) {
                    return Some((end, Some(sn), en));
                }
            }
            // "S01 E03" and "S2 - 05"
            if let (Some(sn), true) = (number(&s), after.is_empty()) {
                season = Some(sn);
                title_end.get_or_insert(i);
                continue;
            }
        }
        // 1x03
        if let Some((a, b)) = w.split_once('x') {
            if let (Some(sn), Some(en), true) = (number(a), number(b), a.len() <= 2 && b.len() >= 2) {
                return Some((end, Some(sn), en));
            }
        }
        // "Season 2"
        if w == "season" {
            if let Some(sn) = next.as_deref().and_then(number) {
                season = Some(sn);
                title_end.get_or_insert(i);
                continue;
            }
        }
        // "Episode 3", "Ep 3", "E 3", "Ep03", "E03", "#03"
        for lead in ["episode", "ep", "e", "#"] {
            if w == lead {
                if let Some(en) = next.as_deref().and_then(episode_number) {
                    return Some((end, season, en));
                }
            } else if let Some(en) = w.strip_prefix(lead).and_then(episode_number) {
                return Some((end, season, en));
            }
        }
        // "Show - 03": the anime way.
        if w == "-" && i > 0 {
            if let Some(en) = next.as_deref().and_then(episode_number) {
                return Some((end, season, en));
            }
        }
    }
    None
}

/// Read the show and episode from where a file is and what it is called. `None` for a film.
pub fn parse(path: &Path) -> Option<Episode> {
    let name = path.file_name()?.to_string_lossy();
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if ext.len() <= 4 && !stem.is_empty() => stem.to_string(),
        _ => name.to_string(),
    };
    let text = plain(&stem);
    let words: Vec<&str> = text.split_whitespace().collect();
    let (title_end, mut season, episode) = match scan(&words) {
        Some(found) => found,
        // A bare number in a show's folder: "03.mkv".
        // Only with a leading zero or inside a season folder, so a film called "300" stays a film.
        None => {
            let in_season = path.parent().and_then(|f| f.file_name()).is_some_and(|f| f.to_string_lossy().to_ascii_lowercase().starts_with("season"));
            (0, None, words.first().filter(|w| words.len() == 1 && (w.starts_with('0') || in_season)).and_then(|w| episode_number(w))?)
        }
    };
    let mut show = tidy_title(&words[..title_end]);
    if show.is_empty() {
        // "Show/Season 2/03.mkv" or "Show/Episode 3.mkv": the folders name the show.
        for folder in path.ancestors().skip(1).take(2) {
            let Some(folder) = folder.file_name() else { break };
            let text = plain(&folder.to_string_lossy());
            let words: Vec<&str> = text.split_whitespace().collect();
            let lower: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
            let season_at = lower.iter().position(|w| w == "season" || (w.starts_with('s') && number(&w[1..]).is_some()));
            if let Some(at) = season_at {
                let n = if lower[at] == "season" { lower.get(at + 1).and_then(|w| number(w)) } else { number(&lower[at][1..]) };
                season = season.or(n);
            }
            show = tidy_title(&words[..season_at.unwrap_or(words.len())]);
            if !show.is_empty() {
                break;
            }
        }
    }
    (!show.is_empty() && episode > 0).then_some(Episode { show, season, episode })
}

fn videos_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| VIDEO.contains(&x.to_string_lossy().to_ascii_lowercase().as_str())))
        .filter(|p| !crate::fetch::marker_path(p).exists())
        .collect();
    files.sort();
    files
}

/// The file in `folder` that holds this episode of this show.
pub fn find_in(folder: &Path, show: &str, season: u32, episode: u32) -> Option<PathBuf> {
    let wanted = normal(show);
    let matching: Vec<(PathBuf, Episode)> = videos_in(folder).into_iter().filter_map(|p| parse(&p).map(|e| (p, e))).filter(|(_, e)| e.episode == episode && e.season_or_one() == season).collect();
    matching.iter().find(|(_, e)| normal(&e.show) == wanted).or_else(|| matching.first().filter(|_| matching.len() == 1)).map(|(p, _)| p.clone())
}

/// The episode after the one at `path`: the next number in the same folder, or the first
/// of the next season (in the same folder, or in the season folder beside it).
pub fn next_after(path: &Path) -> Option<(PathBuf, Episode)> {
    let now = parse(path)?;
    let folder = path.parent()?;
    let season = now.season_or_one();
    let found = |p: PathBuf| parse(&p).map(|e| (p, e));
    if let Some(next) = find_in(folder, &now.show, season, now.episode + 1) {
        return found(next);
    }
    if let Some(next) = find_in(folder, &now.show, season + 1, 1) {
        return found(next);
    }
    // "Show/Season 1/…" then "Show/Season 2/…"
    let beside = std::fs::read_dir(folder.parent()?).ok()?;
    let mut folders: Vec<PathBuf> = beside.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p != folder).collect();
    folders.sort();
    folders.into_iter().find_map(|f| find_in(&f, &now.show, season + 1, 1)).and_then(found)
}

/// Every episode of a show found in a folder, by (season, episode).
pub fn episodes_in(folder: &Path, show: &str) -> BTreeMap<(u32, u32), PathBuf> {
    let wanted = normal(show);
    videos_in(folder).into_iter().filter_map(|p| parse(&p).map(|e| (p, e))).filter(|(_, e)| normal(&e.show) == wanted).map(|(p, e)| ((e.season_or_one(), e.episode), p)).collect()
}

/// One episode as TMDB lists it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EpisodeInfo {
    pub number: u32,
    pub name: String,
    /// Minutes; 0 if unknown.
    pub runtime: u32,
}

/// Where a show's opening titles are: marked once, skipped in every later episode.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Intro {
    pub start: f64,
    pub length: f64,
}

impl Intro {
    /// Openings that begin with the episode end at the same second every time; ones that come
    /// after a scene start at a different moment each episode, so only their length is known.
    pub fn at_the_start(&self) -> bool {
        self.start <= 5.0
    }

    /// Where "Skip intro" lands from `position`, or `None` once the intro is behind us.
    pub fn skip_from(&self, position: f64, duration: f64) -> Option<f64> {
        if self.at_the_start() {
            let end = self.start + self.length;
            (position < end - 2.0).then_some(end)
        } else {
            // Press it when the opening begins: it jumps ahead by the opening's length.
            let limit = if duration > 0.0 { (duration * 0.5).min(600.0) } else { 600.0 };
            (position < limit).then_some(position + self.length)
        }
    }
}

/// What this computer remembers about one show.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Show {
    pub title: String,
    pub year: String,
    pub anime: bool,
    pub poster: Option<String>,
    pub intro: Option<Intro>,
    /// Season number to its episodes, as TMDB lists them.
    pub seasons: BTreeMap<u32, Vec<EpisodeInfo>>,
}

/// Every show watched here, by key ("tv1234" once TMDB knows it, "t:name" before).
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Store {
    pub shows: BTreeMap<String, Show>,
}

pub fn key_for(tmdb_id: Option<u64>, title: &str) -> String {
    match tmdb_id {
        Some(id) => format!("tv{id}"),
        None => format!("t:{}", normal(title)),
    }
}

impl Store {
    pub fn load(folder: &Path) -> Self {
        std::fs::read(folder.join("shows.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) {
        let _ = std::fs::create_dir_all(folder);
        let side = folder.join("shows.json.new");
        if serde_json::to_vec_pretty(self).ok().and_then(|bytes| std::fs::write(&side, bytes).ok()).is_some() {
            let _ = std::fs::rename(side, folder.join("shows.json"));
        }
    }

    /// Once TMDB names a show, what was kept under its file-name key moves to the real one.
    pub fn adopt(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        if let Some(old) = self.shows.remove(from) {
            let new = self.shows.entry(to.to_string()).or_default();
            new.intro = new.intro.or(old.intro);
            if new.title.is_empty() {
                new.title = old.title;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(name: &str) -> Option<(String, Option<u32>, u32)> {
        parse(Path::new(name)).map(|e| (e.show, e.season, e.episode))
    }

    #[test]
    fn episodes_are_read_from_the_usual_names() {
        let is = |name: &str, show: &str, season: Option<u32>, episode: u32| assert_eq!(ep(name), Some((show.to_string(), season, episode)), "{name}");
        is("Breaking.Bad.S01E03.1080p.BluRay.x264.mkv", "Breaking Bad", Some(1), 3);
        is("The Bear - S02E10 - The Bear.mkv", "The Bear", Some(2), 10);
        is("Dark 1x05 Truths.mp4", "Dark", Some(1), 5);
        is("[SubsPlease] Sousou no Frieren - 03 (1080p) [ABCD1234].mkv", "Sousou no Frieren", None, 3);
        is("[Group] One Piece - 1071v2 [720p].mkv", "One Piece", None, 1071);
        is("Show.Name.2019.S03E01E02.WEB.mkv", "Show Name", Some(3), 1);
        is("My Show Season 2 Episode 7.mkv", "My Show", Some(2), 7);
        is("Naruto Ep 12.mkv", "Naruto", None, 12);
        is("Naruto E012.mkv", "Naruto", None, 12);
        is("Vinland Saga S2 - 05.mkv", "Vinland Saga", Some(2), 5);
        is("Monster/Season 1/07.mkv", "Monster", Some(1), 7);
        is("Cowboy Bebop/Episode 3.mkv", "Cowboy Bebop", None, 3);
    }

    #[test]
    fn films_are_not_episodes() {
        for film in ["Movie.Name.2019.1080p.BluRay.x264.mkv", "What's Inside (2024) - uFlix.mkv", "Blade Runner 2049.mkv", "2001.A.Space.Odyssey.1968.mkv", "Your Name - 2016.mkv", "Se7en.mkv", "dusk.mkv", "300.mkv", "Films/21.mkv"] {
            assert_eq!(ep(film), None, "{film}");
        }
    }

    #[test]
    fn the_next_episode_is_found_beside_this_one() {
        let dir = std::env::temp_dir().join(format!("lamma-shows-{}", std::process::id()));
        let (one, two) = (dir.join("Show").join("Season 1"), dir.join("Show").join("Season 2"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        for file in [one.join("Show S01E01.mkv"), one.join("Show.S01E02.720p.mkv"), one.join("Other S01E02.mkv"), one.join("notes.txt"), two.join("Show S02E01.mkv")] {
            std::fs::write(file, b"x").unwrap();
        }
        let next = next_after(&one.join("Show S01E01.mkv")).unwrap();
        assert_eq!(next.0, one.join("Show.S01E02.720p.mkv"));
        // The last of a season leads to the first of the next, in the folder beside it.
        let next = next_after(&next.0).unwrap();
        assert_eq!((next.0, next.1.season, next.1.episode), (two.join("Show S02E01.mkv"), Some(2), 1));
        assert!(next_after(&two.join("Show S02E01.mkv")).is_none());
        assert_eq!(episodes_in(&one, "show").len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn skipping_an_intro() {
        // An opening at the very start always ends at the same second.
        let first = Intro { start: 0.0, length: 90.0 };
        assert_eq!(first.skip_from(12.0, 1400.0), Some(90.0));
        assert_eq!(first.skip_from(95.0, 1400.0), None);
        // One after an opening scene: jump ahead by its length from where it was pressed.
        let later = Intro { start: 130.0, length: 90.0 };
        assert_eq!(later.skip_from(100.0, 1400.0), Some(190.0));
        assert_eq!(later.skip_from(900.0, 1400.0), None);
    }

    #[test]
    fn a_show_keeps_its_intro_when_tmdb_names_it() {
        let mut store = Store::default();
        store.shows.entry(key_for(None, "The Show")).or_default().intro = Some(Intro { start: 0.0, length: 80.0 });
        store.adopt(&key_for(None, "the show"), &key_for(Some(42), ""));
        assert_eq!(store.shows["tv42"].intro, Some(Intro { start: 0.0, length: 80.0 }));
        assert_eq!(store.shows.len(), 1);
    }
}
