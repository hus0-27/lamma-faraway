//! Sharing a subtitle file with the room.
//!
//! Subtitle files are small, so they travel through the same room messages
//! as chat: compressed, cut into pieces that fit in one message each, and
//! put back together on the other side. Every member keeps their own copy
//! in the computer's temporary folder and hands that copy to the player.

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The largest subtitle file we accept, before compression.
pub const MAX_BYTES: u64 = 2_000_000;
/// What someone is told when the file they chose to share is not subtitles.
pub const NOT_SUBTITLES: &str = "That is not a subtitle file";
/// What someone is told when a file a friend shared as subtitles is not.
pub const NOT_SUBTITLES_SHARED: &str = "A shared file was not subtitles, so it was not used";
/// Room messages are limited to 4096 bytes; this leaves room for the rest.
const PIECE: usize = 3000;
const KINDS: [&str; 5] = ["srt", "ass", "ssa", "vtt", "sub"];

pub struct Subtitle {
    pub id: u64,
    pub name: String,
    /// Who shared it, for display.
    pub from: String,
    /// Our own copy on disk, which the player reads.
    pub path: PathBuf,
    packed: Vec<u8>,
}

pub fn is_subtitle(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| KINDS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// A time as subtitle files write it: "00:01:02,500", "1:02.5", "00:01:02".
fn is_time(text: &[u8]) -> bool {
    let text = text.trim_ascii();
    text.len() <= 16 && text.iter().all(|b| b.is_ascii_digit() || b":.,".contains(b)) && text.contains(&b':') && text.iter().filter(|b| b.is_ascii_digit()).count() >= 3
}

/// "{120}{180}" or "[120][180]" at the start of a line: frames or tenths of a second.
fn two_numbers(line: &[u8], open: u8, close: u8) -> bool {
    let mut rest = line;
    for part in 0..2 {
        let Some(inside) = rest.strip_prefix(&[open]) else { return false };
        let digits = inside.iter().take_while(|b| b.is_ascii_digit()).count();
        if (part == 0 && digits == 0) || digits > 9 || inside.get(digits) != Some(&close) {
            return false;
        }
        rest = &inside[digits + 1..];
    }
    true
}

/// Whether a file's content reads as subtitles, in one of the kinds friends share: lines
/// with their times (.srt, .vtt, the two kinds of text .sub), the headings and lines of
/// .ass and .ssa, or subtitle pictures from a disc. A file of another kind that only has
/// a subtitle's name is neither sent to the room nor handed to the player.
pub fn looks_like_subtitles(content: &[u8]) -> bool {
    // Subtitle pictures from a disc (.sub beside an .idx).
    if content.starts_with(&[0, 0, 1, 0xBA]) {
        return true;
    }
    // Text in two-byte letters reads as plain letters once the empty halves are dropped;
    // the times and headings looked for here are plain letters in every way text is saved.
    let marked = content.strip_prefix(&[0xFF, 0xFE]).or_else(|| content.strip_prefix(&[0xFE, 0xFF]));
    let two_byte = marked.is_some() || content.iter().take(64).filter(|b| **b == 0).count() >= 16;
    let plain: Vec<u8>;
    let text = if two_byte {
        plain = marked.unwrap_or(content).iter().copied().filter(|b| *b != 0).collect();
        &plain[..]
    } else {
        content.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(content)
    };
    let starts = |line: &[u8], word: &str| line.len() >= word.len() && line[..word.len()].eq_ignore_ascii_case(word.as_bytes());
    text.split(|b| *b == b'\n' || *b == b'\r').enumerate().any(|(number, line)| {
        let line = line.trim_ascii();
        // .srt and .vtt: "00:00:01,000 --> 00:00:02,500", and .vtt's first line.
        let arrow = line.windows(3).position(|w| w == b"-->").is_some_and(|at| is_time(&line[..at]) && is_time(line[at + 3..].trim_ascii_start().split(|b| b.is_ascii_whitespace()).next().unwrap_or_default()));
        // The text kinds of .sub: "{120}{180}Words", "[120][180]Words", "00:00:01.00,00:00:02.50".
        let mut halves = line.splitn(3, |b| *b == b',');
        let pair = matches!((halves.next(), halves.next(), halves.next()), (Some(from), Some(to), None) if is_time(from) && is_time(to));
        arrow
            || pair
            || two_numbers(line, b'{', b'}')
            || two_numbers(line, b'[', b']')
            || (number == 0 && starts(line, "WEBVTT"))
            // .ass and .ssa
            || starts(line, "[Script Info]")
            || starts(line, "[Events]")
            || (starts(line, "Dialogue:") && line.iter().filter(|b| **b == b',').count() >= 8)
            || starts(line, "<SAMI")
    })
}

/// A file name that is safe to create on any computer: letters, digits and a
/// few marks only, a known subtitle ending, and not too long.
fn clean_name(name: &str) -> String {
    // Drop any folders, whichever kind of slash the sender's computer uses.
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut clean: String = base.chars().filter(|c| c.is_alphanumeric() || " .-_()".contains(*c)).take(80).collect();
    clean = clean.trim_matches(|c| c == '.' || c == ' ').to_string();
    if !is_subtitle(&clean) {
        clean.push_str(".srt");
    }
    clean
}

/// Shared subtitles are kept as files for the player, in the temporary folder. This many
/// of the newest stay; older ones are cleared away whenever one more is saved.
const KEPT: usize = 16;

fn save(id: u64, name: &str, content: &[u8]) -> Result<PathBuf, String> {
    save_in(&std::env::temp_dir().join("lamma-subtitles"), id, name, content)
}

fn save_in(folder: &Path, id: u64, name: &str, content: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Could not save the subtitles: {e}"))?;
    let mut old: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| Some((file.metadata().ok().filter(|m| m.is_file())?.modified().ok()?, file.path())))
        .collect();
    old.sort();
    for (_, path) in old.iter().rev().skip(KEPT - 1) {
        let _ = std::fs::remove_file(path);
    }
    let path = folder.join(format!("{id:016x}-{name}"));
    std::fs::write(&path, content).map_err(|e| format!("Could not save the subtitles: {e}"))?;
    Ok(path)
}

