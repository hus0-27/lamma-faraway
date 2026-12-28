//! A guest whose app is not ours and does not keep to the room's manners: what the room
//! does not let them do. Ana opens the room, Ben is her friend, Carl is the guest.

use lamma_core::net::{Body, Cmd, Net, NetEvent, Sticker};
use lamma_core::session::{Link, Session};
use lamma_core::settings;
use std::time::{Duration, Instant};

fn person(name: &str) -> Session {
    // Films from friends are locked (`lock`): these tests keep watch over them for later.
    // SAFETY: every test here sets the same value before its first session reads it.
    unsafe { std::env::set_var("LAMMA_GET_FILMS", "1") };
    let mut session = Session::new(egui::Context::default(), None, None);
    session.name = name.into();
    session.tmdb_key = None; // never ask the internet from a test
    session
}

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

/// Let the room run for a while, so that whatever was sent has arrived.
fn a_moment(a: &mut Session, b: &mut Session) {
    let start = Instant::now();
    until("a moment to pass", a, b, |_, _| start.elapsed() > Duration::from_secs(3));
}

/// What a test here puts in the temp folder, cleared away when the test is over.
struct Made(Vec<std::path::PathBuf>);

impl Drop for Made {
    fn drop(&mut self) {
        for folder in &self.0 {
            let _ = std::fs::remove_dir_all(folder);
        }
        // Every test here shares this one, so it only goes once it is empty.
        let _ = std::fs::remove_dir(fetched());
    }
}

thread_local! {
    static MADE: std::cell::RefCell<Made> = const { std::cell::RefCell::new(Made(Vec::new())) };
}

/// Ana's room with Ben in it; returns the invite.
fn room(ana: &mut Session, ben: &mut Session, tag: &str) -> String {
    // SAFETY: every test here sets the same values before anything reads them.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    unsafe { std::env::set_var("LAMMA_FETCH_FOLDER", fetched()) };
    let folder = std::env::temp_dir().join(format!("lamma-guests-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    MADE.with(|made| made.borrow_mut().0.push(folder.clone()));
    let film = folder.join("Some Film 2020.mkv");
    std::fs::write(&film, vec![7u8; 300_000]).unwrap();
    ana.open_path(&film.to_string_lossy());
    until("the room to open", ana, ben, |a, _| a.in_room());
    let Link::InRoom { invite } = &ana.link else { unreachable!() };
    let invite = invite.clone();
    ben.join_code = invite.clone();
    ben.join_room();
    until("both to see each other", ana, ben, |a, b| a.members.values().any(|m| m.name == "Ben") && b.members.values().any(|m| m.name == "Ana"));
    until("the crown", ana, ben, |a, b| b.room_host.as_deref() == Some(a.me.as_str()));
    invite
}

/// Where these tests keep what they fetch, instead of the computer's own film folder.
fn fetched() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("lamma-guests-fetched-{}", std::process::id()))
}

fn seat(name: &str) -> Body {
    Body::Presence { name: name.into(), position: None, paused: true, file: None, ready: false, watching: false, identity: Default::default(), since_ms: 1 }
}

