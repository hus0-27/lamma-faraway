//! New versions: hearing about one, fetching it, and putting it in place of this one.
//!
//! The website says what the newest release is (`/api/release`) and hands out the files
//! (`/get/<kind>`). What it says counts only under a seal: the list of files, with each one's
//! size and SHA-256, signed on Hussam's Mac with a key that is on no server
//! (`scripts/seal-release.sh`). The public halves of his two keys are in `release-keys.txt`. A
//! download is kept only if it is exactly a file from a sealed list, wherever it came from.
//!
//! Nothing is replaced while Lamma runs. `Ready::install` is called on the way out: it starts a
//! small helper (the Windows installer, or a few lines of shell on a Mac) that waits for Lamma to
//! close, swaps the app and opens it again. On a phone Android itself installs `Ready::file`.

use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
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

/// What the website answers. Everything else in it is for the download page and for older
/// versions of Lamma, and is not looked at here.
#[derive(Deserialize)]
struct Answer {
    /// The list of files, word for word as it was sealed.
    #[serde(default)]
    sealed: Option<String>,
    /// The seal on it.
    #[serde(default)]
    seal: Option<String>,
}

/// The sealed list.
#[derive(Deserialize)]
struct List {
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

// --- The seal ---

/// The public halves of the keys a release is sealed with, one line each. They are not secret.
const RELEASE_KEYS: &str = include_str!("../release-keys.txt");

/// Signed together with the list, so that a signature made for anything else is not a seal.
const SEAL_OF: &[u8] = b"Lamma Faraway release list 1\n";

fn key_of(line: &str) -> Option<PublicKey> {
    let bytes: [u8; 32] = data_encoding::HEXLOWER_PERMISSIVE.decode(line.trim().as_bytes()).ok()?.try_into().ok()?;
    PublicKey::from_bytes(&bytes).ok()
}

/// The keys in `release-keys.txt`: the one in use and the spare.
pub fn release_keys() -> Vec<PublicKey> {
    RELEASE_KEYS.lines().filter(|line| !line.trim_start().starts_with('#')).filter_map(key_of).collect()
}

/// The keys this build accepts a seal from. A test build can be given one more when it is built
/// (LAMMA_SEAL_TEST_KEY), to try an update without the real keys; `is_test_build` says so.
pub fn keys() -> Vec<PublicKey> {
    let mut keys = release_keys();
    keys.extend(option_env!("LAMMA_SEAL_TEST_KEY").and_then(key_of));
    keys
}

/// Whether this build also accepts a seal that is not Hussam's. Such a build is never published.
pub fn is_test_build() -> bool {
    option_env!("LAMMA_SEAL_TEST_KEY").and_then(key_of).is_some()
}

/// A key's public half, as it is written in `release-keys.txt`.
pub fn public_line(key: &PublicKey) -> String {
    data_encoding::HEXLOWER.encode(key.as_bytes())
}

/// Seal `list` with `key`: 128 letters to keep beside it.
pub fn seal(list: &str, key: &SecretKey) -> String {
    data_encoding::HEXLOWER.encode(&key.sign(&[SEAL_OF, list.as_bytes()].concat()).to_bytes())
}

/// Which of `keys` sealed exactly this `list`, if any did.
pub fn sealed_by(list: &str, seal: &str, keys: &[PublicKey]) -> Option<usize> {
    let bytes: [u8; 64] = data_encoding::HEXLOWER_PERMISSIVE.decode(seal.trim().as_bytes()).ok()?.try_into().ok()?;
    let (seal, signed) = (Signature::from_bytes(&bytes), [SEAL_OF, list.as_bytes()].concat());
    keys.iter().position(|key| key.verify(&signed, &seal).is_ok())
}

/// One file of a release, as it goes into the list that gets sealed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sealing {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub sha256: String,
}

/// Which kind of download a release file is, by its name. The website sorts them the same way
/// (`kindOf` in site/lib/release.ts).
pub fn kind_of(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    if name.ends_with(".dmg") {
        Some(if ["x86_64", "x64", "intel"].iter().any(|word| name.contains(word)) { "mac-intel" } else { "mac-arm" })
    } else if name.ends_with("setup.exe") {
        Some("windows")
    } else if name.ends_with("windows.zip") {
        Some("windows-zip")
    } else if name.ends_with(".apk") {
        Some("android")
    } else {
        None
    }
}

/// The version in a release file's name: "0.3.1" in "Lamma-Faraway-0.3.1-Setup.exe".
pub fn version_in(name: &str) -> Option<String> {
    name.split(|c: char| !(c.is_ascii_digit() || c == '.')).map(|part| part.trim_matches('.')).find(|part| numbers(part).is_some()).map(str::to_string)
}

