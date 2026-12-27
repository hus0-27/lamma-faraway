//! Whatever the people in a room send, in whatever order, the app stays up and stays usable.
//! Ana sits in her room; thousands of odd messages arrive under thirty people's names (each
//! person is only heard for so much, so it takes a crowd to say this much). Most of them
//! have a Lamma that signs what it says, a few an older one. The messages are made from the
//! same seed every run, so a failure can be repeated.

mod common;

use common::Dice;
use lamma_core::friends::Film;
use lamma_core::knock::{RoomPeek, Status};
use lamma_core::lists::{Entry, Person, Vote, WatchList};
use lamma_core::net::{Body, FileInfo, NetEvent, Sticker};
use lamma_core::session::{Act, Session, Stage};
use lamma_core::settings::RoomSettings;
use lamma_core::shows::EpisodeInfo;
use lamma_core::tmdb::{MovieCard, ShowCard};
use lamma_design::identity::{Identity, Reaction};
use std::time::{Duration, Instant};

fn maybe<T>(dice: &mut Dice, make: impl FnOnce(&mut Dice) -> T) -> Option<T> {
    if dice.coin() { Some(make(dice)) } else { None }
}

fn sticker(dice: &mut Dice) -> Sticker {
    if dice.coin() { Sticker::Character(dice.pick(&Reaction::ALL)) } else { Sticker::Emoji(dice.text(3)) }
}

fn words(dice: &mut Dice, most: usize) -> Vec<String> {
    (0..dice.below(most)).map(|_| dice.text(3)).collect()
}

fn movie(dice: &mut Dice) -> MovieCard {
    MovieCard {
        title: dice.text(6),
        year: dice.text(2),
        runtime: dice.count() as u32,
        rating: dice.seconds() as f32,
        genres: words(dice, 6),
        overview: dice.text(40),
        poster: maybe(dice, |d| d.text(4)),
        backdrop: maybe(dice, |d| d.text(4)),
    }
}

fn show(dice: &mut Dice) -> ShowCard {
    ShowCard {
        id: dice.count(),
        title: dice.text(6),
        year: dice.text(2),
        anime: dice.coin(),
        rating: dice.seconds() as f32,
        genres: words(dice, 6),
        overview: dice.text(40),
        poster: maybe(dice, |d| d.text(4)),
        backdrop: maybe(dice, |d| d.text(4)),
        season: dice.count() as u32,
        episode: dice.count() as u32,
        episode_name: dice.text(5),
        episode_overview: dice.text(20),
        runtime: dice.count() as u32,
        episodes: (0..dice.below(5)).map(|_| EpisodeInfo { number: dice.count() as u32, name: dice.text(4), runtime: dice.count() as u32 }).collect(),
        seasons: dice.count() as u32,
    }
}