/// An app that joined with the invite. With `name` it says who it is, as a real one does.
fn guest(invite: &str, name: Option<&str>) -> (Net, String) {
    let net = Net::start(|| {}, None);
    net.send(Cmd::Open { invite: Some(invite.to_string()) });
    let me = loop {
        if let NetEvent::Joined { me, .. } = net.events.recv_timeout(Duration::from_secs(20)).expect("the guest to join") {
            break me;
        }
    };
    while !matches!(net.events.recv_timeout(Duration::from_secs(20)).expect("the guest to be linked"), NetEvent::Linked) {}
    if let Some(name) = name {
        for _ in 0..3 {
            net.send(Cmd::Send(seat(name)));
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    (net, me)
}

fn chat(id: u64, text: &str) -> Body {
    Body::Chat { id, author: "nobody".into(), text: text.into(), movie_time: 0.0, at: 1 }
}

/// In the room with the invite, never saying who they are: nobody sees them, so nothing
/// they send counts. Once they take a seat they are heard like anyone else.
#[test]
fn someone_without_a_seat_is_not_heard() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "seat");
    let (unseen, unseen_id) = guest(&invite, None);
    std::thread::sleep(Duration::from_millis(500));
    unseen.send(Cmd::Send(chat(5, "from behind the curtain")));
    unseen.send(Cmd::Send(Body::Reaction { sticker: Sticker::Emoji("👋".into()) }));
    a_moment(&mut ana, &mut ben);
    // Longer than words wait for a seat.
    a_moment(&mut ana, &mut ben);
    for session in [&ana, &ben] {
        assert!(!session.messages.iter().any(|m| m.text == "from behind the curtain"), "a line from someone nobody can see was shown in the chat");
        assert!(session.floats.is_empty(), "a reaction from someone nobody can see went over the film");
        assert!(!session.members.contains_key(&unseen_id));
        assert!(session.before_a_seat.is_empty(), "what waited for a seat was not let go");
    }

    // With a seat, they are part of the room.
    unseen.send(Cmd::Send(seat("Carl")));
    until("Carl to be seen", &mut ana, &mut ben, |a, b| a.members.contains_key(&unseen_id) && b.members.contains_key(&unseen_id));
    unseen.send(Cmd::Send(chat(6, "hello, I'm Carl")));
    until("Carl's line", &mut ana, &mut ben, |a, b| [a, b].iter().all(|s| s.messages.iter().any(|m| m.text == "hello, I'm Carl" && m.who == "Carl")));
    assert!(!ben.messages.iter().any(|m| m.text == "from behind the curtain"));
}

/// The network may bring someone's first words a moment before their hello. Those words
/// are not lost: they are heard as soon as the seat is taken.
#[test]
fn words_that_arrive_just_before_the_seat_are_heard() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "early");
    let (carl, carl_id) = guest(&invite, None);
    std::thread::sleep(Duration::from_millis(500));
    carl.send(Cmd::Send(chat(7, "am I early?")));
    let start = Instant::now();
    until("a second to pass", &mut ana, &mut ben, |_, _| start.elapsed() > Duration::from_secs(1));
    assert!(!ben.messages.iter().any(|m| m.text == "am I early?"));
    carl.send(Cmd::Send(seat("Carl")));
    until("Carl's early line", &mut ana, &mut ben, |a, b| [a, b].iter().all(|s| s.members.contains_key(&carl_id) && s.messages.iter().any(|m| m.text == "am I early?" && m.who == "Carl")));
    assert!(ana.before_a_seat.is_empty() && ben.before_a_seat.is_empty());
}

