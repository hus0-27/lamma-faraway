//! Two people in a room, with no window and no film playing: what every app relies on.

use lamma_core::net::Sticker;
use lamma_core::session::{Act, Link, Session, Stage};
use lamma_design::identity::Reaction;
use std::time::{Duration, Instant};

fn person(name: &str) -> Session {
    let mut session = Session::new(egui::Context::default(), None, None);
    session.name = name.into();
    session.tmdb_key = None; // never ask the internet from a test
    session
}

/// Let both apps run until `done`, as their windows would.
fn until(what: &str, a: &mut Session, b: &mut Session, done: impl Fn(&Session, &Session) -> bool) {
    let start = Instant::now();
    while !done(a, b) {
        assert!(start.elapsed() < Duration::from_secs(40), "waited too long for: {what}");
        for session in [&mut *a, &mut *b] {
            let ctx = session.ctx.clone();
            session.tick(&ctx);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn two_people_meet_talk_and_start_together() {
    // SAFETY: this file has one test, and nothing has started reading the environment yet.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    let folder = std::env::temp_dir().join(format!("lamma-room-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let film = folder.join("Some Film 2020.mkv");
    std::fs::write(&film, vec![7u8; 300_000]).unwrap();
    let film = film.to_string_lossy().into_owned();

    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    // Opening a film opens a room, and it waits in the lobby.
    ana.open_path(&film);
    until("the room to open", &mut ana, &mut ben, |a, _| a.in_room());
    assert!(ana.in_lobby());
    let Link::InRoom { invite } = &ana.link else { unreachable!() };
    ben.join_code = invite.clone();
    ben.join_room();
    until("both to see each other", &mut ana, &mut ben, |a, b| a.members.values().any(|m| m.name == "Ben") && b.members.values().any(|m| m.name == "Ana"));
    until("the crown", &mut ana, &mut ben, |a, b| b.room_host.as_deref() == Some(a.me.as_str()));

    ana.draft = "مرحبا Ben 👋".into();
    ana.send_message();
    until("the chat message", &mut ana, &mut ben, |_, b| b.messages.iter().any(|m| m.who == "Ana" && m.text == "مرحبا Ben 👋" && !m.mine));
    ben.react(Sticker::Character(Reaction::ALL[0]));
    until("the reaction", &mut ana, &mut ben, |a, _| a.floats.iter().any(|f| f.who == "Ben"));
    ana.change_room(|room| room.countdown = 0);
    until("the room's settings", &mut ana, &mut ben, |_, b| b.room.countdown == 0);

    // Nobody starts alone.
    ana.act(Act::ToggleReady);
    assert!(ana.ready);
    ben.open_path(&film);
    until("the same file to be noticed", &mut ana, &mut ben, |a, b| a.members.values().any(|m| m.file.as_ref().is_some_and(|f| Some(&f.fingerprint) == b.file.as_ref().map(|f| &f.fingerprint))));
    assert!(ana.in_lobby() && ben.in_lobby());
    ben.act(Act::ToggleReady);
    until("both to be watching", &mut ana, &mut ben, |a, b| a.stage == Stage::Watching && b.stage == Stage::Watching);

    ben.leave_room();
    until("the goodbye", &mut ana, &mut ben, |a, b| a.members.is_empty() && !b.in_room());
    let _ = std::fs::remove_dir_all(&folder);
}
