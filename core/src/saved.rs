//! The files Lamma keeps on this device (settings, history, friends, saved chat, moments,
//! last places, watch lists, what it knows about series): read and written so that
//! nothing saved is lost.
//!
//! - A file is written beside itself first and swapped in whole, so a crash or a full
//!   disk in the middle of a write leaves the one that was there.
//! - A file that cannot be read is never written over. It is set aside under its own name
//!   with `.damaged` after it, and a fresh one is started. Lamma does not read a set-aside
//!   copy again; it is there so that what was in it can be got back by hand.
//! - A number that is not a number has no word in these files: it is written as `null`.
//!   It is read back as 0, so one odd number never makes a whole file unreadable.
//! - What is saved is for the person it belongs to: on a Mac, on Linux and on a phone each
//!   file is closed to every other account on the device (on Windows a person's own
//!   folder already is).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

/// How many unreadable copies of one file are kept beside it. The first is never
/// replaced: it is the one that held the most.
const SET_ASIDE: usize = 3;

fn beside(file: &Path, more: &str) -> PathBuf {
    let mut name: OsString = file.file_name().unwrap_or_default().to_os_string();
    name.push(more);
    file.with_file_name(name)
}

fn set_aside_names(file: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    (1..=SET_ASIDE).map(|n| beside(file, &if n == 1 { ".damaged".to_string() } else { format!(".damaged-{n}") }))
}

/// Move a file that could not be read out of the way, so that nothing is written over it.
fn set_aside(file: &Path) {
    let to = set_aside_names(file).find(|name| !name.exists()).unwrap_or_else(|| set_aside_names(file).last().unwrap());
    let _ = std::fs::rename(file, to);
}

/// What the file holds. A file that is not there is the empty start; one that cannot be
/// read is set aside first (see the top of this file), and then it is the empty start too.
pub fn read<T: DeserializeOwned + Default>(file: &Path) -> T {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return T::default(),
        Err(_) => {
            set_aside(file);
            return T::default();
        }
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        set_aside(file);
        T::default()
    })
}

/// Start `file` empty, closed to every other account on the device from the moment it exists.
fn only_mine(file: &Path) -> std::io::Result<std::fs::File> {
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let made = how.open(file)?;
    // One that was already there keeps the rights it had, so it is closed here.
    close_to_others(file);
    Ok(made)
}

/// Close a file that is already there to every other account. Where a disk has no such
/// rights (a memory card, say) nothing happens.
fn close_to_others(file: &Path) {
    #[cfg(unix)]
    let _ = std::fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    #[cfg(not(unix))]
    let _ = file;
}

/// Write the file whole: beside itself first, then swapped in.
pub fn write<T: Serialize + ?Sized>(file: &Path, what: &T) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let side = beside(file, ".new");
    only_mine(&side)?.write_all(&serde_json::to_vec_pretty(what)?)?;
    std::fs::rename(side, file)
}

/// This person's own secret in `file` (the key their friends know them by): read it, or
/// make it the first time. A file that holds something else is left alone and gives nothing.
pub fn secret(file: &Path) -> Option<[u8; 32]> {
    if let Ok(bytes) = std::fs::read(file) {
        close_to_others(file);
        return <[u8; 32]>::try_from(bytes.as_slice()).ok();
    }
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let fresh: [u8; 32] = rand::random();
    only_mine(file).and_then(|mut made| made.write_all(&fresh)).ok().map(|()| fresh)
}

/// Remove what was set aside from this file. For when its owner erases what it holds:
/// erased means the set-aside copies too.
pub fn forget_set_aside(file: &Path) {
    for name in set_aside_names(file) {
        let _ = std::fs::remove_file(name);
    }
}

/// Remove the file and what was set aside from it.
pub fn forget(file: &Path) {
    let _ = std::fs::remove_file(file);
    forget_set_aside(file);
}

