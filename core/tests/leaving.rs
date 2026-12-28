//! Leaving a room always lands in the library, however often and from wherever it is done.
//! (The same thing in the real window, with a film playing: `lamma --check-rooms 5 FILM`.)

use lamma_core::session::{Act, Link, Session, Stage};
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
        run_once(a, b);
    }
}

fn run_once(a: &mut Session, b: &mut Session) {
    for session in [a, b] {
        let ctx = session.ctx.clone();
        session.tick(&ctx);
    }
    std::thread::sleep(Duration::from_millis(15));
}

/// The library: no room, the home screen, nobody else, no film on screen.
fn in_library(s: &Session) -> bool {
    matches!(s.link, Link::Solo) && s.home && s.members.is_empty() && !s.player_showing() && !s.in_lobby()
}

#[test]
fn leaving_a_room_again_and_again_lands_in_the_library() {
    // SAFETY: this file has one test, and nothing has started reading the environment yet.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    // Films from friends are locked (`lock`): these tests keep watch over them for later.
    unsafe { std::env::set_var("LAMMA_GET_FILMS", "1") };
    let folder = std::env::temp_dir().join(format!("lamma-leaving-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    unsafe { std::env::set_var("LAMMA_FETCH_FOLDER", folder.join("fetched")) };
    let film = folder.join("Some Film 2020.mkv");
    std::fs::write(&film, vec![7u8; 6_000_000]).unwrap();
    let film = film.to_string_lossy().into_owned();

    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    for round in 0..6 {
        // Ana's film stays open between rooms, as it does in the app.
        if round == 0 { ana.open_path(&film) } else { ana.create_room() }
        until("the room to open", &mut ana, &mut ben, |a, _| a.in_room());
        let Link::InRoom { invite } = &ana.link else { unreachable!() };
        ben.join_code = invite.clone();
        ben.join_room();
        until("both to see each other", &mut ana, &mut ben, |a, b| !a.members.is_empty() && !b.members.is_empty());
        ana.change_room(|room| room.countdown = 0);
        until("the room's settings", &mut ana, &mut ben, |_, b| b.room.countdown == 0);

        match round {
            // From the lobby, before anyone is ready.
            0 => {}
            // While the film is still arriving from the friend.
            1 => {
                until("a film to fetch", &mut ana, &mut ben, |_, b| b.fetchable().is_some());
                ben.act(Act::Fetch);
                assert!(ben.fetch.is_some());
            }
            // From the film, and once with an impatient second press.
            _ => {
                ben.open_path(&film);
                ana.act(Act::ToggleReady);
                ben.act(Act::ToggleReady);
                until("both to be watching", &mut ana, &mut ben, |a, b| a.stage == Stage::Watching && b.stage == Stage::Watching);
            }
        }
        // They take turns to go first.
        let (first, second) = if round % 2 == 0 { (&mut ben, &mut ana) } else { (&mut ana, &mut ben) };
        first.leave_room();
        if round == 3 {
            first.leave_room();
        }
        until("the first to be in the library", first, second, |a, _| in_library(a));
        until("the goodbye", first, second, |_, b| b.members.is_empty());
        second.leave_room();
        until("the second to be in the library", first, second, |a, b| in_library(a) && in_library(b));
        // And there they stay.
        for _ in 0..20 {
            run_once(first, second);
            assert!(in_library(first) && in_library(second), "thrown out of the library in round {round}");
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}