/// A guest's app can put anything into the numbers it sends: "not a number", endless ones.
/// None of it is heard, and what was saved with the film is still there afterwards.
#[test]
fn odd_numbers_from_a_guest_cost_nothing_that_was_saved() {
    let data = std::env::temp_dir().join(format!("lamma-guests-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut ana = Session::new(egui::Context::default(), None, Some(data.clone()));
    ana.name = "Ana".into();
    ana.tmdb_key = None;
    let mut ben = person("Ben");
    let invite = room(&mut ana, &mut ben, "numbers");
    ana.change_room(|room| room.save_chat = true);
    until("the room's settings", &mut ana, &mut ben, |_, b| b.room.save_chat);
    let (carl, carl_id) = guest(&invite, Some("Carl"));
    until("Carl to be seen", &mut ana, &mut ben, |a, _| a.members.contains_key(&carl_id));
    let film = ana.file.as_ref().unwrap().fingerprint.clone();
    let wave = || Sticker::Emoji("👋".into());

    // What a guest may well send.
    carl.send(Cmd::Send(chat(1, "a line worth keeping")));
    carl.send(Cmd::Send(Body::Moment { id: 1, at: 10.0, sticker: wave() }));
    carl.send(Cmd::Send(Body::LastPlace { at: 600.0 }));
    until("the guest's line, moment and place", &mut ana, &mut ben, |a, _| a.messages.len() == 1 && a.moments.len() == 1 && a.last_places.len() == 1);

    // And what no film has.
    for (n, odd) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300].into_iter().enumerate() {
        let id = 100 + n as u64;
        carl.send(Cmd::Send(Body::Chat { id, author: "nobody".into(), text: "odd".into(), movie_time: odd, at: 2 }));
        carl.send(Cmd::Send(Body::Moment { id, at: odd, sticker: wave() }));
        carl.send(Cmd::Send(Body::LastPlace { at: odd }));
        carl.send(Cmd::Send(Body::Intro { start: odd, length: 90.0 }));
        carl.send(Cmd::Send(Body::Seek { position: odd }));
        carl.send(Cmd::Send(Body::Start { position: odd }));
        carl.send(Cmd::Send(Body::StartAt { position: odd }));
    }
    carl.send(Cmd::Send(chat(2, "the last line")));
    until("the guest's last line", &mut ana, &mut ben, |a, _| a.messages.iter().any(|m| m.id == 2));
    a_moment(&mut ana, &mut ben);

    assert_eq!(ana.messages.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2], "a line with a time no film has was heard");
    assert_eq!(ana.moments.iter().map(|m| m.id).collect::<Vec<_>>(), [1]);
    assert_eq!(ana.last_places.iter().map(|p| p.at).collect::<Vec<_>>(), [600.0]);
    assert!(ana.in_lobby() && ana.start_at.is_none(), "a start from a time no film has was followed");
    // The same on disk, and nothing had to be set aside.
    assert_eq!(settings::load_chat(&data, &film).iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(settings::load_moments(&data, &film).len(), 1);
    assert_eq!(settings::load_last_places(&data, &film).iter().map(|p| p.at).collect::<Vec<_>>(), [600.0]);
    for kind in ["saved-chat", "moments", "places"] {
        let names: Vec<String> = std::fs::read_dir(data.join(kind)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [format!("{film}.json")], "in {kind}");
    }
    std::fs::remove_dir_all(&data).ok();
}

/// Two guests offer a "film" that is in fact text: a list of other things to open. Ben
/// presses Fetch. What arrives first is looked at before anything is kept or played: the
/// fetch stops by itself, nothing of it stays on Ben's computer, and Ben is as he was.
#[test]
fn a_film_from_a_guest_that_is_text_is_not_kept() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "text-film");
    let folder = std::env::temp_dir().join(format!("lamma-guests-list-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let list = folder.join("Other Film 2021.mkv");
    std::fs::write(&list, "#EXTM3U\nhttp://example.invalid/a.mkv\n").unwrap();
    let (size, fingerprint) = lamma_core::media::fingerprint(&list.to_string_lossy()).unwrap();
    let offer = |name: &str| Body::Presence {
        name: name.into(),
        position: None,
        paused: true,
        file: Some(lamma_core::net::FileInfo { name: "Other Film 2021.mkv".into(), size, fingerprint: fingerprint.clone(), duration: 0.0, fetching: None, sharing: true }),
        ready: false,
        watching: false,
        identity: Default::default(),
        since_ms: 1,
    };
    // Two of them, so that theirs is the film most people in the room have.
    let guests: Vec<(Net, &str)> = ["Carl", "Dora"].into_iter().map(|name| (guest(&invite, Some(name)).0, name)).collect();
    for (net, _) in &guests {
        net.share.offer(Some((fingerprint.clone(), list.clone())));
        net.share.set_allowed(true);
    }
    let say = |guests: &[(Net, &str)]| guests.iter().for_each(|(net, name)| net.send(Cmd::Send(offer(name))));
    let start = Instant::now();
    while ben.fetchable().is_none_or(|(film, _)| film.fingerprint != fingerprint) {
        assert!(start.elapsed() < Duration::from_secs(40), "Ben never saw the guests' film");
        say(&guests);
        a_moment(&mut ana, &mut ben);
    }
    assert!(ben.file.is_none() && ben.fetch.is_none());
    ben.start_fetch();
    assert!(ben.fetch.is_some(), "the fetch did not start");
    let start = Instant::now();
    while ben.fetch.is_some() {
        assert!(start.elapsed() < Duration::from_secs(40), "a film that is text was fetched like any other");
        say(&guests);
        until("a little while", &mut ana, &mut ben, |_, _| start.elapsed().subsec_millis() > 500);
    }
    assert!(ben.file.is_none(), "Ben still counts it as his film");
    let left: Vec<String> = std::fs::read_dir(fetched()).map_or(Vec::new(), |files| files.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|name| name.contains("Other Film")).collect());
    assert!(left.is_empty(), "something of it was kept: {left:?}");
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_guest_cannot_freeze_the_rooms_settings() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "settings");
    let (carl, carl_id) = guest(&invite, Some("Carl"));
    until("Carl to be seen", &mut ana, &mut ben, |a, b| a.members.contains_key(&carl_id) && b.members.contains_key(&carl_id));
    let settings = |rev: u64, controller: Option<&str>| Body::Settings(settings::RoomSettings { rev, controller: controller.map(str::to_string), margin: 255, countdown: 255, ..Default::default() });

    // "Only I steer", with numbers no screen offers and the largest count of changes there is.
    carl.send(Cmd::Send(settings(u64::MAX, Some(&carl_id))));
    a_moment(&mut ana, &mut ben);
    assert!(ben.room.countdown <= 5 && ben.room.margin <= 3, "the room took a countdown of {} s and a drift of {} s", ben.room.countdown, ben.room.margin);

    // Ana changes the room as on any evening, and it still reaches Ben.
    ana.change_room(|room| room.countdown = 0);
    ana.change_room(|room| room.controller = None);
    let start = Instant::now();
    until("a moment to pass", &mut ana, &mut ben, |_, b| (b.room.controller.is_none() && b.room.countdown == 0) || start.elapsed() > Duration::from_secs(8));
    assert!(ben.room.controller.is_none() && ben.room.countdown == 0, "after the guest's message nobody could change the room's settings again");

    // A count from a good way ahead is a change like any other: the next one still follows it.
    carl.send(Cmd::Send(settings(1 << 40, Some(&carl_id))));
    until("Carl's change", &mut ana, &mut ben, |a, b| a.room.controller.as_deref() == Some(carl_id.as_str()) && b.room.controller.as_deref() == Some(carl_id.as_str()));
    assert_eq!((ben.room.margin, ben.room.countdown), (3, 5));
    ana.change_room(|room| room.controller = None);
    until("the controls to come back", &mut ana, &mut ben, |a, b| a.room.controller.is_none() && b.room.controller.is_none());

    // And the controls cannot be handed to someone who is not in the room.
    carl.send(Cmd::Send(settings(ana.room.rev + 1, Some("nobody at all"))));
    a_moment(&mut ana, &mut ben);
    assert!(ana.room.controller.is_none() && ben.room.controller.is_none(), "the controls went to someone who is not there");
}

