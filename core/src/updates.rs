//! New versions: hearing about one, fetching it, and putting it in place of this one.
//!
//! The website says what the newest release is (`/api/release`) and hands out the files
//! (`/get/<kind>`), so this works whether or not the code on GitHub is private. A download is
//! kept only if its SHA-256 is the one GitHub published for that file.
//!
//! Nothing is replaced while Lamma runs. `Ready::install` is called on the way out: it starts a
//! small helper (the Windows installer, or a few lines of shell on a Mac) that waits for Lamma to
//! close, swaps the app and opens it again. On a phone Android itself installs `Ready::file`.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long after opening the first question is asked, and how often after that.
pub const FIRST_LOOK: Duration = Duration::from_secs(4);
pub const LOOK_AGAIN: Duration = Duration::from_secs(6 * 3600);

/// No release of Lamma comes near this; a longer answer is not one of ours.
const LARGEST: u64 = 600 * 1024 * 1024;

pub fn site() -> String {
    // Tests answer from this computer.
    std::env::var("LAMMA_UPDATES").unwrap_or_else(|_| "https://lamma-faraway.vercel.app".into())
}

/// The page to send someone to when Lamma cannot replace itself.
pub fn download_page() -> String {
    format!("{}/download", site())
}

/// Which of the website's files replaces this app, if any.
pub fn kind() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("mac-arm")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("mac-intel")
    } else if cfg!(all(target_os = "android", target_arch = "aarch64")) {
        Some("android")
    } else if cfg!(target_os = "linux") && std::env::var_os("LAMMA_UPDATES").is_some() {
        Some("windows") // only to look at the screens in a test
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    /// What is new, one short line each.
    pub notes: Vec<String>,
    pub size: u64,
    pub sha256: String,
    pub kind: &'static str,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    notes: Vec<String>,
    files: HashMap<String, Listed>,
}

#[derive(Deserialize)]
struct Listed {
    version: Option<String>,
    size: u64,
    sha256: Option<String>,
}

/// "0.10.2" as numbers, so that 0.10 comes after 0.9.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let all = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(all)
}

pub fn is_newer(theirs: &str, mine: &str) -> bool {
    matches!((numbers(theirs), numbers(mine)), (Some(a), Some(b)) if a > b)
}

/// What the website's answer means for this computer.
fn read_answer(answer: &str, kind: &'static str, mine: &str) -> Result<Option<Update>, String> {
    let answer: Answer = serde_json::from_str(answer).map_err(|_| "The list of versions could not be read".to_string())?;
    let Some(file) = answer.files.get(kind) else { return Ok(None) };
    let (Some(version), Some(sha256)) = (&file.version, &file.sha256) else { return Ok(None) };
    let proper = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
    if !is_newer(version, mine) || !proper || file.size == 0 || file.size > LARGEST {
        return Ok(None);
    }
    let notes = answer.notes.iter().map(|n| n.trim().chars().take(140).collect::<String>()).filter(|n| !n.is_empty()).take(4).collect();
    Ok(Some(Update { version: version.trim_start_matches('v').to_string(), notes, size: file.size, sha256: sha256.to_ascii_lowercase(), kind }))
}

/// Ask whether there is a version newer than `mine`. Waits for the answer: call it from a thread.
pub fn look(mine: &str) -> Result<Option<Update>, String> {
    let Some(kind) = kind() else { return Ok(None) };
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
    let answer = agent.get(&format!("{}/api/release", site())).call().map_err(explain)?.into_string().map_err(|_| "The answer stopped halfway".to_string())?;
    read_answer(&answer, kind, mine)
}

fn explain(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(..) => "The download isn't available right now. Try again later.".into(),
        ureq::Error::Transport(_) => "Couldn't reach Lamma's website. Check your internet and try again.".into(),
    }
}

/// Where downloads wait. Not in the data folder: this can be thrown away at any time.
/// (The phone app says where its cache is with XDG_CACHE_HOME.)
fn folder() -> Result<PathBuf, String> {
    let folder = match std::env::var_os("LAMMA_DATA") {
        Some(data) => PathBuf::from(data),
        None => dirs::cache_dir().ok_or("There is nowhere to keep the download")?.join("Lamma Faraway"),
    }
    .join("update");
    std::fs::create_dir_all(&folder).map_err(|_| "The download could not be saved on this computer".to_string())?;
    Ok(folder)
}