/// One message of any kind, with whatever its sender liked to put in it.
fn message(dice: &mut Dice, ids: &[String]) -> Body {
    let someone = |dice: &mut Dice| if dice.below(4) == 0 { dice.text(3) } else { ids[dice.below(ids.len())].clone() };
    match dice.below(32) {
        0..=5 => Body::Presence {
            name: dice.text(8),
            position: maybe(dice, Dice::seconds),
            paused: dice.coin(),
            file: maybe(dice, |d| FileInfo { name: d.text(6), size: d.count(), fingerprint: d.text(3), duration: d.seconds(), fetching: maybe(d, |d| d.roll() as u8), sharing: d.coin() }),
            ready: dice.coin(),
            watching: dice.coin(),
            identity: Identity::default(),
            since_ms: dice.count(),
        },
        6 | 7 => Body::Chat { id: if dice.coin() { dice.roll() % 40 } else { dice.count() }, author: dice.text(3), text: dice.text(60), movie_time: dice.seconds(), at: dice.date() },
        8 => Body::Reaction { sticker: sticker(dice) },
        9 => Body::Moment { id: dice.count(), at: dice.seconds(), sticker: sticker(dice) },
        10 => Body::Ping,
        11 => Body::Pong { to: ids[dice.below(ids.len())].parse().unwrap(), ping: dice.count() },
        12 => Body::Bye,
        13 => Body::Play,
        14 => Body::Pause,
        15 => Body::Seek { position: dice.seconds() },
        16 => Body::SyncNow,
        17 => Body::Start { position: dice.seconds() },
        18 => Body::Movie(movie(dice)),
        19 => Body::Subtitle { id: dice.roll() % 4, name: dice.text(4), index: dice.roll() as u16 % 6, total: dice.roll() as u16 % 6, data: dice.bytes(64) },
        20 => Body::Settings(RoomSettings { margin: dice.roll() as u8, controller: maybe(dice, someone), save_chat: dice.coin(), rev: dice.count(), countdown: dice.roll() as u8, one_character: dice.coin() }),
        21 => Body::Show(show(dice)),
        22 => Body::Intro { start: dice.seconds(), length: dice.seconds() },
        23 => Body::SkipIntro { position: dice.seconds() },
        24 => Body::NextEpisode { season: dice.count() as u32, episode: dice.count() as u32 },
        25 => Body::Host { id: someone(dice) },
        26 => Body::LastPlace { at: dice.seconds() },
        27 => Body::LastPlaces { places: (0..dice.below(5)).map(|_| (someone(dice), dice.text(4), Identity::default(), dice.seconds(), dice.date())).collect() },
        28 => Body::StartAt { position: dice.seconds() },
        29 => Body::Address { code: dice.text(30) },
        30 => if dice.coin() { Body::Cover { on: dice.coin() } } else { Body::SkipFilter { kinds: dice.roll() as u8, from_level: dice.roll() as u8, shift: dice.count() as i32 } },
        _ => Body::Skips { id: dice.roll() % 4, name: dice.text(4), index: dice.roll() as u16 % 6, total: dice.roll() as u16 % 6, data: dice.bytes(64) },
    }
}

/// The same message after a few of its bytes changed on the way, if it can still be read.
fn bent(dice: &mut Dice, body: &Body) -> Option<Body> {
    let mut bytes = postcard::to_stdvec(body).ok()?;
    for _ in 0..1 + dice.below(3) {
        if bytes.is_empty() {
            return None;
        }
        let at = dice.below(bytes.len());
        match dice.below(4) {
            0 => bytes[at] ^= 1 << dice.below(8),
            1 => {
                let n = (bytes.len() - at).min(1 + dice.below(10));
                bytes[at..at + n].fill(0xff);
            }
            2 => bytes.truncate(at.max(1)),
            _ => {
                let (odd, n) = (dice.seconds().to_le_bytes(), (bytes.len() - at).min(8));
                bytes[at..at + n].copy_from_slice(&odd[..n]);
            }
        }
    }
    postcard::from_bytes(&bytes).ok()
}

fn entry(dice: &mut Dice, ids: &[String]) -> Entry {
    let someone = |dice: &mut Dice| if dice.below(4) == 0 { dice.text(3) } else { ids[dice.below(ids.len())].clone() };
    Entry {
        id: if dice.coin() { format!("e{}", dice.below(6)) } else { dice.text(3) },
        series: dice.coin(),
        tmdb: dice.count(),
        title: dice.text(6),
        year: dice.text(2),
        poster: maybe(dice, |d| d.text(4)),
        backdrop: maybe(dice, |d| d.text(4)),
        overview: dice.text(30),
        rating: dice.seconds() as f32,
        genres: words(dice, 6),
        length: dice.count() as u32,
        trailer: maybe(dice, |d| d.text(4)),
        source: maybe(dice, |d| d.text(10)),
        added_by: someone(dice),
        added_at: dice.date(),
        votes: (0..dice.below(4)).map(|_| (someone(dice), (if dice.coin() { Vote::In } else { Vote::Drop }, dice.date()))).collect(),
        removed_at: if dice.coin() { 0 } else { dice.date() },
        watched_at: if dice.coin() { 0 } else { dice.date() },
    }
}

/// A friend's copy of a watch list, most often one that Ana and the friend are both on.
fn list(dice: &mut Dice, ids: &[String], me: &str, from: &str) -> WatchList {
    let someone = |dice: &mut Dice| if dice.below(4) == 0 { dice.text(3) } else { ids[dice.below(ids.len())].clone() };
    let mut members: Vec<Person> = (0..dice.below(4)).map(|_| Person { id: someone(dice), name: dice.text(4), identity: Identity::default() }).collect();
    if dice.below(5) != 0 {
        members.extend([me, from].map(|id| Person { id: id.to_string(), name: dice.text(3), identity: Identity::default() }));
    }
    WatchList {
        id: if dice.coin() { format!("l{}", dice.below(5)) } else { dice.text(3) },
        name: dice.text(5),
        name_at: dice.date(),
        members,
        left: (0..dice.below(3)).map(|_| someone(dice)).collect(),
        entries: (0..dice.below(6)).map(|_| entry(dice, ids)).collect(),
        has: (0..dice.below(3)).map(|_| (someone(dice), (words(dice, 4), dice.date()))).collect(),
    }
}

