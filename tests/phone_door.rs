//! The phone app's Java takes files from other apps and from Android's file picker. Java is not
//! run by these tests (it only runs on a phone), so they keep its door in place as it is written:
//! every file passes `Door.lets` before it is opened, and what another app sends is never taken
//! for a file's address unseen.

fn java(name: &str) -> String {
    std::fs::read_to_string(format!("{}/android/app/src/main/java/faraway/lamma/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|_| panic!("{name} is not there"))
}

/// The lines that do something: no comments.
fn code(file: &str) -> String {
    file.lines().filter(|line| !matches!(line.trim_start(), l if l.starts_with("//") || l.starts_with('*') || l.starts_with("/*"))).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_file_from_another_app_passes_the_door_before_it_is_opened() {
    let window = code(&java("MainActivity.java"));
    let bring = window.find("private void bringFile(Uri from) {").expect("where a file is brought in");
    let asked = window[bring..].find("if (!mayTake(from)) {").expect("the door is asked") + bring;
    let opened = window[bring..].find("openInputStream(from)").expect("where the file is opened") + bring;
    assert!(asked < opened, "a file is opened before the door is asked");
    // That is the only place a given address is read from, and the door's answer is Door's.
    let all: String = ["MainActivity.java", "Native.java", "Invitation.java", "RoomService.java", "WaitService.java"].iter().map(|name| code(&java(name))).collect();
    assert_eq!(all.matches("openInputStream(").count(), 1, "a file is read somewhere the door does not stand");
    assert!(window.contains("return Door.lets(file.getScheme(), keeper, found == null ? null : found.packageName, getPackageName());"), "the door's answer is not Door's");
    // Only Android's own kind of address, and never one of Lamma's own.
    let door = code(&java("Door.java"));
    assert!(door.contains(r#"if (!"content".equals(kind) || keeper == null) return false;"#), "a plain path is taken");
    assert!(door.contains(r#"!name.equals(us) && !name.startsWith(us + ".") && !us.equals(keepersApp)"#), "something Lamma keeps is taken");
}

#[test]
fn what_another_app_sends_is_not_taken_for_an_address_unseen() {
    let window = code(&java("MainActivity.java"));
    assert!(!window.contains("Uri shared = intent.getParcelableExtra"), "what is shared is taken for an address without a look");
    assert!(window.contains("if (shared instanceof Uri) new Thread(() -> bringFile((Uri) shared)).start();"), "what is shared is not looked at");
}
