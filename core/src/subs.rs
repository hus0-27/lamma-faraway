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

fn save(id: u64, name: &str, content: &[u8]) -> Result<PathBuf, String> {
    let folder = std::env::temp_dir().join("lamma-subtitles");
    std::fs::create_dir_all(&folder).map_err(|e| format!("Could not save the subtitles: {e}"))?;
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

    #[test]
    fn nonsense_pieces_are_ignored() {
        let mut inbox = Inbox::default();
        assert!(inbox.add(1, "a.srt", 5, 2, vec![1], "x").is_none());
        assert!(inbox.add(1, "a.srt", 0, 0, vec![1], "x").is_none());
        assert!(inbox.add(1, "a.srt", 0, 1, vec![0; PIECE + 1], "x").is_none());
        let broken = inbox.add(2, "a.srt", 0, 1, vec![9, 9, 9], "x");
        assert!(matches!(broken, Some(Err(_))));
    }
}
