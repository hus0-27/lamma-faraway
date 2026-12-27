//! The seal on a release: making the keys once, sealing each release, and checking a seal.
//! `scripts/seal-release.sh` runs this for a release; the first command below is run once.
//!
//!   cargo run --release -p lamma_core --example seal -- new-keys ~/lamma-keys
//!       Makes the key to seal with and a spare, and writes their public halves into
//!       core/release-keys.txt. Never replaces a key that is already there.
//!   ... seal -- make KEY-FILE FOLDER [--notes FILE] [--as-version 1.2.3] [--yes] FILE...
//!       Lists the release files, asks, and writes FOLDER/release.seal.json.
//!   ... seal -- check FILE              Is this release.seal.json sealed with one of the keys?
//!   ... seal -- check-site ADDRESS [FILE]   Does the website pass the seal on, letter for letter?
//!   ... seal -- public KEY-FILE         The public half of a key, as it stands in release-keys.txt.
//!   ... seal -- test-key KEY-FILE       A throwaway key for the build's own test. Prints its public half.
//!
//! A key file holds one line of 64 letters. Whoever has it can seal a release, so it stays on
//! Hussam's Mac and is never committed; the public halves are not secret.

use iroh::SecretKey;
use lamma_core::updates::{self, Sealing};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAIN: &str = "lamma-release-main.key";
const SPARE: &str = "lamma-release-spare.key";
const SEAL_FILE: &str = "release.seal.json";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done: Result<(), String> = match args.first().map(String::as_str) {
        Some("new-keys") if args.len() == 2 => new_keys(Path::new(&args[1])),
        Some("test-key") if args.len() == 2 => test_key(Path::new(&args[1])),
        Some("public") if args.len() == 2 => read_key(Path::new(&args[1])).map(|key| println!("{}", updates::public_line(&key.public()))),
        Some("make") if args.len() >= 4 => make(&args[1..]),
        Some("check") if args.len() == 2 => check(Path::new(&args[1])),
        Some("check-site") if args.len() == 2 || args.len() == 3 => check_site(&args[1], args.get(2).map(Path::new)),
        _ => Err("Say what to do: new-keys FOLDER, make KEY-FILE FOLDER FILE..., check FILE, check-site ADDRESS [FILE], public KEY-FILE or test-key KEY-FILE.".into()),
    };
    if let Err(words) = done {
        eprintln!("{words}");
        std::process::exit(1);
    }
}

/// Write a new key where there is none yet, for this user's eyes only.
fn write_key(file: &Path) -> Result<SecretKey, String> {
    let key = SecretKey::generate();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(file).map_err(|e| format!("{} could not be written ({e})", file.display()))?;
    writeln!(out, "{}", data_encoding::HEXLOWER.encode(&key.to_bytes())).map_err(|e| e.to_string())?;
    Ok(key)
}

fn read_key(file: &Path) -> Result<SecretKey, String> {
    let line = std::fs::read_to_string(file).map_err(|_| format!("There is no key at {}", file.display()))?;
    let bytes: [u8; 32] = data_encoding::HEXLOWER_PERMISSIVE.decode(line.trim().as_bytes()).ok().and_then(|b| b.try_into().ok()).ok_or_else(|| format!("{} is not a key: it should hold one line of 64 letters", file.display()))?;
    Ok(SecretKey::from_bytes(&bytes))
}

fn new_keys(folder: &Path) -> Result<(), String> {
    let (main, spare) = (folder.join(MAIN), folder.join(SPARE));
    if main.exists() || spare.exists() {
        return Err(format!("There are release keys in {} already, and they are left alone: every Lamma out there trusts exactly those two.", folder.display()));
    }
    // The list inside the code, as it was when this tool was built.
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("release-keys.txt");
    let before = std::fs::read_to_string(&list).map_err(|_| format!("{} is missing: run this from the Lamma project", list.display()))?;
    if before.lines().any(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#')) {
        return Err(format!("{} already names keys, but they are not in {}. Find those key files (or their backup) instead of making new ones.", list.display(), folder.display()));
    }
    // Sure of a place for the public halves before any key is made.
    let mut out = std::fs::OpenOptions::new().append(true).open(&list).map_err(|e| format!("{} can't be written to ({e})", list.display()))?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{} could not be made ({e})", folder.display()))?;
    let (first, second) = (write_key(&main)?, write_key(&spare)?);
    let lines = [updates::public_line(&first.public()), updates::public_line(&second.public())];
    write!(out, "{}{}\n{}\n", if before.ends_with('\n') { "" } else { "\n" }, lines[0], lines[1]).map_err(|e| format!("{} could not be written ({e}). Its two lines are:\n{}\n{}", list.display(), lines[0], lines[1]))?;
    println!("Two keys were made.\n");
    println!("  {}\n      the one you seal each release with. It stays on this Mac.", main.display());
    println!("  {}\n      the spare. Copy it to a USB stick, or write its one line on paper, put that\n      in a drawer, and delete the file from this Mac. It is only needed if the first is lost.\n", spare.display());
    println!("Their public halves were written to {}:\n", list.display());
    println!("  {}\n  {}\n", lines[0], lines[1]);
    println!("These two lines are not secret. Commit that file: the next Lamma then accepts only");
    println!("releases sealed with one of your two keys.");
    Ok(())
}

fn test_key(file: &Path) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    println!("{}", updates::public_line(&write_key(file)?.public()));
    Ok(())
}

fn megabytes(size: u64) -> String {
    format!("{:.1} MB", size as f64 / 1_048_576.0)
}