/// Throw away what an earlier update left behind.
pub fn tidy() {
    if let Ok(folder) = folder() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// A new version, fetched and checked, waiting for Lamma to close.
#[derive(Clone, Debug)]
pub struct Ready {
    pub version: String,
    file: PathBuf,
    /// The new app itself, already unpacked (Mac).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    unpacked: Option<PathBuf>,
}

impl Ready {
    /// The checked file, for a system that installs it itself (Android).
    pub fn file(&self) -> &Path {
        &self.file
    }
}

/// Fetch `update`, telling `progress` how far it is (0 to 1). Call it from a thread.
pub fn fetch(update: &Update, progress: impl Fn(f32)) -> Result<Ready, String> {
    can_replace()?;
    let name = match update.kind {
        "windows" => "Lamma-Faraway-Setup.exe",
        "android" => "Lamma-Faraway.apk",
        _ => "Lamma-Faraway.dmg",
    };
    let file = folder()?.join(name);
    // No limit on the whole download, which can be slow; only on silence.
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).redirects(5).build();
    let answer = agent.get(&format!("{}/get/{}", site(), update.kind)).call().map_err(explain)?;
    save_checked(answer.into_reader(), &file, update, progress)?;
    let unpacked = unpack(&file)?;
    Ok(Ready { version: update.version.clone(), file, unpacked })
}

/// Write the download to `file`, and keep it only if it is exactly the published one.
fn save_checked(from: impl Read, file: &Path, update: &Update, progress: impl Fn(f32)) -> Result<(), String> {
    let result = (|| {
        let disk = |_| "The download could not be saved. Is the disk full?".to_string();
        let mut out = std::fs::File::create(file).map_err(disk)?;
        let mut from = from.take(update.size + 1);
        let mut sum = Sha256::new();
        let mut piece = vec![0u8; 128 * 1024];
        let mut have = 0u64;
        loop {
            let n = from.read(&mut piece).map_err(|_| "The download was interrupted. Try again.".to_string())?;
            if n == 0 {
                break;
            }
            sum.update(&piece[..n]);
            out.write_all(&piece[..n]).map_err(disk)?;
            have += n as u64;
            progress((have as f32 / update.size as f32).min(1.0));
        }
        out.sync_all().map_err(disk)?;
        let sum = data_encoding::HEXLOWER.encode(&sum.finalize());
        if have != update.size || sum != update.sha256 {
            return Err("The download didn't arrive whole, so it was thrown away. Try again.".to_string());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(file);
    }
    result
}

// --- Windows: the installer runs over the app, in the folder it is already in ---

/// Whether this copy of Lamma is one that can be replaced, checked before fetching anything.
#[cfg(windows)]
fn can_replace() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    // A program run from the code's own folder is not an installed Lamma.
    if me.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lamma Faraway.exe")) { Ok(()) } else { Err("This copy of Lamma can't update itself.".into()) }
}

#[cfg(windows)]
fn unpack(_: &Path) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(windows)]
impl Ready {
    /// Hand over to the installer. Lamma must close right after this.
    pub fn install(&self) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        let home = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).ok_or("Lamma could not find its own folder")?;
        let mut setup = std::process::Command::new(&self.file);
        setup.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/NORESTARTAPPLICATIONS"]);
        // The unzipped folder, which was never installed, stays where it is and gets no new shortcut.
        if !home.join("unins000.exe").exists() {
            setup.arg("/MERGETASKS=!desktopicon");
        }
        // Written out by hand: the installer wants the quotes after the equals sign.
        setup.raw_arg(format!("/DIR=\"{}\"", home.display()));
        setup.raw_arg(format!("/LOG=\"{}\"", self.file.with_file_name("setup-log.txt").display()));
        setup.spawn().map(|_| ()).map_err(|e| format!("The installer could not start ({e})"))
    }
}

