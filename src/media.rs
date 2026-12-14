//! Knowing which movie a file is: a fingerprint to compare copies between
//! friends, and a readable title taken from the file name.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const CHUNK: u64 = 1024 * 1024;

/// The video file open on this computer.
pub struct LocalFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub fingerprint: String,
}

impl LocalFile {
    pub fn open(path: &str) -> std::io::Result<Self> {
        let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
        let (size, fingerprint) = fingerprint(path)?;
        Ok(Self { path: path.to_string(), name, size, fingerprint })
    }
}

/// A short code that is the same for identical files, whatever they are
/// called. Reading a whole movie would take too long, so this mixes the file
/// size with three one-megabyte samples: the start, the middle and the end.
pub fn fingerprint(path: &str) -> std::io::Result<(u64, String)> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size.to_le_bytes());
    let mut buffer = vec![0u8; CHUNK as usize];
    let starts = [0, (size / 2).saturating_sub(CHUNK / 2), size.saturating_sub(CHUNK)];
    for start in starts {
        file.seek(SeekFrom::Start(start))?;
        let mut filled = 0;
        while filled < buffer.len() {
            match file.read(&mut buffer[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        hasher.update(&buffer[..filled]);
    }
    let hex = hasher.finalize().to_hex();
    Ok((size, format!("{}-{}", &hex[..4], &hex[4..8])))
}

/// "Movie.Name.2019.1080p.BluRay.x264.mkv" becomes "Movie Name (2019)".
pub fn title_from_name(name: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if ext.len() <= 4 && !stem.is_empty() => stem,
        _ => name,
    };
    let spaced = stem.replace(['.', '_'], " ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let year_of = |word: &str| {
        let digits = word.trim_matches(|c| "()[]".contains(c));
        (digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()) && ("1900"..="2099").contains(&digits)).then(|| digits.to_string())
    };
    let is_tag = |word: &str| {
        let w = word.to_ascii_lowercase();
        ["2160p", "1080p", "720p", "480p", "bluray", "brrip", "webrip", "web-dl", "web", "hdrip", "dvdrip", "x264", "x265", "h264", "h265", "hevc", "hdr"].contains(&w.as_str())
    };
    // The title ends at the release year, or failing that at the first quality tag.
    let mut title: Vec<&str> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        if i > 0 {
            if let Some(year) = year_of(word) {
                return format!("{} ({year})", title.join(" "));
            }
            if is_tag(word) {
                break;
            }
        }
        title.push(word);
    }
    while title.last().is_some_and(|w| *w == "-") {
        title.pop();
    }
    title.join(" ")
}

/// Split "Movie Name (2019)" into the name and the year.
pub fn split_year(title: &str) -> (&str, Option<&str>) {
    match title.rsplit_once(" (") {
        Some((name, rest)) if rest.len() == 5 && rest.ends_with(')') && rest[..4].chars().all(|c| c.is_ascii_digit()) => (name, Some(&rest[..4])),
        _ => (title, None),
    }
}

pub fn size_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", bytes as f64 / 1e6) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(title_from_name("What's Inside (2024) - uFlix.mkv"), "What's Inside (2024)");
        assert_eq!(title_from_name("Movie.Name.2019.1080p.BluRay.x264.mkv"), "Movie Name (2019)");
        assert_eq!(title_from_name("Some_Show.720p.WEB.mp4"), "Some Show");
        assert_eq!(title_from_name("holiday video.mp4"), "holiday video");
        assert_eq!(title_from_name("2001.A.Space.Odyssey.1968.mkv"), "2001 A Space Odyssey (1968)");
        assert_eq!(split_year("Movie Name (2019)"), ("Movie Name", Some("2019")));
        assert_eq!(split_year("holiday video"), ("holiday video", None));
    }

    #[test]
    fn same_content_same_fingerprint_whatever_the_name() {
        let dir = std::env::temp_dir().join(format!("lamma-fp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let content: Vec<u8> = (0..5_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
        let (a, b, c) = (dir.join("a.mkv"), dir.join("renamed copy.mkv"), dir.join("other.mkv"));
        std::fs::write(&a, &content).unwrap();
        std::fs::write(&b, &content).unwrap();
        let mut changed = content.clone();
        *changed.last_mut().unwrap() ^= 1;
        std::fs::write(&c, &changed).unwrap();
        let fp = |p: &std::path::Path| fingerprint(p.to_str().unwrap()).unwrap().1;
        assert_eq!(fp(&a), fp(&b));
        assert_ne!(fp(&a), fp(&c));
        std::fs::remove_dir_all(&dir).ok();
    }
}