/// The list to seal: every file by its kind, and what is new. The same files and notes always
/// give the same text.
pub fn list_of(files: &BTreeMap<&'static str, Sealing>, notes: &[String]) -> String {
    #[derive(Serialize)]
    struct Out<'a> {
        lamma: &'static str,
        notes: &'a [String],
        files: &'a BTreeMap<&'static str, Sealing>,
    }
    let mut text = serde_json::to_string_pretty(&Out { lamma: "release", notes, files }).unwrap_or_default();
    text.push('\n');
    text
}

/// SHA-256 and size of a file on this computer.
pub fn measure(file: &Path) -> std::io::Result<(u64, String)> {
    let mut from = std::fs::File::open(file)?;
    let (mut sum, mut piece, mut size) = (Sha256::new(), vec![0u8; 128 * 1024], 0u64);
    loop {
        let n = from.read(&mut piece)?;
        if n == 0 {
            return Ok((size, data_encoding::HEXLOWER.encode(&sum.finalize())));
        }
        sum.update(&piece[..n]);
        size += n as u64;
    }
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

/// What the website's answer means for this computer. Only a list sealed with one of `keys`
/// says anything: the version, the size and the SHA-256 all come from inside the seal.
pub fn read_answer(answer: &str, kind: &'static str, mine: &str, keys: &[PublicKey]) -> Result<Option<Update>, String> {
    let unread = || "The list of versions could not be read".to_string();
    let answer: Answer = serde_json::from_str(answer).map_err(|_| unread())?;
    // A release that is not sealed yet is not out yet.
    let (Some(list), Some(seal)) = (answer.sealed, answer.seal) else { return Ok(None) };
    sealed_by(&list, &seal, keys).ok_or_else(unread)?;
    let answer: List = serde_json::from_str(&list).map_err(|_| unread())?;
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
    // A build that was given no keys has nobody to believe, so it never offers an update.
    let keys = keys();
    if keys.is_empty() {
        return Ok(None);
    }
    let site = site();
    let agent = asking(&site).timeout(Duration::from_secs(15)).build();
    let answer = agent.get(&format!("{site}/api/release")).call().map_err(explain)?.into_string().map_err(|_| "The answer stopped halfway".to_string())?;
    read_answer(&answer, kind, mine, &keys)
}

/// How `site` is asked. The real website is https, and then nothing is asked or followed over
/// plain http, wherever an answer points. Only a test's own stand-in for the website is plain.
fn asking(site: &str) -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().https_only(site.starts_with("https://"))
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
    /// What the sealed list says the file is, to look once more right before it runs.
    size: u64,
    sha256: String,
}

impl Ready {
    /// The checked file, for a system that installs it itself (Android).
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The file has waited on the disk since it was checked. Is it still the sealed one?
    /// If not, it is thrown away.
    pub fn still_whole(&self) -> Result<(), String> {
        if measure(&self.file).is_ok_and(|(size, sum)| size == self.size && sum == self.sha256) {
            return Ok(());
        }
        let _ = std::fs::remove_file(&self.file);
        Err("The download didn't arrive whole, so it was thrown away. Try again.".to_string())
    }

