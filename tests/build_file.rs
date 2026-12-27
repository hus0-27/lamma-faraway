//! The build file (`.github/workflows/build.yml`) takes helpers and a player library from other
//! people, on a machine that makes what friends install. These checks keep each of those fixed,
//! and keep the right to write to the repository with one small job.

fn build_file() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/build.yml")).expect("the build file")
}

/// The lines that do something: no comments.
fn code(file: &str) -> Vec<&str> {
    file.lines().filter(|line| !line.trim_start().starts_with('#')).collect()
}

/// The lines of one job, from its name to the next job's.
fn job<'a>(code: &[&'a str], name: &str) -> Vec<&'a str> {
    let is_job = |line: &str| line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':');
    let jobs = code.iter().position(|line| *line == "jobs:").expect("jobs");
    let start = code.iter().enumerate().skip(jobs).find(|(_, line)| is_job(line) && line.trim() == format!("{name}:")).unwrap_or_else(|| panic!("the job {name}")).0;
    let end = code.iter().enumerate().skip(start + 1).find(|(_, line)| is_job(line)).map_or(code.len(), |(n, _)| n);
    code[start..end].to_vec()
}

#[test]
fn every_helper_is_named_by_its_exact_commit() {
    let file = build_file();
    let helpers: Vec<&str> = code(&file).into_iter().map(str::trim).filter_map(|line| line.strip_prefix("- uses:").or_else(|| line.strip_prefix("uses:"))).map(str::trim).collect();
    assert!(helpers.len() >= 8, "the build file's helpers were not found: {helpers:?}");
    for helper in &helpers {
        let commit = helper.split_whitespace().next().and_then(|named| named.rsplit_once('@')).map_or("", |(_, commit)| commit);
        assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "{helper}: named by a label that can be moved, not by its commit");
    }
    // What a helper leaves behind after fetching the code must not be the key to the repository.
    let fetches = helpers.iter().filter(|helper| helper.starts_with("actions/checkout@")).count();
    assert_eq!(fetches, file.matches("persist-credentials: false").count(), "a job keeps the repository's token on disk after fetching the code");
}

#[test]
fn what_is_downloaded_is_one_named_build_and_is_checked() {
    let file = build_file();
    let code = code(&file);
    for part in ["MPV", "MESA"] {
        for line in ["BUILD", "FILE", "SHA256"] {
            assert!(code.iter().any(|l| l.starts_with(&format!("  {part}_{line}: "))), "{part}_{line} is not named");
        }
        let sum = code.iter().find_map(|l| l.strip_prefix(&format!("  {part}_SHA256: "))).unwrap().trim();
        assert!(sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), "{part}_SHA256 is not a SHA-256: {sum}");
        let fetched = code.iter().position(|l| l.contains("gh release download") && l.contains(&format!("$env:{part}_BUILD")) && l.contains(&format!("--pattern $env:{part}_FILE"))).unwrap_or_else(|| panic!("{part} is not fetched by its name"));
        let compared = code.iter().position(|l| l.contains(&format!("if ($found -ne $env:{part}_SHA256) {{ throw"))).unwrap_or_else(|| panic!("{part} is not compared with its SHA-256"));
        let unpacked = code.iter().position(|l| l.contains("7z x") && l.contains(&format!("$env:{part}_FILE"))).unwrap_or_else(|| panic!("{part} is not unpacked by its name"));
        assert!(fetched < compared && compared < unpacked, "{part} is used before it is checked");
    }
    // Nothing is taken as "the newest there is".
    let downloads = code.iter().filter(|l| l.contains("gh release download")).count();
    assert_eq!(downloads, 2, "something is downloaded without a name and a check");
    assert!(!code.iter().any(|l| l.contains("curl ") || l.contains("Invoke-WebRequest") || l.contains("wget ")), "something is downloaded another way");
}

