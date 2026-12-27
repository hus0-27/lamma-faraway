//! The phone app's Java takes files from other apps and from Android's file picker. Java is not
//! run by these tests (it only runs on a phone), so they keep its door in place as it is written:
//! every file passes `Door.lets` before it is opened, what another app sends is never taken
//! for a file's address unseen, and a file another app sends is asked about before the room gets it.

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
    let bring = window.find("private void bringFile(Uri from, boolean picked) {").expect("where a file is brought in");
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
    assert!(window.contains("if (shared instanceof Uri) new Thread(() -> bringFile((Uri) shared, false)).start();"), "what is shared is not looked at");
}

/// A file picked inside Lamma was asked for and goes to the room. One that another app sent
/// goes to the sheet that asks first (`android/rust/src/offer.rs`, tested there), by a way of
/// its own from Java to Rust.
#[test]
fn a_file_another_app_sends_is_asked_about_first() {
    let window = code(&java("MainActivity.java"));
    assert!(window.contains("if (request == PICK_FILE) new Thread(() -> bringFile(picked, true)).start();"), "the picker's file is not marked as picked");
    assert_eq!(window.matches("bringFile(").count(), 3, "a file is brought in from somewhere else too");
    assert!(window.contains("if (picked) Native.file(path); else Native.offered(path);"), "what another app sent goes straight to the room");
    assert_eq!(window.matches("Native.file(").count(), 1, "a file reaches the room by another way");
    // It waits in a folder of its own.
    assert!(window.contains(r#"picked ? new File(getCacheDir(), "files") : new File(getCacheDir(), "offered/" + System.nanoTime())"#));
    assert!(code(&java("Native.java")).contains("static native void offered(String path);"));
    // A Windows computer may end each line of these files in its own way: read them as one way.
    let rust = |name: &str| std::fs::read_to_string(format!("{}/android/rust/src/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap().replace("\r\n", "\n");
    let shell = rust("shell.rs");
    assert!(shell.contains("fn Java_faraway_lamma_Native_offered(") && shell.contains("input(|i| i.offered = Some(path));"));
    let app = rust("app.rs");
    assert!(app.contains("if let Some(path) = news.offered {\n            self.offered(&path);"), "what another app sent is not asked about");
    assert!(!app.contains("share_subtitle(") && !app.contains("share_skips("), "a file is shared without passing offer.rs");
}