#[test]
fn a_guest_cannot_take_the_crown_or_cover_the_picture() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "crown");
    let (carl, carl_id) = guest(&invite, Some("Carl"));
    until("Carl to be seen", &mut ana, &mut ben, |a, b| a.members.contains_key(&carl_id) && b.members.contains_key(&carl_id));

    carl.send(Cmd::Send(Body::Host { id: carl_id.clone() }));
    carl.send(Cmd::Send(Body::Cover { on: true }));
    a_moment(&mut ana, &mut ben);
    assert_eq!(ben.room_host.as_deref(), Some(ana.me.as_str()), "the guest wears the crown because their app said so");
    assert!(ben.covered.is_none(), "the guest covered Ben's picture");
    assert!(ana.is_owner() && ana.covered.is_none());
    // The room itself says who opened it, and Ben has checked.
    assert_eq!(ben.opened.as_ref().map(|(id, _)| id.as_str()), Some(ana.me.as_str()));

    // Dora comes in while Carl keeps saying it and Ana is not looking: Ben passes the proof on.
    let mut dora = person("Dora");
    dora.join_code = invite.clone();
    dora.join_room();
    let start = Instant::now();
    while dora.opened.is_none() || start.elapsed() < Duration::from_secs(4) {
        assert!(start.elapsed() < Duration::from_secs(40), "Dora never learned who opened the room");
        for body in [seat("Carl"), Body::Host { id: carl_id.clone() }, Body::Cover { on: true }] {
            carl.send(Cmd::Send(body));
        }
        let round = Instant::now();
        until("a little while", &mut ben, &mut dora, |_, _| round.elapsed() > Duration::from_millis(200));
    }
    assert_eq!(dora.room_host.as_deref(), Some(ana.me.as_str()), "a newcomer took the guest for the host");
    assert!(dora.covered.is_none(), "the guest covered the newcomer's picture");
}