    /// Hand the new version over to what installs it, after one more look at the file.
    /// Lamma must close right after this.
    pub fn install(&self) -> Result<(), String> {
        self.still_whole()?;
        self.hand_over()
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
    let site = site();
    // No limit on the whole download, which can be slow; only on silence.
    let agent = asking(&site).timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).redirects(5).build();
    let answer = agent.get(&format!("{site}/get/{}", update.kind)).call().map_err(explain)?;
    save_checked(answer.into_reader(), &file, update, progress)?;
    let unpacked = unpack(&file)?;
    Ok(Ready { version: update.version.clone(), file, unpacked, size: update.size, sha256: update.sha256.clone() })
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
    /// Hand over to the installer.
    fn hand_over(&self) -> Result<(), String> {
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
pid="$1"; app="$2"; new="$3"; dmg="$4"; old="$(dirname "$dmg")/old.app"; open="${5:-/usr/bin/open}"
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
    /// Leave the swap to a helper.
    fn hand_over(&self) -> Result<(), String> {
        use std::os::unix::process::CommandExt;
        let app = my_app().ok_or("Lamma could not find itself")?;
        let new = self.unpacked.as_ref().ok_or("The new version is missing")?;
        // The app unpacked from the image has waited too: whole and unchanged since it was built?
        run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), new.as_os_str()]).map_err(|_| "The new version arrived damaged.".to_string())?;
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
    fn hand_over(&self) -> Result<(), String> {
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

    /// Two keys made up for these tests: the one that seals, and somebody else's.
    fn test_keys() -> (SecretKey, SecretKey) {
        (SecretKey::from_bytes(&[7; 32]), SecretKey::from_bytes(&[8; 32]))
    }

    /// The website's answer with `list` in it, sealed with `key`.
    fn answer_with(list: &str, key: &SecretKey) -> String {
        serde_json::json!({ "sealed": list, "seal": seal(list, key) }).to_string()
    }

    #[test]
    fn only_a_newer_checked_file_for_this_computer_is_an_update() {
        let (mine, _) = test_keys();
        let keys = [mine.public()];
        let answer = |version: &str, sum: &str| answer_with(&format!(r#"{{"notes":[" One ","","Two"],"files":{{"windows":{{"version":{version},"size":3,"sha256":{sum}}}}}}}"#), &mine);
        let sum = format!("\"{SUM}\"");
        let found = read_answer(&answer("\"0.3.0\"", &sum), "windows", "0.2.0", &keys).unwrap().unwrap();
        assert_eq!((found.version.as_str(), found.notes), ("0.3.0", vec!["One".to_string(), "Two".to_string()]));
        assert_eq!(read_answer(&answer("\"0.2.0\"", &sum), "windows", "0.2.0", &keys), Ok(None));
        // The Mac's build may come later than the Windows one: nothing to say there yet.
        assert_eq!(read_answer(&answer("\"0.3.0\"", &sum), "mac-arm", "0.2.0", &keys), Ok(None));
        // A file without a published sum, or without a version of its own, is left alone.
        assert_eq!(read_answer(&answer("\"0.3.0\"", "null"), "windows", "0.2.0", &keys), Ok(None));
        assert_eq!(read_answer(&answer("null", &sum), "windows", "0.2.0", &keys), Ok(None));
        assert!(read_answer("<html>", "windows", "0.2.0", &keys).is_err());
    }

    /// The website only passes the list on. What counts is the seal made with a key that is on
    /// no server: without it, or with anything changed under it, there is no new version.
    #[test]
    fn a_list_of_versions_nobody_sealed_is_not_an_update() {
        let (mine, other) = test_keys();
        let keys = [mine.public()];
        let list = format!(r#"{{"notes":["Faster"],"files":{{"windows":{{"version":"0.3.1","size":3,"sha256":"{SUM}"}}}}}}"#);
        // The answer as it was before there were seals.
        let bare = format!(r#"{{"notes":["Faster"],"files":{{"windows":{{"version":"9.9.9","size":3,"sha256":"{SUM}"}}}}}}"#);
        assert_eq!(read_answer(&bare, "windows", "0.3.0", &keys), Ok(None));
        // Sealed with the right key: this is one.
        let good = answer_with(&list, &mine);
        assert_eq!(read_answer(&good, "windows", "0.3.0", &keys).unwrap().unwrap().version, "0.3.1");
        // Whatever stands beside the seal is not looked at.
        let beside = serde_json::json!({ "sealed": list, "seal": seal(&list, &mine), "version": "v9.9.9", "files": { "windows": { "version": "9.9.9", "size": 5, "sha256": "00" } } }).to_string();
        assert_eq!(read_answer(&beside, "windows", "0.3.0", &keys).unwrap().unwrap().version, "0.3.1");
        // Sealed by somebody else, a letter changed under the seal, a seal taken from another
        // list, half a seal, and a build that was given no key at all.
        let changed = list.replace("0.3.1", "0.3.2");
        assert!(read_answer(&answer_with(&list, &other), "windows", "0.3.0", &keys).is_err());
        assert!(read_answer(&serde_json::json!({ "sealed": changed, "seal": seal(&list, &mine) }).to_string(), "windows", "0.3.0", &keys).is_err());
        assert!(read_answer(&serde_json::json!({ "sealed": list, "seal": seal(&changed, &mine) }).to_string(), "windows", "0.3.0", &keys).is_err());
        assert!(read_answer(&serde_json::json!({ "sealed": list, "seal": &seal(&list, &mine)[..64] }).to_string(), "windows", "0.3.0", &keys).is_err());
        assert!(read_answer(&good, "windows", "0.3.0", &[]).is_err());
        // Either of the two keys will do: the spare seals when the first is lost.
        assert!(read_answer(&answer_with(&list, &other), "windows", "0.3.0", &[mine.public(), other.public()]).unwrap().is_some());
    }

    /// What the sealing tool writes is what the app reads.
    #[test]
    fn a_sealed_release_reads_back() {
        let (mine, _) = test_keys();
        let names = ["Lamma-Faraway-0.3.1-Setup.exe", "Lamma-Faraway-0.3.1-Windows.zip", "Lamma-Faraway-0.3.1-macOS-arm64.dmg", "Lamma-Faraway-0.3.1-macOS-x86_64.dmg", "Lamma-Faraway-0.3.1-Android.apk"];
        let kinds: Vec<_> = names.iter().map(|name| kind_of(name).unwrap()).collect();
        assert_eq!(kinds, ["windows", "windows-zip", "mac-arm", "mac-intel", "android"]);
        assert_eq!((kind_of("release.json"), kind_of("release.sealed.json")), (None, None));
        assert_eq!(version_in("Lamma-Faraway-0.10.2-Setup.exe").as_deref(), Some("0.10.2"));
        assert_eq!(version_in("Lamma-Faraway-Setup.exe"), None);
        let files: BTreeMap<_, _> = names.iter().map(|name| (kind_of(name).unwrap(), Sealing { name: name.to_string(), version: version_in(name).unwrap(), size: 3, sha256: SUM.into() })).collect();
        let list = list_of(&files, &["Sealed releases".to_string()]);
        assert_eq!(list, list_of(&files, &["Sealed releases".to_string()]));
        assert_eq!(sealed_by(&list, &seal(&list, &mine), &[mine.public()]), Some(0));
        let found = read_answer(&answer_with(&list, &mine), "android", "0.3.0", &[mine.public()]).unwrap().unwrap();
        assert_eq!(found, Update { version: "0.3.1".into(), notes: vec!["Sealed releases".into()], size: 3, sha256: SUM.into(), kind: "android" });
        // A key's line in release-keys.txt gives the key back.
        assert_eq!(key_of(&public_line(&mine.public())), Some(mine.public()));
        assert_eq!(key_of("not a key"), None);
    }

    /// A version after 0.3.0 has both of Hussam's keys in it, or it could never be told about
    /// the next one. (Made with `cargo run --release -p lamma_core --example seal -- new-keys`.)
    #[test]
    fn a_new_version_carries_both_keys() {
        let cargo = include_str!("../../Cargo.toml");
        let version = cargo.lines().find_map(|l| l.strip_prefix("version = \"")).unwrap().trim_end_matches('"');
        let keys = release_keys();
        assert!(version == "0.3.0" || keys.len() == 2, "core/release-keys.txt needs the two public keys before {version} goes out");
        assert!(keys.len() < 2 || keys[0] != keys[1], "the key in use and the spare must be two different keys");
    }

    #[test]
    fn a_download_is_kept_only_when_it_is_the_published_one() {
        let folder = std::env::temp_dir().join(format!("lamma-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("setup.exe");
        assert!(save_checked(&b"abc"[..], &file, &abc(), |_| {}).is_ok());
        assert_eq!(std::fs::read(&file).unwrap(), b"abc");
        assert_eq!(measure(&file).unwrap(), (3, SUM.to_string()));
        for wrong in [&b"abd"[..], b"ab", b"abcd"] {
            assert!(save_checked(wrong, &file, &abc(), |_| {}).is_err());
            assert!(!file.exists());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A download waits on the disk until Lamma closes. If it is not the sealed file any more
    /// by then, it is not handed over, and it is thrown away.
    #[test]
    fn a_download_is_looked_at_once_more_before_it_is_installed() {
        let folder = std::env::temp_dir().join(format!("lamma-update-waits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("setup.exe");
        save_checked(&b"abc"[..], &file, &abc(), |_| {}).unwrap();
        let ready = Ready { version: "9.9.9".into(), file: file.clone(), unpacked: None, size: abc().size, sha256: abc().sha256 };
        assert!(ready.still_whole().is_ok());
        assert!(file.exists());
        std::fs::write(&file, b"abd").unwrap();
        let words = ready.install().unwrap_err();
        assert!(words.contains("thrown away"), "a file that changed after its check went on to the installer: {words}");
        assert!(!file.exists());
        assert!(ready.install().is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// From the real website nothing is fetched over plain http, even where an answer points
    /// there. A test's own stand-in for the website may be plain.
    #[test]
    fn the_real_website_is_only_asked_over_https() {
        let refused = |site: &str| {
            let tried = asking(site).timeout(Duration::from_secs(2)).build().get("http://127.0.0.1:9/get/windows").call();
            matches!(tried, Err(ureq::Error::Transport(why)) if why.kind() == ureq::ErrorKind::InsecureRequestHttpsOnly)
        };
        assert!(refused(&site()) || std::env::var_os("LAMMA_UPDATES").is_some(), "plain http was tried for the real website");
        assert!(refused("https://lamma-faraway.vercel.app"), "plain http was tried for the real website");
        assert!(!refused("http://127.0.0.1:8899"));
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
            // What opens the app afterwards is the script's own. Here `echo` stands in for it, as a
            // fifth word that Lamma itself never gives; nothing around the script can name another.
            let out = std::process::Command::new("sh").args(["-c", SWAP, "x"]).arg(gone.id().to_string()).args([app, new, dmg]).arg("echo").env("LAMMA_OPEN", "false").output().unwrap();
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
