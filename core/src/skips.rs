//! Skip files: lists of scenes a room may not want to see, made by other people.
//!
//! Two open formats are read:
//! - MovieContentFilter (`.mcf`): WebVTT cues whose text is `category=severity[=channel]`,
//!   severity `low`, `medium` or `high`, channel `video`, `audio` or `both`.
//! - VideoSkip (`.skp`): `H:MM:SS.ss --> H:MM:SS.ss` then a label such as `sex 3` or
//!   `nud 2 image`: rating 1 (for children) to 3 (for adults), and `image` / `video` / `blank`
//!   to blank the picture only, `audio` / `word` / `sound` to mute only.
//!
//! The room shares one skip file and one filter; each app blanks or mutes by itself, and the
//! room owner's app jumps everyone past a skipped scene (an ordinary room seek).

use std::collections::HashMap;

/// The kinds of scene a room can choose to skip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    SexNudity,
    Violence,
    Language,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::SexNudity, Kind::Violence, Kind::Language];
    pub fn label(self) -> &'static str {
        match self {
            Kind::SexNudity => "Sex and nudity",
            Kind::Violence => "Violence",
            Kind::Language => "Language",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// What to do during a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Jump past it.
    Skip,
    /// Keep the sound, hide the picture.
    Blank,
    /// Keep the picture, silence the sound (and subtitles).
    Mute,
}

/// One marked scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub start: f64,
    pub end: f64,
    pub kind: Kind,
    /// 1 mild, 2 medium, 3 strong.
    pub level: u8,
    pub action: Action,
}

/// What the room skips: which kinds, from which level up, and how far the file's times are
/// shifted to match this copy of the film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub kinds: [bool; 3],
    /// 1: everything marked; 2: medium and strong; 3: strong only.
    pub from_level: u8,
    /// Added to every time in the file (seconds).
    pub shift: f64,
}

impl Default for Filter {
    fn default() -> Self {
        Self { kinds: [true, false, false], from_level: 1, shift: 0.0 }
    }
}

impl Filter {
    pub fn wants(&self, cut: &Cut) -> bool {
        self.kinds[cut.kind.index()] && cut.level >= self.from_level
    }
    /// Packed for the room: kinds as bits, the level, and the shift in tenths of a second.
    pub fn pack(&self) -> (u8, u8, i32) {
        let bits = self.kinds.iter().enumerate().fold(0u8, |b, (i, on)| if *on { b | (1 << i) } else { b });
        (bits, self.from_level, (self.shift * 10.0).round() as i32)
    }
    pub fn unpack(bits: u8, from_level: u8, tenths: i32) -> Self {
        Self { kinds: [bits & 1 != 0, bits & 2 != 0, bits & 4 != 0], from_level: from_level.clamp(1, 3), shift: f64::from(tenths.clamp(-36_000, 36_000)) / 10.0 }
    }
}

/// A skip file, read.
#[derive(Clone, Debug, PartialEq)]
pub struct SkipList {
    pub name: String,
    pub cuts: Vec<Cut>,
}

impl SkipList {
    /// The scene the room is in at `time`, if it is one being skipped (times shifted).
    pub fn at(&self, filter: &Filter, time: f64) -> Option<Cut> {
        self.cuts
            .iter()
            .filter(|c| filter.wants(c))
            .map(|c| Cut { start: c.start + filter.shift, end: c.end + filter.shift, ..c.clone() })
            .find(|c| time >= c.start && time < c.end)
    }

    /// The scenes being skipped, shifted, for drawing on the timeline.
    pub fn chosen(&self, filter: &Filter) -> Vec<Cut> {
        self.cuts.iter().filter(|c| filter.wants(c)).map(|c| Cut { start: c.start + filter.shift, end: c.end + filter.shift, ..c.clone() }).collect()
    }

    /// How many scenes of each kind the file marks.
    pub fn counts(&self) -> [usize; 3] {
        let mut n = [0; 3];
        for c in &self.cuts {
            n[c.kind.index()] += 1;
        }
        n
    }
}