/// For a number in a saved file, as `#[serde(deserialize_with = "crate::saved::number")]`:
/// `null` (how a number that is not a number gets written) reads as 0. Between apps the
/// messages are not written this way, and there this reads exactly as it always did.
pub fn number<'de, D: Deserializer<'de>, N: Deserialize<'de> + Default>(from: D) -> Result<N, D::Error> {
    if from.is_human_readable() { Ok(Option::<N>::deserialize(from)?.unwrap_or_default()) } else { N::deserialize(from) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key friends know this person by, and everything else that is saved, can be read
    /// by this person's account only: also a file that an older Lamma left open to others.
    #[cfg(unix)]
    #[test]
    fn what_is_saved_is_closed_to_other_accounts() {
        use std::os::unix::fs::PermissionsExt;
        let open_to = |file: &Path| std::fs::metadata(file).unwrap().permissions().mode() & 0o077;
        let open_it = |file: &Path| std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let folder = folder("mine");
        let (key, chat) = (folder.join("network-key"), folder.join("chat.json"));
        let first = secret(&key).unwrap();
        assert_eq!(open_to(&key), 0, "other accounts on this computer can read the key");
        // The same key next time, and one that was open to others is closed.
        open_it(&key);
        assert_eq!(secret(&key), Some(first));
        assert_eq!(open_to(&key), 0, "a key from an older Lamma stayed open to other accounts");
        // A file that is not a key gives nothing and is not written over.
        std::fs::write(&key, b"not a key").unwrap();
        assert_eq!(secret(&key), None);
        assert_eq!(std::fs::read(&key).unwrap(), b"not a key");
        write(&chat, &vec!["a line"]).unwrap();
        assert_eq!(open_to(&chat), 0, "other accounts on this computer can read what is saved");
        open_it(&chat);
        write(&chat, &vec!["a line", "another"]).unwrap();
        assert_eq!(open_to(&chat), 0);
        assert_eq!(read::<Vec<String>>(&chat), ["a line", "another"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
    struct Kept {
        words: String,
        #[serde(deserialize_with = "number")]
        time: f64,
        #[serde(deserialize_with = "number")]
        stars: f32,
    }

    fn folder(tag: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lamma-saved-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn what_is_written_is_read_back() {
        let folder = folder("plain");
        let file = folder.join("deep").join("kept.json");
        assert_eq!(read::<Kept>(&file), Kept::default());
        let kept = Kept { words: "salam".into(), time: 12.5, stars: 7.5 };
        write(&file, &kept).unwrap();
        assert_eq!(read::<Kept>(&file), kept);
        // Nothing but the file itself is left in the folder.
        let names: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["kept.json"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A number that is not a number costs that number, never the file.
    #[test]
    fn a_number_that_is_not_one_reads_as_nothing() {
        let folder = folder("numbers");
        let file = folder.join("kept.json");
        write(&file, &Kept { words: "still here".into(), time: f64::NAN, stars: f32::INFINITY }).unwrap();
        assert_eq!(read::<Kept>(&file), Kept { words: "still here".into(), time: 0.0, stars: 0.0 });
        assert!(!beside(&file, ".damaged").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The same struct sent between apps reads its numbers exactly as before.
    #[test]
    fn between_apps_a_number_is_read_as_it_always_was() {
        #[derive(Serialize, Deserialize, Debug, PartialEq)]
        struct Plain {
            words: String,
            time: f64,
            stars: f32,
        }
        let plain = Plain { words: "salam".into(), time: 12.5, stars: 7.5 };
        let bytes = postcard::to_stdvec(&plain).unwrap();
        let kept: Kept = postcard::from_bytes(&bytes).unwrap();
        assert_eq!((kept.words.as_str(), kept.time, kept.stars), ("salam", 12.5, 7.5));
        assert_eq!(postcard::to_stdvec(&kept).unwrap(), bytes);
        // "Not a number" travels as itself there, and is for the receiver to refuse.
        let odd = postcard::to_stdvec(&Plain { words: String::new(), time: f64::NAN, stars: 0.0 }).unwrap();
        assert!(postcard::from_bytes::<Kept>(&odd).unwrap().time.is_nan());
    }

    /// A file that cannot be read is moved out of the way, never written over.
    #[test]
    fn a_file_that_cannot_be_read_is_set_aside() {
        let folder = folder("damaged");
        let file = folder.join("kept.json");
        std::fs::create_dir_all(&folder).unwrap();
        for (round, text) in ["first, the one that matters", "second", "third", "fourth"].iter().enumerate() {
            std::fs::write(&file, text).unwrap();
            assert_eq!(read::<Kept>(&file), Kept::default(), "round {round}");
            assert!(!file.exists());
            write(&file, &Kept { words: "fresh".into(), time: 1.0, stars: 1.0 }).unwrap();
            assert_eq!(read::<Kept>(&file).words, "fresh");
        }
        // Three are kept; the first of them is never the one replaced.
        assert_eq!(std::fs::read_to_string(beside(&file, ".damaged")).unwrap(), "first, the one that matters");
        assert_eq!(std::fs::read_to_string(beside(&file, ".damaged-2")).unwrap(), "second");
        assert_eq!(std::fs::read_to_string(beside(&file, ".damaged-3")).unwrap(), "fourth");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4);
        // Erased by its owner: the set-aside copies go too.
        forget(&file);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