impl Subtitle {
    /// Read a subtitle file chosen on this computer and get it ready to share.
    pub fn from_file(path: &str, from: &str) -> Result<Self, String> {
        let size = std::fs::metadata(path).map_err(|e| format!("Could not open the subtitles: {e}"))?.len();
        if size > MAX_BYTES {
            return Err("That subtitle file is too large to share (over 2 MB)".into());
        }
        let content = std::fs::read(path).map_err(|e| format!("Could not open the subtitles: {e}"))?;
        if !looks_like_subtitles(&content) {
            // Some other kind of file with a subtitle's name: it stays on this computer.
            return Err(NOT_SUBTITLES.into());
        }
        let mut packer = GzEncoder::new(Vec::new(), Compression::best());
        packer.write_all(&content).map_err(|e| e.to_string())?;
        let packed = packer.finish().map_err(|e| e.to_string())?;
        let id = rand::random();
        let name = clean_name(path);
        Ok(Self { id, path: save(id, &name, &content)?, name, from: from.to_string(), packed })
    }

    /// The pieces to send: (index, how many in total, bytes).
    pub fn pieces(&self) -> Vec<(u16, u16, Vec<u8>)> {
        let parts: Vec<&[u8]> = self.packed.chunks(PIECE).collect();
        let total = parts.len() as u16;
        parts.into_iter().enumerate().map(|(i, part)| (i as u16, total, part.to_vec())).collect()
    }
}

struct Partial {
    name: String,
    parts: Vec<Option<Vec<u8>>>,
}

/// Collects the pieces of subtitle files arriving from the room.
#[derive(Default)]
pub struct Inbox {
    partial: HashMap<u64, Partial>,
}

impl Inbox {
    /// Whether pieces of this file have arrived already.
    pub fn knows(&self, id: u64) -> bool {
        self.partial.contains_key(&id)
    }

