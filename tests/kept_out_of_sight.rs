//! Two things Lamma keeps out of sight: an invite link in the phone's preview of what was copied,
//! and a relay's token in the Settings box of both apps. The rules themselves are tested where
//! they are written (`lamma_core::net::relay_to_keep`, the phone's `join::holds_invite`). The
//! screens and the phone's Java are not run by any test, so these keep them using those rules.

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|_| panic!("{path} is not there"))
}

#[test]
fn a_copied_invite_is_marked_private_on_the_phone() {
    let window = read("android/app/src/main/java/faraway/lamma/MainActivity.java");
    assert!(window.contains("case 7 -> copy(text, how != 0);"), "copying does not pass the private mark on");
    assert!(window.contains("more.putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true);") && window.contains("clip.getDescription().setExtras(more);"), "the mark is not set");
    assert_eq!(window.matches("setPrimaryClip(").count(), 1, "something is copied another way");
    let shell = read("android/rust/src/shell.rs");
    assert!(shell.contains("how = i32::from(crate::join::holds_invite(&text));"), "Android is not told which copies are invites");
}

#[test]
fn the_relay_box_is_filled_without_its_token_in_both_apps() {
    let computer = read("src/ui_settings.rs");
    let phone = read("android/rust/src/relay.rs");
    // What goes into the box.
    assert!(computer.contains("self.relay_draft.get_or_insert_with(|| lamma_core::net::relay_shown(&self.session.prefs.relay).to_string())"));
    assert!(phone.contains("words: net::relay_shown(&self.session.prefs.relay).to_string()"));
    for (name, screen) in [("the computer", &computer), ("the phone", &phone)] {
        assert!(!screen.contains("prefs.relay.clone()"), "{name}: the saved address goes into the box whole");
        // What is kept and what is asked: the box's words together with the token kept before.
        assert!(screen.matches("relay_to_keep(").count() >= 2, "{name}: saving or checking forgets the kept token");
        // After a save the box is filled again without the token.
        assert!(screen.matches("relay_shown(").count() >= 2, "{name}: a typed token stays in the box");
    }
}