#[test]
fn only_the_publishing_job_may_write() {
    let file = build_file();
    let code = code(&file);
    let whole = code.iter().position(|line| *line == "permissions:").expect("what the whole build may do");
    assert_eq!(code[whole + 1], "  contents: read", "the jobs that build may write to the repository");
    let publish = job(&code, "publish");
    let may_write: Vec<&&str> = code.iter().filter(|line| line.contains(": write")).collect();
    assert_eq!(may_write, vec![&"      contents: write"], "more than one place may write");
    assert!(publish.contains(&"      contents: write"), "it is not the publishing job that may write");
    // That job runs GitHub's own two helpers and this repository's own script, nothing else.
    assert!(publish.contains(&"    if: github.ref == 'refs/heads/main'"), "the publishing job runs for more than main");
    let helpers: Vec<&str> = publish.iter().filter_map(|line| line.trim().strip_prefix("- uses: ")).collect();
    assert!(helpers.len() == 2 && helpers[0].starts_with("actions/checkout@") && helpers[1].starts_with("actions/download-artifact@"), "{helpers:?}");
    let runs: Vec<&str> = publish.iter().filter_map(|line| line.trim().strip_prefix("run: ")).collect();
    assert_eq!(runs, vec!["scripts/publish-release.sh built/*"]);
    // The rehearsal of it on a test build writes nothing.
    let rehearse = job(&code, "rehearse");
    assert!(rehearse.contains(&"          LAMMA_PUBLISH_REHEARSAL: \"1\"") && !rehearse.iter().any(|line| line.contains("permissions")));
    // A stranger's pull request runs nothing: the build starts from main and by hand only.
    assert!(!code.iter().any(|line| line.contains("pull_request")), "a pull request can start the build");
}

/// On GitHub's Windows machine, bash brings a program of its own called "link", which stands in
/// front of the one that puts a Windows program together: whatever is built from a bash step
/// fails there. So every step of the Windows job that names its shell names PowerShell.
#[test]
fn the_windows_job_builds_nothing_from_bash() {
    let file = build_file();
    let code = code(&file);
    let windows = job(&code, "windows");
    let shells: Vec<&str> = windows.iter().filter_map(|line| line.trim().strip_prefix("shell: ")).collect();
    assert!(!shells.is_empty() && shells.iter().all(|shell| *shell == "pwsh"), "{shells:?}");
}

/// The same for every other build file in the folder: helpers by their exact commit, no token
/// left on disk, nothing but reading allowed, and a stranger's pull request starts none of them.
#[test]
fn the_other_build_files_keep_the_same_rules() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows");
    for entry in std::fs::read_dir(folder).expect("the build files") {
        let path = entry.expect("a build file").path();
        if path.file_name().is_some_and(|name| name == "build.yml") {
            continue;
        }
        let name = path.display().to_string();
        let file = std::fs::read_to_string(&path).expect("a build file").replace("\r\n", "\n");
        let code = code(&file);
        let helpers: Vec<&str> = code.iter().map(|line| line.trim()).filter_map(|line| line.strip_prefix("- uses:").or_else(|| line.strip_prefix("uses:"))).map(str::trim).collect();
        for helper in &helpers {
            let commit = helper.split_whitespace().next().and_then(|named| named.rsplit_once('@')).map_or("", |(_, commit)| commit);
            assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "{name}: {helper} is named by a label that can be moved, not by its commit");
        }
        let fetches = helpers.iter().filter(|helper| helper.starts_with("actions/checkout@")).count();
        assert_eq!(fetches, file.matches("persist-credentials: false").count(), "{name}: a job keeps the repository's token on disk after fetching the code");
        assert!(code.contains(&"permissions:") && code.contains(&"  contents: read"), "{name}: what it may do is not limited to reading");
        assert!(!code.iter().any(|line| line.contains(": write") || line.contains("write-all") || line.contains("pull_request")), "{name}: it may write, or a pull request can start it");
    }
}

/// The tests build the app as well, without the film look-ups and the relay. Whatever is built last
/// is what gets packed, so nothing may build between the Windows app's own build and its packing.
#[test]
fn the_windows_app_is_packed_as_it_was_built_with_its_settings() {
    let file = build_file();
    let code = code(&file);
    let windows = job(&code, "windows");
    let packed = windows.iter().position(|line| line.contains(r"Copy-Item target\release\lamma.exe")).expect("the packing");
    let built = windows[..packed].iter().rposition(|line| line.contains("cargo ")).expect("the build");
    let step = windows[..built].iter().rposition(|line| line.starts_with("      - name: ")).expect("the build's step");
    assert_eq!(windows[built].trim(), "run: cargo build --release", "something else is built last");
    for setting in ["TMDB_KEY: ${{ secrets.TMDB_KEY }}", "LAMMA_RELAY_URL: ${{ vars.LAMMA_RELAY_URL }}"] {
        assert!(windows[step..built].iter().any(|line| line.trim() == setting), "the app is packed without {setting}");
    }
}