#[test]
fn where_nothing_proves_who_opened_the_room_the_first_crown_stays() {
    // SAFETY: every test here sets the same value before anything reads it.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    // A room that Olga opened. Ben comes in and, from then on, hears only what this test says:
    // as in a room from an older Lamma, nobody shows him the proof.
    let olga = Net::start(|| {}, None);
    olga.send(Cmd::Open { invite: None });
    let (olga_id, invite, proof) = loop {
        if let NetEvent::Joined { me, invite, opened } = olga.events.recv_timeout(Duration::from_secs(20)).expect("the room to open") {
            break (me, invite, opened.expect("a new room has a proof"));
        }
    };
    let (_xena, xena_id) = guest(&invite, None);
    let (_yann, yann_id) = guest(&invite, None);
    let mut ben = person("Ben");
    ben.join_code = invite.clone();
    ben.join_room();
    let ctx = ben.ctx.clone();
    let start = Instant::now();
    while !ben.in_room() {
        assert!(start.elapsed() < Duration::from_secs(40), "waited too long for Ben to come in");
        ben.tick(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    let (arrive, events) = std::sync::mpsc::channel();
    ben.net.events = events;
    let hears = |ben: &mut Session, from: &str, body: Body| {
        arrive.send(NetEvent::Message { from: from.to_string(), body, at: Instant::now(), signed: true }).unwrap();
        ben.tick(&ctx);
    };
    hears(&mut ben, &xena_id, seat("Xena"));
    hears(&mut ben, &yann_id, seat("Yann"));

    // The first word fills the gap.
    hears(&mut ben, &xena_id, Body::Host { id: xena_id.clone() });
    assert_eq!(ben.room_host.as_deref(), Some(xena_id.as_str()));
    // A later "the host is me" takes nothing, and neither does a proof that proves nothing.
    hears(&mut ben, &yann_id, Body::Host { id: yann_id.clone() });
    hears(&mut ben, &yann_id, Body::Cover { on: true });
    hears(&mut ben, &yann_id, Body::OpenedBy { id: yann_id.clone(), proof: vec![9; 16] });
    hears(&mut ben, &yann_id, Body::OpenedBy { id: yann_id.clone(), proof: proof.clone() });
    assert_eq!(ben.room_host.as_deref(), Some(xena_id.as_str()), "the crown went to whoever said so last");
    assert!(ben.covered.is_none() && ben.opened.is_none());
    // Xena covers the picture, as the host may.
    hears(&mut ben, &xena_id, Body::Cover { on: true });
    assert!(ben.covered.is_some());

    // The real proof, whoever passes it on, settles it: Olga opened the room, and what
    // someone else covered is uncovered.
    hears(&mut ben, &yann_id, Body::OpenedBy { id: olga_id.clone(), proof });
    assert_eq!(ben.room_host.as_deref(), Some(olga_id.as_str()));
    assert!(ben.covered.is_none() && ben.opened.is_some());
    hears(&mut ben, &xena_id, Body::Host { id: xena_id.clone() });
    hears(&mut ben, &xena_id, Body::Cover { on: true });
    assert_eq!(ben.room_host.as_deref(), Some(olga_id.as_str()));
    assert!(ben.covered.is_none(), "someone who did not open the room covered the picture");
}


/// What a room tells a newcomer is heard by everyone in it. So when a crowd comes in at the
/// same moment, each app says it once for the first and once more for the rest, not once
/// for every one of them.
#[test]
fn a_crowd_coming_in_is_told_about_the_room_together() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "crowd");
    let (wendy, _) = guest(&invite, Some("Wendy"));
    a_moment(&mut ana, &mut ben);
    a_moment(&mut ana, &mut ben);
    while wendy.events.try_recv().is_ok() {}

    // From here on Ben hears what this test says: twenty people take a seat in one moment.
    let (arrive, events) = std::sync::mpsc::channel();
    ben.net.events = events;
    for n in 0..20 {
        arrive.send(NetEvent::Message { from: format!("one-of-the-crowd-{n}"), body: seat(&format!("Guest {n}")), at: Instant::now(), signed: true }).unwrap();
    }
    let start = Instant::now();
    until("the crowd to be told", &mut ana, &mut ben, |_, _| start.elapsed() > Duration::from_millis(4500));
    assert!(ben.members.len() >= 21, "the crowd took its seats");
    let me = ben.me.clone();
    let told = std::iter::from_fn(|| wendy.events.try_recv().ok()).filter(|event| matches!(event, NetEvent::Message { from, body: Body::Host { .. }, .. } if *from == me)).count();
    assert_eq!(told, 2, "Ben told the room about itself {told} times for one crowd");
}

