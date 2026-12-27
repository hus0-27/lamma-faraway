//! The player inside the phone app is not built from this project: its libraries come from a
//! published package, and `android/build.sh` copies them into the app. These tests keep the
//! check that stands in between: only that package's files, byte for byte, are ever copied.

fn file(name: &str) -> String {
    std::fs::read_to_string(format!("{}/android/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|_| panic!("android/{name} is not there"))
}

#[test]
fn the_phone_build_checks_the_players_libraries_before_it_copies_them() {
    let build = file("build.sh");
    let checked = build.find("bash ./check-player.sh \"$MPV\"").expect("the build checks the libraries");
    let copied = build.find("cp \"$lib\" $LIBS/").expect("where the libraries are copied into the app");
    assert!(checked < copied, "the libraries are copied before they are checked");
    assert_eq!(build.matches("\"$MPV\"/").count(), 1, "libraries are taken from the folder in a second place");

    // The list names each library with a whole SHA-256, and the player itself is on it.
    let list = file("player-libs.sha256");
    let names: Vec<&str> = list
        .lines()
        .map(|line| {
            let (sum, name) = line.split_once("  ").expect("a checksum, two spaces, a name");
            assert!(sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()), "{name} has no whole SHA-256");
            assert!(name.ends_with(".so") && !name.contains(['/', '\\', ' ']), "{name:?} is not a library's name");
            name
        })
        .collect();
    assert!(names.contains(&"libmpv.so") && names.len() >= 9, "the list is short: {names:?}");
}

/// The check itself, on made-up libraries: the right ones pass; a changed one, a missing one
/// and one that is not on the list each stop the build.
#[cfg(unix)]
#[test]
fn only_the_listed_libraries_pass_the_check() {
    use std::process::Command;
    let folder = std::env::temp_dir().join(format!("lamma-phone-player-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let libs = folder.join("libs");
    std::fs::create_dir_all(&libs).unwrap();
    // The SHA-256 of "abc", of "hello" and of nothing at all.
    let list = folder.join("list");
    std::fs::write(
        &list,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  libmpv.so\n\
         2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  libc++_shared.so\n\
         e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  libplayer.so\n",
    )
    .unwrap();
    let put = |name: &str, content: &str| std::fs::write(libs.join(name), content).unwrap();
    let right = || {
        put("libmpv.so", "abc");
        put("libc++_shared.so", "hello");
        put("libplayer.so", "");
    };
    let check = || {
        let out = Command::new("bash").arg(format!("{}/android/check-player.sh", env!("CARGO_MANIFEST_DIR"))).arg(&libs).arg(&list).output().expect("bash runs");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string())
    };

    right();
    assert_eq!(check(), (true, String::new()), "the right libraries did not pass");

    put("libmpv.so", "abd");
    let (passed, said) = check();
    assert!(!passed && said.contains("libmpv.so is not the file from the published package"), "a changed library passed: {said}");

    right();
    std::fs::remove_file(libs.join("libc++_shared.so")).unwrap();
    let (passed, said) = check();
    assert!(!passed && said.contains("libc++_shared.so is missing"), "a missing library passed: {said}");

    right();
    put("libcXX_shared.so", "hello");
    let (passed, said) = check();
    assert!(!passed && said.contains("libcXX_shared.so is not part of the published package"), "a library that is not on the list passed: {said}");

    // Without a list nothing passes.
    right();
    std::fs::remove_file(libs.join("libcXX_shared.so")).unwrap();
    std::fs::write(&list, "").unwrap();
    assert!(!check().0, "an empty list let everything pass");
    let _ = std::fs::remove_dir_all(&folder);
}
