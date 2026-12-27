//! Knowing which movie a file is: a fingerprint to compare copies between
//! friends, and a readable title taken from the file name.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

const CHUNK: u64 = 1024 * 1024;

/// How to open a film that has an address instead of a path. Android lends films out as
/// "content://…" addresses that only Android can open, so the phone app brings its own way.
/// Mac and Windows never set this, and open every film by its path.
static OPEN_ADDRESS: OnceLock<fn(&str) -> std::io::Result<File>> = OnceLock::new();

/// Say, once as the app starts, how addresses are opened. Each call has to give a newly opened
/// file: the player and several friends read the same film at different places.
///
/// An address ends in "#/" and the film's own name ("content://…/82#/Show S01E02.mkv"), so
/// whatever reads a film's name off its path reads it off an address too.
pub fn open_addresses_with(open: fn(&str) -> std::io::Result<File>) {
    let _ = OPEN_ADDRESS.set(open);
}

pub fn is_address(path: &str) -> bool {
    path.starts_with("content://")
}

/// Open a film for reading, wherever it is kept.
pub fn open_film(path: &str) -> std::io::Result<File> {
    match OPEN_ADDRESS.get() {
        Some(open) if is_address(path) => open(path),
        _ => File::open(path),
    }
}

/// What someone is told when the file they chose is not a film.
pub const NOT_A_FILM: &str = "That is not a film";
/// What someone is told when what was fetched as the room's film is not one.
pub const NOT_A_FILM_FETCHED: &str = "What arrived is not a film, so it was not kept";

/// Why a chosen file was not opened, in words for the person who chose it.
pub fn why_not(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::InvalidData { NOT_A_FILM.into() } else { format!("Could not open that file: {error}") }
}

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
        if !can_be_a_film(&start_of(path)?) {
            // Text, or a list of other files and addresses: never handed to the player.
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, NOT_A_FILM));
        }
        let (size, fingerprint) = fingerprint(path)?;
        Ok(Self { path: path.to_string(), name, size, fingerprint })
    }
}

/// How much of a file's start is looked at to tell whether it can be a film.
pub const START: usize = 1024;

/// The first bytes of a film, wherever it is kept.
pub fn start_of(path: &str) -> std::io::Result<Vec<u8>> {
    let mut start = Vec::new();
    open_film(path)?.take(START as u64).read_to_end(&mut start)?;
    Ok(start)
}

/// The words a list of other files or addresses begins with, in the kinds a player knows.
const LISTS: [&str; 16] = ["#EXTM3U", "#EXT-X-", "[playlist]", "# mpv EDL", "mpv EDL", "ffconcat", "<?xml", "<MPD", "<smil", "<asx", "<playlist", "<!DOCTYPE", "<html", "[Reference]", "[InternetShortcut]", "v=0"];