    /// Add one piece. Returns the finished subtitle once all pieces are in.
    pub fn add(&mut self, id: u64, name: &str, index: u16, total: u16, data: Vec<u8>, from: &str) -> Option<Result<Subtitle, String>> {
        let limit = MAX_BYTES as usize / PIECE + 1;
        if total == 0 || usize::from(total) > limit || index >= total || data.len() > PIECE {
            return None;
        }
        if self.partial.len() > 8 {
            self.partial.clear();
        }
        let entry = self.partial.entry(id).or_insert_with(|| Partial { name: clean_name(name), parts: vec![None; usize::from(total)] });
        if entry.parts.len() != usize::from(total) {
            return None;
        }
        entry.parts[usize::from(index)] = Some(data);
        if entry.parts.iter().any(Option::is_none) {
            return None;
        }
        let done = self.partial.remove(&id)?;
        let packed: Vec<u8> = done.parts.into_iter().flatten().flatten().collect();
        let mut content = Vec::new();
        // Never unpack more than the size limit, whatever the sender claims.
        if GzDecoder::new(packed.as_slice()).take(MAX_BYTES + 1).read_to_end(&mut content).is_err() || content.len() as u64 > MAX_BYTES {
            return Some(Err("A shared subtitle file arrived damaged".into()));
        }
        // What arrives is handed to the player only if it reads as subtitles.
        if !looks_like_subtitles(&content) {
            return Some(Err(NOT_SUBTITLES_SHARED.into()));
        }
        Some(save(id, &done.name, &content).map(|path| Subtitle { id, name: done.name, from: from.to_string(), path, packed }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (PathBuf, Vec<u8>) {
        let mut text = String::new();
        for i in 1..=900 {
            text.push_str(&format!("{i}\n00:{:02}:{:02},000 --> 00:{:02}:{:02},500\nLine number {i} of the test subtitles, سطر تجريبي\n\n", i / 60, i % 60, i / 60, i % 60));
        }
        let path = std::env::temp_dir().join(format!("lamma-test-{}-My Movie (2024).srt", std::process::id()));
        std::fs::write(&path, &text).unwrap();
        (path, text.into_bytes())
    }

    #[test]
    fn arrives_whole_even_out_of_order() {
        let (path, original) = sample();
        let shared = Subtitle::from_file(path.to_str().unwrap(), "Karim").unwrap();
        let mut pieces = shared.pieces();
        assert!(pieces.len() > 1, "the sample should need several pieces");
        assert!(pieces.iter().all(|p| p.2.len() <= PIECE));
        pieces.reverse();
        let mut inbox = Inbox::default();
        let mut result = None;
        for (index, total, data) in pieces {
            // A piece arriving twice must not matter.
            let first = inbox.add(shared.id, &shared.name, index, total, data.clone(), "Karim");
            let again = inbox.add(shared.id, &shared.name, index, total, data, "Karim");
            result = result.or(first).or(again);
        }
        let received = result.expect("complete").expect("valid");
        assert_eq!(std::fs::read(&received.path).unwrap(), original);
        assert_eq!(received.name, shared.name);
        assert!(received.name.ends_with("My Movie (2024).srt"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(clean_name("../../etc/passwd"), "passwd.srt");
        assert_eq!(clean_name("C:\\Users\\x\\English.SRT"), "English.SRT");
        assert_eq!(clean_name("ترجمة الفيلم.ass"), "ترجمة الفيلم.ass");
        assert!(is_subtitle("movie.en.VTT") && !is_subtitle("movie.mkv"));
    }

    /// Subtitles of every kind friends share read as subtitles, however the text was
    /// saved; other files do not, whatever they are called.
    #[test]
    fn a_subtitle_must_read_as_one() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\nمرحبا\n\n2\n00:00:03,000 --> 00:00:04,000\nHello\n";
        let two_byte = |text: &str, big: bool| -> Vec<u8> {
            let mark: [u8; 2] = if big { [0xFE, 0xFF] } else { [0xFF, 0xFE] };
            mark.into_iter().chain(text.encode_utf16().flat_map(|unit| if big { unit.to_be_bytes() } else { unit.to_le_bytes() })).collect()
        };
        let mut arabic_as_windows_saves_it = b"1\r\n00:00:01,000 --> 00:00:02,500\r\n".to_vec();
        arabic_as_windows_saves_it.extend_from_slice(&[0xE3, 0xD1, 0xCD, 0xC8, 0xC7, b'\r', b'\n']);
        let subtitles: Vec<(&str, Vec<u8>)> = vec![
            ("srt", srt.into()),
            ("srt with Windows line ends", srt.replace('\n', "\r\n").into()),
            ("srt with old Mac line ends", srt.replace('\n', "\r").into()),
            ("srt with a mark at the start", [&[0xEF, 0xBB, 0xBF][..], srt.as_bytes()].concat()),
            ("srt in two-byte letters", two_byte(srt, false)),
            ("srt in two-byte letters, the other way round", two_byte(srt, true)),
            ("srt in two-byte letters without a mark", two_byte(srt, false)[2..].to_vec()),
            ("srt in Windows Arabic", arabic_as_windows_saves_it),
            ("srt with places on the time line", "1\n00:00:01,000 --> 00:00:02,500  X1:10 X2:20 Y1:1 Y2:2\nHi\n".into()),
            ("srt without spaces or thousandths", "1\n0:00:01-->0:00:02\nHi\n".into()),
            ("vtt", "WEBVTT\n\nNOTE made by hand\n\n00:01.000 --> 00:02.500 align:start\nHi\n".into()),
            ("vtt, first line only", "WEBVTT - a title\n".into()),
            ("ass", "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\n\n[Events]\nDialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,Hi\n".into()),
            ("ass without its headings", "Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,Hi\n".into()),
            ("ssa", "; a comment\n[script info]\nScriptType: v4.00\n".into()),
            ("sub, by frames", "{1}{1}23.976\n{25}{75}Hi|there\n".into()),
            ("sub, by frames, open end", "{25}{}Hi\n".into()),
            ("sub, by tenths", "[10][25] Hi\n".into()),
            ("sub, by times", "[INFORMATION]\n[TITLE]x\n00:00:01.00,00:00:02.50\nHi\n".into()),
            ("sub, pictures from a disc", vec![0, 0, 1, 0xBA, 0x44, 0, 4, 0, 4, 1]),
        ];
        for (kind, content) in &subtitles {
            assert!(looks_like_subtitles(content), "{kind}");
        }
        let others: Vec<(&str, Vec<u8>)> = vec![
            ("nothing", Vec::new()),
            ("words", "just some words\nand more of them\n".into()),
            ("an arrow without times", "a --> b\nthis --> 00:00:01,000\n".into()),
            ("a saved list", r#"{"films":[{"title":"A","at":12.5,"note":"00:00:01,000 --> 00:00:02,000"}]}"#.into()),
            ("a saved list, spread over lines", "{\n  \"people\": [\n    {\n      \"id\": \"ab12\",\n      \"seen\": 1766800000\n    }\n  ]\n}\n".into()),
            ("a key", (0..32u8).map(|n| n.wrapping_mul(37).wrapping_add(11)).collect()),
            ("a list of films", "#EXTM3U\nhttp://example.invalid/a.mkv\n".into()),
            ("a cutting list", "# mpv EDL v0\n/etc/hostname,0,10\n".into()),
            ("a note of a film sent over the network", "v=0\nc=IN IP4 127.0.0.1\nm=video 5004 RTP/AVP 96\n".into()),
            ("a page", "<html><body>00:00 --> soon</body></html>".into()),
            ("a film", vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81, 0x01]),
            ("settings", "[playlist]\nFile1=a\n[1]\n{a}{b}\n".into()),
        ];
        for (kind, content) in &others {
            assert!(!looks_like_subtitles(content), "{kind}");
        }
    }

    /// A file of another kind with a subtitle's name is not sent from this computer, and
    /// one that arrives from the room is not kept or handed to the player.
    #[test]
    fn what_is_not_subtitles_is_neither_sent_nor_kept() {
        let folder = std::env::temp_dir().join(format!("lamma-not-subtitles-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let other = folder.join("history.srt");
        std::fs::write(&other, r#"{"movies":[{"title":"A film","position":12.5}]}"#).unwrap();
        let refused = Subtitle::from_file(other.to_str().unwrap(), "You").map(|s| s.name);
        assert_eq!(refused, Err("That is not a subtitle file".to_string()));

        let pack = |content: &[u8]| {
            let mut packer = GzEncoder::new(Vec::new(), Compression::best());
            packer.write_all(content).unwrap();
            packer.finish().unwrap()
        };
        let mut inbox = Inbox::default();
        let kept = |id: u64| std::fs::read_dir(std::env::temp_dir().join("lamma-subtitles")).map_or(0, |files| files.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&format!("{id:016x}-"))).count());
        let list = inbox.add(0x51ab_0000_0000_0001, "Film.srt", 0, 1, pack(b"#EXTM3U\nhttp://example.invalid/a.mkv\n"), "x");
        assert_eq!(list.map(|shared| shared.map(|s| s.name)), Some(Err("A shared file was not subtitles, so it was not used".to_string())));
        assert_eq!(kept(0x51ab_0000_0000_0001), 0, "nothing was written for it");
        let real = inbox.add(0x51ab_0000_0000_0002, "Film.srt", 0, 1, pack(b"1\n00:00:01,000 --> 00:00:02,000\nHi\n"), "x").expect("complete").expect("subtitles");
        assert_eq!(kept(0x51ab_0000_0000_0002), 1);
        std::fs::remove_file(&real.path).ok();
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn nonsense_pieces_are_ignored() {
        let mut inbox = Inbox::default();
        assert!(inbox.add(1, "a.srt", 5, 2, vec![1], "x").is_none());
        assert!(inbox.add(1, "a.srt", 0, 0, vec![1], "x").is_none());
        assert!(inbox.add(1, "a.srt", 0, 1, vec![0; PIECE + 1], "x").is_none());
        let broken = inbox.add(2, "a.srt", 0, 1, vec![9, 9, 9], "x");
        assert!(matches!(broken, Some(Err(_))));
    }
    /// Shared subtitles are files in the temporary folder. However many arrive, only the
    /// newest few stay there.
    #[test]
    fn shared_subtitles_do_not_pile_up() {
        let folder = std::env::temp_dir().join(format!("lamma-test-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut last = PathBuf::new();
        for id in 0..60u64 {
            last = save_in(&folder, id, "film.srt", b"1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
            // (File times are coarse on some disks.)
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let kept = std::fs::read_dir(&folder).unwrap().count();
        let newest_is_there = last.exists();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(kept, KEPT, "{kept} shared subtitle files were left in the temporary folder");
        assert!(newest_is_there);
    }

}