/// Seconds from `H:MM:SS(.fff)`, `HH:MM:SS,fff` or `MM:SS(.fff)`.
fn seconds(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let parts: Vec<&str> = text.split(':').collect();
    let (h, m, s) = match parts.as_slice() {
        [h, m, s] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        [m, s] => (0.0, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        _ => return None,
    };
    let total = h * 3600.0 + m * 60.0 + s;
    (total.is_finite() && total >= 0.0 && m < 60.0 && s < 60.0).then_some(total)
}

/// Which kind a category name belongs to (MovieContentFilter names and VideoSkip labels,
/// including VideoSkip's three-letter short forms).
fn kind_of(word: &str) -> Option<Kind> {
    let w = word.to_ascii_lowercase();
    const SEX: [&str; 14] = ["sex", "nud", "nude", "kiss", "coitus", "topless", "buttock", "genital", "masturbat", "adultery", "objectif", "oralsex", "analsex", "premarital"];
    const VIOLENCE: [&str; 9] = ["vio", "gore", "blood", "killing", "torture", "weapon", "fight", "abuse", "murder"];
    const LANGUAGE: [&str; 8] = ["language", "swear", "blasphem", "vulgar", "namecalling", "profan", "cur", "pro"];
    if SEX.iter().any(|s| w.starts_with(s) || (s.len() > 3 && w.contains(s))) {
        Some(Kind::SexNudity)
    } else if VIOLENCE.iter().any(|s| w.starts_with(s) || (s.len() > 3 && w.contains(s))) {
        Some(Kind::Violence)
    } else if LANGUAGE.iter().any(|s| w == *s || (s.len() > 3 && w.starts_with(s))) {
        Some(Kind::Language)
    } else {
        None
    }
}

/// Read a skip file of either format. Scenes of kinds Lamma doesn't offer are left out.
pub fn parse(name: &str, text: &str) -> Result<SkipList, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mcf = text.lines().next().is_some_and(|l| l.contains("MovieContentFilter"));
    let mut cuts = Vec::new();
    // Blocks are separated by empty lines; the time line holds the arrow.
    let mut block: Vec<&str> = Vec::new();
    let mut flush = |block: &mut Vec<&str>| {
        if let Some(i) = block.iter().position(|l| l.contains("-->")) {
            let mut sides = block[i].splitn(2, "-->");
            let start = sides.next().and_then(seconds);
            // VideoSkip may write the label on the time line itself, after the end time.
            let rest = sides.next().unwrap_or("").trim();
            let (end_text, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let end = seconds(end_text);
            if let (Some(start), Some(end)) = (start, end) {
                if end > start && end - start < 3.0 * 3600.0 {
                    let mut label: Vec<&str> = Vec::new();
                    if !tail.trim().is_empty() {
                        label.push(tail.trim());
                    }
                    label.extend(block[i + 1..].iter().copied());
                    if mcf {
                        for line in label {
                            for item in line.split_whitespace() {
                                let parts: Vec<&str> = item.split('=').collect();
                                let Some(kind) = parts.first().and_then(|c| kind_of(c)) else { continue };
                                let level = match parts.get(1).copied() {
                                    Some("high") => 3,
                                    Some("medium") => 2,
                                    _ => 1,
                                };
                                let action = match parts.get(2).copied() {
                                    Some("video") => Action::Blank,
                                    Some("audio") => Action::Mute,
                                    _ => Action::Skip,
                                };
                                cuts.push(Cut { start, end, kind, level, action });
                            }
                        }
                    } else {
                        // Drop any note in parentheses, then read the words.
                        let joined = label.join(" ");
                        let words: String = joined.split('(').next().unwrap_or("").to_string();
                        let words: Vec<&str> = words.split_whitespace().collect();
                        if let Some(kind) = words.iter().find_map(|w| kind_of(w)) {
                            let level = words.iter().find_map(|w| w.parse::<u8>().ok().filter(|n| (1..=3).contains(n))).unwrap_or(1);
                            let has = |set: &[&str]| words.iter().any(|w| set.contains(&w.to_ascii_lowercase().as_str()));
                            let action = if has(&["image", "video", "blank", "img"]) {
                                Action::Blank
                            } else if has(&["audio", "word", "speech", "sound"]) {
                                Action::Mute
                            } else {
                                Action::Skip
                            };
                            cuts.push(Cut { start, end, kind, level, action });
                        }
                    }
                }
            }
        }
        block.clear();
    };
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            flush(&mut block);
        } else if !line.trim_start().starts_with('#') && !line.starts_with("NOTE") {
            block.push(line);
        }
    }
    flush(&mut block);
    if cuts.is_empty() {
        return Err(format!("{name} has no scenes Lamma can skip (it may be another kind of file)"));
    }
    cuts.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(SkipList { name: name.chars().take(80).collect(), cuts })
}

/// The pieces of a skip file arriving from the room.
#[derive(Default)]
pub struct Inbox {
    partial: HashMap<u64, (String, Vec<Option<Vec<u8>>>)>,
}

/// Largest skip file accepted (they are small text files).
pub const MAX_BYTES: usize = 256 * 1024;
pub const PIECE: usize = 900;