/// Whether the file is a list of other files or addresses to open, by how it begins.
pub fn names_other_files(start: &[u8]) -> bool {
    let start = &start[..start.len().min(START)];
    let text = start.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(start).trim_ascii_start();
    LISTS.iter().any(|word| text.len() >= word.len() && text[..word.len()].eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether these bytes read as plain text: letters and line ends, nothing a film's first
/// bytes are made of.
fn reads_as_text(start: &[u8]) -> bool {
    if start.starts_with(&[0xFF, 0xFE]) || start.starts_with(&[0xFE, 0xFF]) {
        return true; // text in two-byte letters says so with these
    }
    let text = match std::str::from_utf8(start) {
        Ok(text) => text,
        // The look stops somewhere, and may stop in the middle of a letter.
        Err(error) if error.error_len().is_none() => std::str::from_utf8(&start[..error.valid_up_to()]).unwrap_or_default(),
        Err(_) => return false,
    };
    text.chars().all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'))
}

/// Whether a file that starts like this can be a film. A film is never text: a list of
/// other files or addresses, a web page or a script is not handed to the player, whatever
/// the file is called. (Every kind of video file has bytes in its first lines that no text has.)
pub fn can_be_a_film(start: &[u8]) -> bool {
    let start = &start[..start.len().min(START)];
    !(names_other_files(start) || reads_as_text(start))
}

/// A short code that is the same for identical files, whatever they are
/// called. Reading a whole movie would take too long, so this mixes the file
/// size with three one-megabyte samples: the start, the middle and the end.
pub fn fingerprint(path: &str) -> std::io::Result<(u64, String)> {
    let mut file = open_film(path)?;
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

/// "5.1 MB/s" from bytes a second; slow lines in KB, and nothing when nothing comes.
pub fn speed_text(rate: f64) -> String {
    match rate {
        r if r >= 1e6 => format!("{:.1} MB/s", r / 1e6),
        r if r >= 1e3 => format!("{:.0} KB/s", r / 1e3),
        _ => String::new(),
    }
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

    /// A film is never text, whatever the file is called; and a list of other files is
    /// known by how it begins, even with bytes in it that no text has.
    #[test]
    fn text_is_not_a_film() {
        let films: [&[u8]; 9] = [
            &[0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81, 0x01, 0x42, 0xF7, 0x81, 0x01],  // mkv, webm
            b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2avc1mp41",                                // mp4, mov
            b"RIFF\x24\xf0\x0f\x00AVI LIST\x14\x01\0\0hdrlavih8\0\0\0",                      // avi
            &[0x47, 0x40, 0x00, 0x10, 0x00, 0x00, 0xB0, 0x0D, 0x00, 0x01, 0xC1, 0x00, 0x00],  // ts
            &[0x00, 0x00, 0x01, 0xBA, 0x44, 0x00, 0x04, 0x00, 0x04, 0x01],                    // mpg
            b"FLV\x01\x05\0\0\0\x09\0\0\0\0",                                              // flv
            &[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA],        // wmv
            b"OggS\0\x02\0\0\0\0\0\0\0\0",                                                  // ogv
            &[7u8; 1024],                                                                     // what these tests call a film
        ];
        for film in films {
            assert!(can_be_a_film(film), "{film:02x?}");
        }
        let not_films = [
            "",
            "#EXTM3U\nhttp://example.invalid/a.mkv\n",
            "\u{feff}#EXTM3U\r\nC:\\Films\\a.mkv\r\n",
            "  \n#extm3u\n#EXT-X-TARGETDURATION:10\n",
            "[playlist]\nFile1=http://example.invalid/a\n",
            "# mpv EDL v0\n/etc/hostname\n",
            "ffconcat version 1.0\nfile 'a.mkv'\n",
            "<?xml version=\"1.0\"?><MPD></MPD>",
            "<html><body>a page</body></html>",
            "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\n",
            "FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n",
            "1\n00:00:01,000 --> 00:00:02,000\nسطر\n",
            "#!/bin/sh\necho\n",
            "just some words, cut in the middle of a lett\u{e9}",
        ];
        for text in not_films {
            assert!(!can_be_a_film(text.as_bytes()), "{text:?}");
            // The same with something after it that no text has.
            let mut bent = text.as_bytes().to_vec();
            bent.extend_from_slice(b"\n#\x01\x00\xff\n");
            assert!(text.is_empty() || !names_other_files(text.as_bytes()) || !can_be_a_film(&bent), "{text:?}");
        }
        assert!(!can_be_a_film(&"just some words, cut in the middle of a lett\u{e9}".as_bytes()[..45]));
        assert!(!can_be_a_film(b"\xff\xfe#\0E\0X\0T\0M\03\0U\0"), "text in two-byte letters");
        // Only the start is looked at: a film may have any words further in.
        let mut film = vec![0x1A, 0x45, 0xDF, 0xA3, 0x00];
        film.extend_from_slice(b"a title that says #EXTM3U and <MPD");
        assert!(can_be_a_film(&film));
    }

    #[test]
    fn a_film_that_is_text_is_not_opened() {
        let folder = std::env::temp_dir().join(format!("lamma-not-a-film-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let list = folder.join("Film.mkv");
        std::fs::write(&list, "#EXTM3U\nhttp://example.invalid/a.mkv\n").unwrap();
        let film = folder.join("Real.mkv");
        std::fs::write(&film, vec![7u8; 5000]).unwrap();
        let refused = LocalFile::open(list.to_str().unwrap()).map(|f| f.name);
        let opened = LocalFile::open(film.to_str().unwrap()).map(|f| f.size);
        let missing = LocalFile::open(folder.join("Gone.mkv").to_str().unwrap()).map(|f| f.name);
        std::fs::remove_dir_all(&folder).ok();
        // The person who chose it is told what is wrong with it, in plain words.
        assert_eq!(refused.as_ref().map_err(why_not), Err("That is not a film".to_string()));
        let said = missing.as_ref().map_err(why_not).unwrap_err();
        assert!(said.starts_with("Could not open that file: ") && !said.contains("not a film"), "{said}");
        assert_eq!(refused.map_err(|e| e.kind()), Err(std::io::ErrorKind::InvalidData));
        assert_eq!(opened.unwrap(), 5000);
    }

    #[test]
    fn a_film_with_an_address_opens_and_keeps_its_name() {
        // Stands in for Android: the address leads to a file this test wrote.
        fn kept() -> std::path::PathBuf {
            std::env::temp_dir().join(format!("lamma-address-{}", std::process::id()))
        }
        std::fs::write(kept(), vec![7u8; 3_000_000]).unwrap();
        open_addresses_with(|address| if address.starts_with("content://films/82#") { File::open(kept()) } else { Err(std::io::ErrorKind::NotFound.into()) });
        let address = "content://films/82#/The Long Ridge S01E02.mkv";
        let film = LocalFile::open(address).unwrap();
        assert_eq!((film.path.as_str(), film.name.as_str(), film.size), (address, "The Long Ridge S01E02.mkv", 3_000_000));
        assert_eq!(film.fingerprint, fingerprint(kept().to_str().unwrap()).unwrap().1, "a path still opens as a path");
        let episode = crate::shows::parse(Path::new(address)).unwrap();
        assert_eq!((episode.show.as_str(), episode.season, episode.episode), ("The Long Ridge", Some(1), 2));
        assert!(LocalFile::open("content://films/gone#/Film.mkv").is_err());
        std::fs::remove_file(kept()).ok();
    }
}