/// A guest whose program writes a thousand lines of chat in one moment: the room hears the
/// first sixty or so, and a friend's line after them arrives as always.
#[test]
fn a_flood_of_chat_from_a_guest_is_heard_only_so_far() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "flood");
    let (carl, _) = guest(&invite, Some("Carl"));
    until("Carl to be seen", &mut ana, &mut ben, |a, b| a.members.len() == 2 && b.members.len() == 2);
    for n in 0..1000 {
        carl.send(Cmd::Send(chat(5000 + n, &format!("line {n}"))));
    }
    carl.send(Cmd::Send(Body::Seek { position: 12.0 }));
    a_moment(&mut ana, &mut ben);
    ana.draft = "still here".into();
    ana.send_message();
    until("Ana's line to arrive", &mut ana, &mut ben, |_, b| b.messages.iter().any(|m| m.text == "still here"));
    a_moment(&mut ana, &mut ben);
    for (name, session) in [("Ana", &ana), ("Ben", &ben)] {
        let from_carl = session.messages.iter().filter(|m| m.who == "Carl").count();
        assert!((1..=75).contains(&from_carl), "{name} kept {from_carl} of Carl's thousand lines");
    }
}

/// A guest whose program shares fifty subtitle files one after the other: the room takes
/// the first few, not each of them in turn.
#[test]
fn a_guest_cannot_swap_the_subtitles_over_and_over() {
    let (mut ana, mut ben) = (person("Ana"), person("Ben"));
    let invite = room(&mut ana, &mut ben, "subs");
    let (carl, _) = guest(&invite, Some("Carl"));
    until("Carl to be seen", &mut ana, &mut ben, |a, b| a.members.len() == 2 && b.members.len() == 2);
    let text = std::env::temp_dir().join(format!("lamma-guests-subs-{}.srt", std::process::id()));
    std::fs::write(&text, "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
    let mut shared = Vec::new();
    for _ in 0..50 {
        let file = lamma_core::subs::Subtitle::from_file(&text.to_string_lossy(), "Carl").unwrap();
        for (index, total, data) in file.pieces() {
            carl.send(Cmd::Send(Body::Subtitle { id: file.id, name: file.name.clone(), index, total, data }));
        }
        shared.push(file.id);
    }
    carl.send(Cmd::Send(chat(77, "that is all of them")));
    until("Carl's last word", &mut ana, &mut ben, |a, b| a.messages.iter().any(|m| m.id == 77) && b.messages.iter().any(|m| m.id == 77));
    a_moment(&mut ana, &mut ben);
    let _ = std::fs::remove_file(&text);
    for (name, session) in [("Ana", &ana), ("Ben", &ben)] {
        let took = session.subtitle.as_ref().map(|s| s.id).and_then(|id| shared.iter().position(|shared| *shared == id));
        assert!(took.is_some_and(|nth| nth < 3), "{name} took Carl's subtitle file number {:?} of 50", took.map(|nth| nth + 1));
    }
}