// --- Mac: the new app is unpacked beside the download, then takes the old one's place ---

/// The .app this program runs from.
#[cfg(target_os = "macos")]
fn my_app() -> Option<PathBuf> {
    std::env::current_exe().ok()?.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

#[cfg(target_os = "macos")]
fn can_replace() -> Result<(), String> {
    let app = my_app().ok_or("This copy of Lamma can't update itself.")?;
    // Opened from the disk image, or from Downloads (macOS then runs a hidden read-only copy).
    if app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/") {
        return Err("Move Lamma to your Applications folder first, then update.".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let out = std::process::Command::new(program).args(args).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

#[cfg(target_os = "macos")]
fn unpack(dmg: &Path) -> Result<Option<PathBuf>, String> {
    let place = dmg.parent().ok_or("no folder")?;
    let (disk, new) = (place.join("disk"), place.join("new").join("Lamma Faraway.app"));
    let _ = std::fs::remove_dir_all(place.join("new"));
    for folder in [&disk, &place.join("new")] {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    run("/usr/bin/hdiutil", &["attach".as_ref(), "-nobrowse".as_ref(), "-readonly".as_ref(), "-noautoopen".as_ref(), "-mountpoint".as_ref(), disk.as_os_str(), dmg.as_os_str()]).map_err(|_| "The new version could not be opened.".to_string())?;
    let copied = run("/usr/bin/ditto", &[disk.join("Lamma Faraway.app").as_os_str(), new.as_os_str()]);
    let _ = run("/usr/bin/hdiutil", &["detach".as_ref(), disk.as_os_str(), "-force".as_ref()]);
    copied.map_err(|_| "The new version could not be unpacked.".to_string())?;
    // Whole and unchanged since it was built.
    run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), new.as_os_str()]).map_err(|_| "The new version arrived damaged.".to_string())?;
    Ok(Some(new))
}

/// Wait for Lamma to close, swap the apps, open the new one. If macOS does not allow the swap, the
/// old app is put back and the disk image opens, to drag it over by hand.
#[cfg(any(target_os = "macos", test))]
const SWAP: &str = r#"
pid="$1"; app="$2"; new="$3"; dmg="$4"; old="$(dirname "$dmg")/old.app"; open="${LAMMA_OPEN:-/usr/bin/open}"
n=0; while kill -0 "$pid" 2>/dev/null && [ $n -lt 150 ]; do sleep 0.2; n=$((n+1)); done
rm -rf "$old"
if mv "$app" "$old"; then
  if mv "$new" "$app"; then rm -rf "$old" "$dmg"; "$open" "$app"; exit 0; fi
  rm -rf "$app"; mv "$old" "$app"
fi
"$open" "$app"; "$open" "$dmg"
"#;

#[cfg(target_os = "macos")]
impl Ready {
    /// Leave the swap to a helper. Lamma must close right after this.
    pub fn install(&self) -> Result<(), String> {
        use std::os::unix::process::CommandExt;
        let app = my_app().ok_or("Lamma could not find itself")?;
        let new = self.unpacked.as_ref().ok_or("The new version is missing")?;
        std::process::Command::new("/bin/sh")
            .args(["-c", SWAP, "lamma-update"])
            .arg(std::process::id().to_string())
            .args([app.as_os_str(), new.as_os_str(), self.file.as_os_str()])
            .process_group(0) // outlives Lamma
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

// --- Elsewhere there is nothing to replace yet ---

#[cfg(not(any(windows, target_os = "macos")))]
fn can_replace() -> Result<(), String> {
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn unpack(_: &Path) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Ready {
    pub fn install(&self) -> Result<(), String> {
        Err(format!("{} can't be installed from here", self.file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"; // of "abc"

    fn abc() -> Update {
        Update { version: "0.3.0".into(), notes: vec![], size: 3, sha256: SUM.into(), kind: "windows" }
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("latest", "0.2.0"));
    }

    #[test]
    fn only_a_newer_checked_file_for_this_computer_is_an_update() {
        let answer = |version: &str, sum: &str| format!(r#"{{"version":"v9.0.0","macMin":"15","notes":[" One ","","Two"],"files":{{"windows":{{"version":{version},"size":3,"sha256":{sum}}}}}}}"#);
        let sum = format!("\"{SUM}\"");
        let found = read_answer(&answer("\"0.3.0\"", &sum), "windows", "0.2.0").unwrap().unwrap();
        assert_eq!((found.version.as_str(), found.notes), ("0.3.0", vec!["One".to_string(), "Two".to_string()]));
        assert_eq!(read_answer(&answer("\"0.2.0\"", &sum), "windows", "0.2.0"), Ok(None));
        // The Mac's build may come later than the Windows one: nothing to say there yet.
        assert_eq!(read_answer(&answer("\"0.3.0\"", &sum), "mac-arm", "0.2.0"), Ok(None));
        // A file without a published sum, or without a version of its own, is left alone.
        assert_eq!(read_answer(&answer("\"0.3.0\"", "null"), "windows", "0.2.0"), Ok(None));
        assert_eq!(read_answer(&answer("null", &sum), "windows", "0.2.0"), Ok(None));
        assert!(read_answer("<html>", "windows", "0.2.0").is_err());
    }

    #[test]
    fn a_download_is_kept_only_when_it_is_the_published_one() {
        let folder = std::env::temp_dir().join(format!("lamma-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("setup.exe");
        assert!(save_checked(&b"abc"[..], &file, &abc(), |_| {}).is_ok());
        assert_eq!(std::fs::read(&file).unwrap(), b"abc");
        for wrong in [&b"abd"[..], b"ab", b"abcd"] {
            assert!(save_checked(wrong, &file, &abc(), |_| {}).is_err());
            assert!(!file.exists());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The new version has its own lines in NEWS.md, which friends read before updating.
    #[test]
    fn this_version_has_its_news() {
        let news = include_str!("../../NEWS.md");
        let cargo = include_str!("../../Cargo.toml");
        let version = cargo.lines().find_map(|l| l.strip_prefix("version = \"")).unwrap().trim_end_matches('"');
        let first = news.lines().find_map(|l| l.strip_prefix("## ")).unwrap().trim();
        assert_eq!(first, version, "NEWS.md must start with the version in Cargo.toml");
        assert!(news.split("## ").nth(1).unwrap().lines().any(|l| l.starts_with("- ")), "say what is new");
    }

    /// The Mac's swap, with folders standing in for the apps.
    #[cfg(unix)]
    #[test]
    fn the_swap_replaces_the_app_or_leaves_the_old_one() {
        let base = std::env::temp_dir().join(format!("lamma swap test {}", std::process::id()));
        let swap = |app: &Path, new: &Path, dmg: &Path| {
            // A pid that has already ended.
            let mut gone = std::process::Command::new("true").spawn().unwrap();
            gone.wait().unwrap();
            let out = std::process::Command::new("sh").args(["-c", SWAP, "x"]).arg(gone.id().to_string()).args([app, new, dmg]).env("LAMMA_OPEN", "echo").output().unwrap();
            String::from_utf8(out.stdout).unwrap()
        };
        let write = |path: &Path, words: &str| {
            std::fs::create_dir_all(path).unwrap();
            std::fs::write(path.join("version"), words).unwrap();
        };
        let (app, place) = (base.join("Applications/Lamma Faraway.app"), base.join("update"));
        let (new, dmg) = (place.join("new/Lamma Faraway.app"), place.join("Lamma.dmg"));
        write(&app, "old");
        write(&new, "new");
        std::fs::write(&dmg, "").unwrap();
        assert_eq!(swap(&app, &new, &dmg).trim(), app.to_string_lossy());
        assert_eq!(std::fs::read_to_string(app.join("version")).unwrap(), "new");
        // Nothing to put in its place: the app that was there is still there, and the image opens.
        std::fs::write(&dmg, "").unwrap();
        let opened = swap(&app, &new, &dmg);
        assert_eq!(std::fs::read_to_string(app.join("version")).unwrap(), "new");
        assert!(opened.contains("Lamma.dmg"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