fn make(args: &[String]) -> Result<(), String> {
    let (key_file, folder) = (Path::new(&args[0]), Path::new(&args[1]));
    let (mut notes_file, mut as_version, mut yes, mut paths) = (None, None, false, Vec::<PathBuf>::new());
    let mut rest = args[2..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--notes" => notes_file = Some(rest.next().ok_or("--notes needs a file")?.clone()),
            "--as-version" => as_version = Some(rest.next().ok_or("--as-version needs a version")?.clone()),
            "--yes" => yes = true,
            path => paths.push(path.into()),
        }
    }
    let key = read_key(key_file)?;
    let mut files: BTreeMap<&'static str, Sealing> = BTreeMap::new();
    for path in &paths {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let Some(kind) = updates::kind_of(&name) else {
            println!("  left out, not a download: {name}");
            continue;
        };
        let version = as_version.clone().or_else(|| updates::version_in(&name)).ok_or_else(|| format!("{name} has no version in its name"))?;
        let (size, sha256) = updates::measure(path).map_err(|e| format!("{} could not be read ({e})", path.display()))?;
        if files.insert(kind, Sealing { name: name.clone(), version, size, sha256 }).is_some() {
            return Err(format!("There are two files for \"{kind}\" (one of them is {name}). An old one is still on the release: wait until the build has finished, then try again."));
        }
    }
    if files.is_empty() {
        return Err("There is no release file here to seal.".into());
    }
    let notes: Vec<String> = match &notes_file {
        Some(file) => std::fs::read_to_string(file).map_err(|_| format!("{file} could not be read"))?.lines().filter_map(|line| line.trim().strip_prefix("- ")).map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect(),
        None => Vec::new(),
    };

    println!("\nThe release as it would be sealed:\n");
    for (kind, file) in &files {
        println!("  {kind:<12} {:<44} {:>9}   sha256 {}…", file.name, megabytes(file.size), &file.sha256[..16]);
    }
    println!("\nWhat friends read before they update:\n");
    for note in &notes {
        println!("  - {note}");
    }
    if notes.is_empty() {
        println!("  (nothing)");
    }
    let newest = files.values().map(|f| f.version.clone()).max_by(|a, b| if updates::is_newer(a, b) { std::cmp::Ordering::Greater } else if updates::is_newer(b, a) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).unwrap_or_default();
    for (kind, file) in &files {
        if file.version != newest {
            println!("\n  Careful: the file for {kind} is still {} while others are {newest}. Friends there are", file.version);
            println!("  offered {newest} only after its file is on the release and you seal once more.");
        }
    }
    for kind in ["windows", "mac-arm", "android"] {
        if !files.contains_key(kind) {
            println!("\n  Careful: there is no file for {kind}. Friends there hear of nothing new until there is,\n  and you seal once more.");
        }
    }
    let known = updates::release_keys();
    match known.iter().position(|k| *k == key.public()) {
        Some(0) => println!("\nSealing with the key in use ({}).", key_file.display()),
        Some(_) => println!("\nSealing with the SPARE key ({}).", key_file.display()),
        None => {
            println!("\n{} is not one of the two keys in core/release-keys.txt: no Lamma would accept this seal.", key_file.display());
            if !yes {
                return Err("Nothing was sealed.".into());
            }
        }
    }
    if !yes {
        print!("\nSeal this release, so that friends' apps offer it? (y/n) ");
        std::io::stdout().flush().ok();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            return Err("Nothing was sealed.".into());
        }
    }
    let list = updates::list_of(&files, &notes);
    let seal = updates::seal(&list, &key);
    if updates::sealed_by(&list, &seal, &[key.public()]).is_none() {
        return Err("The seal just made does not hold. Nothing was written.".into());
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let out = folder.join(SEAL_FILE);
    let both = serde_json::json!({ "sealed": list, "seal": seal });
    std::fs::write(&out, format!("{}\n", serde_json::to_string_pretty(&both).map_err(|e| e.to_string())?)).map_err(|e| format!("{} could not be written ({e})", out.display()))?;
    println!("\nSealed: {}", out.display());
    Ok(())
}

/// The list and its seal out of a release.seal.json, or out of the website's answer.
fn parts(text: &str) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    Some((value.get("sealed")?.as_str()?.to_string(), value.get("seal")?.as_str()?.to_string()))
}

fn whose(list: &str, seal: &str) -> Result<&'static str, String> {
    match updates::sealed_by(list, seal, &updates::release_keys()) {
        Some(0) => Ok("the key in use"),
        Some(_) => Ok("the spare key"),
        None => Err("This is NOT sealed with one of the two keys in core/release-keys.txt.".into()),
    }
}

fn check(file: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|_| format!("{} could not be read", file.display()))?;
    let (list, seal) = parts(&text).ok_or("That file is not a sealed release list.")?;
    println!("Sealed with {}.\n\n{list}", whose(&list, &seal)?);
    Ok(())
}

fn check_site(site: &str, mine: Option<&Path>) -> Result<(), String> {
    let address = format!("{}/api/release", site.trim_end_matches('/'));
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(20)).build();
    let answer = agent.get(&address).call().map_err(|_| "The website did not answer.".to_string())?.into_string().map_err(|_| "The website's answer stopped halfway.".to_string())?;
    // Ends with 2: nothing is wrong, the website is only not that far yet.
    let not_yet = |words: &str| -> ! {
        eprintln!("{words}");
        std::process::exit(2)
    };
    let Some((list, seal)) = parts(&answer) else { not_yet("The website passes on no seal yet.") };
    let key = whose(&list, &seal)?;
    if let Some(mine) = mine {
        let text = std::fs::read_to_string(mine).map_err(|_| format!("{} could not be read", mine.display()))?;
        if parts(&text).is_none_or(|(my_list, _)| my_list != list) {
            not_yet("The website still passes on the seal from before this one.");
        }
    }
    println!("The website passes the seal on, letter for letter (sealed with {key}).");
    Ok(())
}