impl Inbox {
    /// Whether pieces of this file have arrived already.
    pub fn knows(&self, id: u64) -> bool {
        self.partial.contains_key(&id)
    }

    pub fn add(&mut self, id: u64, name: &str, index: u16, total: u16, data: Vec<u8>) -> Option<Result<(String, String), String>> {
        if total == 0 || usize::from(total) > MAX_BYTES / PIECE + 1 || index >= total || data.len() > PIECE {
            return None;
        }
        if self.partial.len() > 4 {
            self.partial.clear();
        }
        let entry = self.partial.entry(id).or_insert_with(|| (name.chars().take(80).collect(), vec![None; usize::from(total)]));
        if entry.1.len() != usize::from(total) {
            return None;
        }
        entry.1[usize::from(index)] = Some(data);
        if entry.1.iter().any(Option::is_none) {
            return None;
        }
        let (name, parts) = self.partial.remove(&id)?;
        let bytes: Vec<u8> = parts.into_iter().flatten().flatten().collect();
        Some(String::from_utf8(bytes).map(|text| (name, text)).map_err(|_| "A shared skip file arrived damaged".to_string()))
    }
}

/// A skip file cut into pieces for the room.
pub fn pieces(text: &str) -> Vec<(u16, u16, Vec<u8>)> {
    let parts: Vec<&[u8]> = text.as_bytes().chunks(PIECE).collect();
    let total = parts.len() as u16;
    parts.into_iter().enumerate().map(|(i, p)| (i as u16, total, p.to_vec())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_movie_content_filter() {
        let text = "WEBVTT MovieContentFilter 1.1.0\n\nNOTE\nSTART 00:00:04.020\nEND 01:24:00.100\n\n00:00:06.075 --> 00:00:10.500\nviolence=high\n\n00:06:14.000 --> 00:06:17.581\ngambling=medium # Some comment\n\n00:58:59.118 --> 01:00:03.240\nsex=low=both\n\n01:02:00.000 --> 01:02:05.000\nnudity=high=video\n";
        let list = parse("film.mcf", text).unwrap();
        assert_eq!(list.cuts.len(), 3, "gambling is not offered");
        assert_eq!(list.cuts[0].kind, Kind::Violence);
        assert_eq!(list.cuts[0].level, 3);
        assert_eq!(list.cuts[1].kind, Kind::SexNudity);
        assert_eq!(list.cuts[1].action, Action::Skip);
        assert_eq!(list.cuts[2].action, Action::Blank);
        assert!((list.cuts[1].start - 3539.118).abs() < 1e-6);
    }

    #[test]
    fn reads_videoskip_both_ways() {
        let text = "0:00:05.5\nscreenshot of the title\n\n0:14:08.27 --> 0:14:14 nude image 1 (male, from behind)\n\n0:20:00 --> 0:21:30\nsex 3\n\n0:30:00 --> 0:30:02\nprofanity 2 audio\n";
        let list = parse("film.skp", text).unwrap();
        assert_eq!(list.cuts.len(), 3);
        assert_eq!((list.cuts[0].kind, list.cuts[0].level, list.cuts[0].action), (Kind::SexNudity, 1, Action::Blank));
        assert_eq!((list.cuts[1].kind, list.cuts[1].level, list.cuts[1].action), (Kind::SexNudity, 3, Action::Skip));
        assert_eq!((list.cuts[2].kind, list.cuts[2].action), (Kind::Language, Action::Mute));
    }

    #[test]
    fn the_filter_chooses_and_shifts() {
        let list = parse("f.skp", "0:20:00 --> 0:21:30\nsex 3\n\n0:40:00 --> 0:40:10\nkiss 1\n\n0:50:00 --> 0:50:10\nviolence 3\n").unwrap();
        let mut filter = Filter::default();
        assert!(list.at(&filter, 1250.0).is_some());
        assert!(list.at(&filter, 2405.0).is_some(), "mild scenes count when everything is skipped");
        assert!(list.at(&filter, 3005.0).is_none(), "violence is off by default");
        filter.from_level = 3;
        assert!(list.at(&filter, 2405.0).is_none(), "strong only");
        filter.shift = 2.0;
        assert!(list.at(&filter, 1201.0).is_none());
        assert_eq!(list.at(&filter, 1291.0).map(|c| c.end), Some(1292.0));
        let (bits, level, tenths) = filter.pack();
        assert_eq!(Filter::unpack(bits, level, tenths), filter);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(parse("notes.txt", "hello\nworld\n").is_err());
        assert!(parse("subs.srt", "1\n00:00:01,000 --> 00:00:02,000\nHello there\n").is_err());
    }
}