/// Something a friend's app sends outside a room: lists, a knock, an invitation, their news.
fn from_a_friend(dice: &mut Dice, ids: &[String], me: &str) -> NetEvent {
    let from = ids[dice.below(ids.len())].clone();
    match dice.below(9) {
        0..=3 => NetEvent::Lists { lists: (0..dice.below(4)).map(|_| list(dice, ids, me, &from)).collect(), from },
        4 => NetEvent::Invited { from, film: dice.text(30), invite: dice.text(30) },
        5 => NetEvent::Knocked { from },
        6 => NetEvent::FriendStatus { id: from, status: maybe(dice, |d| Status { name: d.text(6), identity: Identity::default(), room: maybe(d, |d| RoomPeek { film: d.text(8), people: words(d, 6), invite: d.text(20) }) }) },
        7 => NetEvent::InviteSent { friend: from, reached: dice.coin() },
        _ => NetEvent::Rtt { peer: from, ms: dice.seconds() as f32 },
    }
}

/// Where one part of the test keeps its film and what Ana saves.
fn folder_of(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("lamma-odd-messages-{tag}-{}", std::process::id()))
}

/// Ana alone in her own room. From then on, what "arrives" is what the test sends.
fn ana_in_her_room(tag: &str) -> (Session, std::sync::mpsc::Sender<NetEvent>) {
    let folder = folder_of(tag);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let film = folder.join("Some Show S01E02.mkv");
    std::fs::write(&film, vec![7u8; 300_000]).unwrap();

    let mut ana = Session::new(egui::Context::default(), None, Some(folder.join("data")));
    ana.name = "Ana".into();
    ana.tmdb_key = None; // never ask the internet from a test
    ana.open_path(&film.to_string_lossy());
    let ctx = ana.ctx.clone();
    let start = Instant::now();
    while !ana.in_room() {
        assert!(start.elapsed() < Duration::from_secs(40), "waited too long for the room to open");
        ana.tick(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    let (arrive, events) = std::sync::mpsc::channel();
    ana.net.events = events;
    (ana, arrive)
}

/// How many odd messages each part gets. More can be asked for by hand, for a long run.
const ROUNDS: usize = 8_000;
/// The last few of the people are on a Lamma from before messages were signed.
const OLDER: usize = 5;

/// Thousands of odd messages under the people's names, with Ana pressing things in between.
fn storm(ana: &mut Session, arrive: &std::sync::mpsc::Sender<NetEvent>, ids: &[String], dice: &mut Dice, rounds: usize, film_runs: bool) {
    let ctx = ana.ctx.clone();
    // Everyone takes a seat first: only people who can be seen in the room are heard.
    for (n, id) in ids.iter().enumerate() {
        let here = Body::Presence { name: format!("Guest {n}"), position: None, paused: true, file: None, ready: false, watching: false, identity: Identity::default(), since_ms: 1 };
        arrive.send(NetEvent::Message { from: id.clone(), body: here, at: Instant::now(), signed: n + OLDER < ids.len() }).unwrap();
    }
    ana.tick(&ctx);
    for round in 0..rounds {
        // Some messages send a room back to its lobby; the film is started again each time.
        if film_runs && round % 32 == 0 && ana.stage == Stage::Lobby {
            ana.begin_countdown(0.0, Duration::ZERO);
        }
        let who = dice.below(ids.len());
        let body = message(dice, ids);
        let body = if dice.below(3) == 0 { bent(dice, &body).unwrap_or(body) } else { body };
        arrive.send(NetEvent::Message { from: ids[who].clone(), body, at: Instant::now(), signed: who + OLDER < ids.len() }).unwrap();
        if round % 16 == 0 {
            ana.tick(&ctx);
        }
        match round % 1009 {
            100 => ana.act(Act::ToggleReady),
            300 => ana.act(Act::TogglePause),
            500 => ana.act(Act::Seek(12.0)),
            700 => ana.act(Act::SyncNow),
            900 => ana.react(Sticker::Character(Reaction::ALL[0])),
            _ => {}
        }
    }
    // A little time, for whatever was set to happen later.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1200) {
        ana.tick(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// After all that, she can still use her room.
fn still_usable(ana: &mut Session) {
    let ctx = ana.ctx.clone();
    ana.change_room(|room| room.save_chat = !room.save_chat);
    ana.draft = "still here".into();
    ana.send_message();
    ana.tick(&ctx);
    assert!(ana.messages.iter().any(|m| m.mine && m.text == "still here"), "Ana's own line is not in her chat");
    ana.leave_room();
    ana.tick(&ctx);
}

#[test]
fn odd_messages_from_the_room_do_not_bring_the_app_down() {
    // SAFETY: this file has one test, and nothing has started reading the environment yet.
    unsafe {
        std::env::set_var("LAMMA_NO_RELAY", "1");
        // Film details and posters are looked up nowhere: nothing here may reach the internet.
        std::env::set_var("LAMMA_TMDB_API", "http://127.0.0.1:9");
        std::env::set_var("LAMMA_TMDB_IMG", "http://127.0.0.1:9");
    }
    let ids: Vec<String> = (1..=30u8).map(|n| iroh::SecretKey::from_bytes(&[n; 32]).public().to_string()).collect();
    let rounds = ROUNDS;
    let mut dice = Dice(0x0dd5_e551_0a5c_4a11);

    // In the lobby.
    let (mut ana, arrive) = ana_in_her_room("lobby");
    storm(&mut ana, &arrive, &ids, &mut dice, rounds, false);
    still_usable(&mut ana);

    // And while the film runs: a friend is there, the room starts, then the same again.
    let (mut ana, arrive) = ana_in_her_room("film");
    let ctx = ana.ctx.clone();
    ana.change_room(|room| room.countdown = 0);
    let here = |name: &str| Body::Presence { name: name.into(), position: Some(0.0), paused: true, file: None, ready: true, watching: false, identity: Identity::default(), since_ms: 1 };
    arrive.send(NetEvent::Message { from: ids[0].clone(), body: here("Ben"), at: Instant::now(), signed: true }).unwrap();
    arrive.send(NetEvent::Message { from: ids[0].clone(), body: Body::Start { position: 0.0 }, at: Instant::now(), signed: true }).unwrap();
    let start = Instant::now();
    while ana.stage != Stage::Watching {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long for the film to start");
        ana.tick(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    storm(&mut ana, &arrive, &ids, &mut dice, rounds, true);
    still_usable(&mut ana);

    // And outside any room: what friends' apps send to an open Lamma.
    let (mut ana, arrive) = ana_in_her_room("friends");
    ana.leave_room();
    let (ctx, me) = (ana.ctx.clone(), ana.me.clone());
    for id in &ids {
        ana.friends.note(id, "A friend", Identity::default(), &Film { fingerprint: "ab12-cd34", title: "Some Film", poster: None }, 1_798_000_000);
    }
    // Fewer of these: every list that arrives is merged and written to disk.
    for round in 0..rounds / 32 {
        arrive.send(from_a_friend(&mut dice, &ids, &me)).unwrap();
        if round % 4 == 0 {
            ana.tick(&ctx);
        }
    }
    ana.tick(&ctx);
    // She can still keep lists of her own.
    let mine = ana.new_list("Friday", &[ids[0].clone()]);
    ana.rename_list(&mine, "Saturday");
    let all: Vec<(String, Vec<String>)> = ana.lists.all.iter().map(|l| (l.id.clone(), l.entries.iter().map(|e| e.id.clone()).collect())).collect();
    for (list, entries) in &all {
        for entry in entries.iter().take(3) {
            ana.vote(list, entry, Vote::In);
            ana.mark_watched(list, entry);
            ana.remove_from_list(list, entry);
        }
    }
    ana.leave_list(&mine);
    ana.tick(&ctx);
    drop(ana);
    for tag in ["lobby", "film", "friends"] {
        let _ = std::fs::remove_dir_all(folder_of(tag));
    }
}
