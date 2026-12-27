//! Names, texts, codes and pieces come from other people's apps, files and web pages.
//! Whatever they hold, reading them never brings Lamma down. Each reader gets thousands of
//! odd inputs made from the same seed every run, so a failure can be repeated.

mod common;

use common::Dice;
use lamma_core::{emoji, fetch, lists, media, net, shows, skips, subs, updates};
use std::path::Path;

#[test]
fn odd_names_texts_and_codes_are_read_without_a_crash() {
    let mut dice = Dice(0x4c61_6d6d_6121_7f13);
    for _ in 0..20_000 {
        let name = dice.text(14);
        let _ = shows::parse(Path::new(&name));
        let _ = shows::normal(&name);
        let _ = shows::key_for(None, &name);
        let title = media::title_from_name(&name);
        let _ = media::split_year(&title);
        let _ = media::split_year(&name);
        let _ = subs::is_subtitle(&name);
        let _ = emoji::find(&name);
        let _ = emoji::only_emoji(&name);
        let _ = emoji::key_of(&name);
        let _ = lists::clue(&name);
        let _ = lists::guesses(&name);
        let _ = net::addr_code_of_invite(&name);
        let _ = net::rejoin_code(&name, &[name.clone()]);
        let _ = net::invite_link_with_poster(&name, &name, Some(&name), 3, Some(&name));
    }
    for _ in 0..4_000 {
        let text = dice.text(120);
        let _ = skips::parse(&dice.text(6), &text);
    }
}

#[test]
fn odd_pieces_of_shared_files_are_put_together_without_a_crash() {
    let mut dice = Dice(0x1357_9bdf_2468_ace1);
    let (mut subtitles, mut skip_files) = (subs::Inbox::default(), skips::Inbox::default());
    for _ in 0..20_000 {
        let (id, index, total) = (dice.roll() % 6, dice.roll() as u16 % 8, dice.roll() as u16 % 8);
        let name = dice.text(5);
        let _ = subtitles.add(id, &name, index, total, dice.bytes(64), &name);
        let _ = skip_files.add(id, &name, index, total, dice.bytes(64));
    }
    // And the largest numbers there are.
    for (index, total) in [(0, 0), (u16::MAX, u16::MAX), (0, u16::MAX), (u16::MAX, 0), (7, 3)] {
        let _ = subtitles.add(u64::MAX, "a.srt", index, total, vec![0; 4000], "x");
        let _ = skip_files.add(u64::MAX, "a.txt", index, total, vec![0; 4000]);
    }
}

/// What arrives as a film, as subtitles or as a link is judged without a crash, and what
/// comes out keeps its promises: a fetched film's name is one name with an ending, and a
/// link is only ever read over https.
#[test]
fn odd_files_and_links_are_judged_without_a_crash() {
    let mut dice = Dice(0x0f1e_2d3c_4b5a_6978);
    for _ in 0..20_000 {
        let (text, bytes) = (dice.text(30), dice.bytes(600));
        for start in [bytes.as_slice(), text.as_bytes()] {
            let _ = media::can_be_a_film(start);
            let _ = subs::looks_like_subtitles(start);
        }
        let name = fetch::film_name(&text);
        assert!(!name.is_empty() && !name.contains(['/', '\\']) && Path::new(&name).extension().is_some(), "{text:?} would be saved as {name:?}");
        let _ = lists::is_web_address(&text);
        if let Some(link) = lists::link_to_read(&text) {
            assert!(link.starts_with("https://") && lists::is_web_address(&link), "{text:?} would be read from {link:?}");
        }
    }
}

/// Whatever the website answers about new versions, only a list sealed with a release key
/// is ever an update, and then only a newer version with a size and a checksum that can be.
#[test]
fn an_odd_answer_about_versions_is_never_an_update_unless_it_is_sealed() {
    let mut dice = Dice(0x7a5e_a11d_0c0f_fee5);
    let (ours, theirs) = (iroh::SecretKey::from_bytes(&[7; 32]), iroh::SecretKey::from_bytes(&[8; 32]));
    let keys = [ours.public()];
    let answer = |list: &str, seal: &str| serde_json::json!({ "sealed": list, "seal": seal, "version": "v9.9.9" }).to_string();
    let mut offered = 0;
    // Checking a seal is the slow part, so not too many.
    for round in 0..300 {
        // A list of files as the website gives it: a proper one, or one with odd things in it.
        let proper = dice.below(3) == 0;
        let version = if proper { "9.9.9" } else { dice.pick(&["9.9.9", "v9.9.9", "0.3.0", "0.0.1", "9.9", "9.9.9.9", "-1.0.0", "99999999999.0.0", "", "nine"]) };
        let sha = if proper || dice.coin() { "ab".repeat(32) } else { dice.text(8) };
        let size = if proper { serde_json::json!(5_000_000) } else if dice.below(6) == 0 { serde_json::json!(dice.text(2)) } else { serde_json::json!(dice.count()) };
        let mut files = serde_json::json!({ "windows": { "version": version, "size": size, "sha256": sha } });
        if !proper {
            files[dice.text(2)] = if dice.coin() { serde_json::json!(5) } else { serde_json::json!({ "version": dice.text(2), "size": dice.count(), "sha256": dice.text(3) }) };
        }
        let list = match dice.below(4) {
            0 if !proper => dice.text(40),
            _ => serde_json::json!({ "notes": [dice.text(20), dice.text(300)], "files": files }).to_string(),
        };
        // Not sealed, sealed with something else, or sealed with a key that is not a release key.
        for seal in [dice.text(10), "00".repeat(64), updates::seal(&dice.text(10), &ours), updates::seal(&list, &theirs)] {
            assert!(!matches!(updates::read_answer(&answer(&list, &seal), "windows", "0.3.0", &keys), Ok(Some(_))), "round {round}: an answer nobody sealed was taken as an update");
        }
        let _ = updates::read_answer(&dice.text(40), "windows", "0.3.0", &keys);
        // Sealed: what is offered then still has to make sense.
        if let Ok(Some(update)) = updates::read_answer(&answer(&list, &updates::seal(&list, &ours)), "windows", "0.3.0", &keys) {
            offered += 1;
            assert!(updates::is_newer(&update.version, "0.3.0") && update.size > 0 && update.size <= 600 * 1024 * 1024, "{update:?}");
            assert!(update.sha256.len() == 64 && update.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "{update:?}");
        }
    }
    assert!(offered > 20, "only {offered} sealed lists were offered at all");
}
