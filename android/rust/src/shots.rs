//! Pictures of the phone's screens without a phone, to hold beside the guides:
//!
//!     LAMMA_NO_RELAY=1 LAMMA_SHOTS=/some/folder cargo test shots -- --ignored
//!
//! The app draws the same shapes it draws on Android; this colours them in slowly, on the
//! computer. The people and films are made up. What Android itself adds (the keyboard, the
//! film, the blur behind a sheet) is missing, so it never replaces looking at a phone.

use crate::app::{App, News};
use crate::room::Over;
use egui::{ImageData, Mesh, RawInput, Rect, TextureId, epaint::Primitive, pos2, vec2};
use image::{Rgba, RgbaImage};
use lamma_core::friends::{Film, Friends};
use lamma_core::knock::{RoomPeek, Status};
use lamma_core::net::FileInfo;
use lamma_core::lists::Vote;
use lamma_core::session::{Link, Matching, Member, Stage};
use lamma_core::tmdb::Found;
use lamma_design::identity::{Badge, Character, Face, Identity};
use lamma_design::mobile::insets::Insets;
use lamma_design::mobile::navbar::Tab;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

const SIZE: egui::Vec2 = vec2(360.0, 780.0);
const DENSITY: f32 = 2.0;

struct Camera {
    ctx: egui::Context,
    app: App,
    textures: HashMap<TextureId, egui::ColorImage>,
    time: f64,
    size: egui::Vec2,
    folder: PathBuf,
    row: Vec<RgbaImage>,
}

fn look(image: &egui::ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = image.size;
    // A pattern (the doodles behind the You page) goes on past its edges, as on the phone.
    let on = |at: f32| if (-0.01..=1.01).contains(&at) { at } else { at.rem_euclid(1.0) };
    let (u, v) = (on(u), on(v));
    let (x, y) = ((u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0), (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| image.pixels[y * w + x].to_array().map(f32::from);
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

fn fill(out: &mut RgbaImage, clip: Rect, mesh: &Mesh, texture: &egui::ColorImage) {
    let (cx0, cy0) = ((clip.left() * DENSITY).max(0.0) as i32, (clip.top() * DENSITY).max(0.0) as i32);
    let (cx1, cy1) = (((clip.right() * DENSITY) as i32).min(out.width() as i32), ((clip.bottom() * DENSITY) as i32).min(out.height() as i32));
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
        let [pa, pb, pc] = [a, b, c].map(|v| v.pos * DENSITY);
        let area = (pb - pa).x * (pc - pa).y - (pb - pa).y * (pc - pa).x;
        if area.abs() < 1e-6 {
            continue;
        }
        let x0 = (pa.x.min(pb.x).min(pc.x).floor() as i32).max(cx0);
        let x1 = (pa.x.max(pb.x).max(pc.x).ceil() as i32).min(cx1);
        let y0 = (pa.y.min(pb.y).min(pc.y).floor() as i32).max(cy0);
        let y1 = (pa.y.max(pb.y).max(pc.y).ceil() as i32).min(cy1);
        // A pixel on an edge two triangles share belongs to one of them only.
        let owns = |from: egui::Pos2, to: egui::Pos2| { let d = (to - from) * area.signum(); d.y < 0.0 || (d.y == 0.0 && d.x > 0.0) };
        let own = [owns(pb, pc), owns(pc, pa), owns(pa, pb)];
        for y in y0..y1 {
            for x in x0..x1 {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let side = |u: egui::Pos2, v: egui::Pos2| ((v - u).x * (p - u).y - (v - u).y * (p - u).x) / area;
                let w = [side(pb, pc), side(pc, pa), side(pa, pb)];
                if (0..3).any(|i| w[i] < 0.0 || (w[i] == 0.0 && !own[i])) {
                    continue;
                }
                let mix = |f: &dyn Fn(&egui::epaint::Vertex) -> f32| w[0] * f(&a) + w[1] * f(&b) + w[2] * f(&c);
                let seen = look(texture, mix(&|v| v.uv.x), mix(&|v| v.uv.y));
                let tint: [f32; 4] = std::array::from_fn(|i| mix(&|v| f32::from(v.color.to_array()[i])));
                let src: [f32; 4] = std::array::from_fn(|i| seen[i] * tint[i] / 255.0);
                let dst = out.get_pixel_mut(x as u32, y as u32);
                for i in 0..4 {
                    dst.0[i] = (src[i] + f32::from(dst.0[i]) * (1.0 - src[3] / 255.0)).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

impl Camera {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("lamma-shots-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        // SAFETY: set before the app and its threads exist. Films of the pictures never land among real ones.
        unsafe { std::env::set_var("LAMMA_FETCH_FOLDER", folder.join("fetched")) };
        let ctx = egui::Context::default();
        let app = App::new(&ctx, Err("no player on this stage".into()), folder.clone());
        let out = PathBuf::from(std::env::var("LAMMA_SHOTS").expect("LAMMA_SHOTS: where to put the pictures"));
        std::fs::create_dir_all(&out).unwrap();
        Self { ctx, app, textures: HashMap::new(), time: 0.0, size: SIZE, folder: out, row: Vec::new() }
    }

    fn keep(&mut self, new: egui::TexturesDelta) {
        for (id, delta) in new.set {
            let image = match &delta.image {
                ImageData::Color(image) => (**image).clone(),
                ImageData::Font(font) => egui::ColorImage { size: font.size, pixels: font.srgba_pixels(None).collect() },
            };
            match delta.pos {
                None => drop(self.textures.insert(id, image)),
                Some([x, y]) => {
                    let whole = self.textures.get_mut(&id).unwrap();
                    for row in 0..image.size[1] {
                        let to = (y + row) * whole.size[0] + x;
                        whole.pixels[to..to + image.size[0]].copy_from_slice(&image.pixels[row * image.size[0]..(row + 1) * image.size[0]]);
                    }
                }
            }
        }
    }

    /// Let a second pass, then take the picture.
    fn shoot(&mut self, name: &str, mut stage: impl FnMut(&mut App)) {
        let mut last = None;
        for _ in 0..20 {
            self.time += 0.05;
            self.ctx.all_styles_mut(|s| s.debug.show_unaligned = false);
            let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size)), time: Some(self.time), max_texture_side: Some(8192), ..Default::default() };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(DENSITY);
            let app = &mut self.app;
            stage(app);
            let insets = if self.size.x > self.size.y { Insets::from_pixels(0.0, 0.0, 80.0, 0.0, DENSITY) } else { Insets::from_pixels(64.0, 48.0, 0.0, 0.0, DENSITY) };
            let mut news = Some(News { insets, ..Default::default() });
            let out = self.ctx.run(raw, |ctx| app.frame(ctx, news.take().unwrap_or_default()));
            self.keep(out.textures_delta);
            last = Some(out.shapes);
        }
        // `LAMMA_ONLY=late,ready`: everything still runs, and only these are drawn.
        if std::env::var("LAMMA_ONLY").is_ok_and(|only| !only.split(',').any(|part| name.contains(part))) {
            return;
        }
        let mut picture = RgbaImage::from_pixel((self.size.x * DENSITY) as u32, (self.size.y * DENSITY) as u32, Rgba([14, 13, 18, 255]));
        for part in self.ctx.tessellate(last.unwrap(), DENSITY) {
            if let Primitive::Mesh(mesh) = part.primitive {
                if let Some(texture) = self.textures.get(&mesh.texture_id) {
                    fill(&mut picture, part.clip_rect, &mesh, texture);
                }
            }
        }
        picture.save(self.folder.join(format!("{name}.png"))).unwrap();
        self.row.push(picture);
    }

    /// A finger down and up at `at`, then long enough for it to be a single tap.
    fn tap(&mut self, at: egui::Pos2, mut stage: impl FnMut(&mut App)) {
        for step in 0..14 {
            self.time += 0.05;
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let events = match step {
                2 => vec![egui::Event::PointerMoved(at), press(true)],
                3 => vec![press(false), egui::Event::PointerGone],
                _ => Vec::new(),
            };
            let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size)), time: Some(self.time), max_texture_side: Some(8192), events, ..Default::default() };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(DENSITY);
            stage(&mut self.app);
            let insets = if self.size.x > self.size.y { Insets::from_pixels(0.0, 0.0, 80.0, 0.0, DENSITY) } else { Insets::from_pixels(64.0, 48.0, 0.0, 0.0, DENSITY) };
            let mut news = Some(News { insets, ..Default::default() });
            let app = &mut self.app;
            let out = self.ctx.run(raw, |ctx| app.frame(ctx, news.take().unwrap_or_default()));
            self.keep(out.textures_delta);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// The pictures since the last row, side by side.
    fn row(&mut self, name: &str) {
        let row = std::mem::take(&mut self.row);
        if row.is_empty() {
            return;
        }
        let (w, h) = (row.iter().map(|p| p.width() + 16).sum(), row.iter().map(|p| p.height()).max().unwrap());
        let mut all = RgbaImage::from_pixel(w, h, Rgba([90, 90, 90, 255]));
        let mut x = 0;
        for picture in row {
            image::imageops::replace(&mut all, &picture, x, 0);
            x += i64::from(picture.width()) + 16;
        }
        all.save(self.folder.join(format!("{name}.png"))).unwrap();
    }
}

fn who(character: Character, badge: Badge, face: Face) -> Identity {
    Identity { character, badge, face }
}

/// Made-up friends, each with something to say.
fn friends(app: &mut App) {
    let now = chrono::Utc::now().timestamp();
    let mut list = Friends::default();
    let film = |fingerprint: &'static str, title: &'static str| Film { fingerprint, title, poster: None };
    list.note("sara", "Sara", who(Character::Owl, Badge::Yellow, Face::Happy), &film("a", "Harbour Lights"), now - 86_400 * 4);
    list.note("amine", "Amine", who(Character::Penguin, Badge::Green, Face::Sleepy), &film("a", "Harbour Lights"), now - 86_400 * 3);
    list.note("rania", "Rania", who(Character::Cloud, Badge::Blue, Face::Happy), &film("b", "The Long Ridge"), now - 86_400);
    list.note("yacine", "Yacine", who(Character::Cat, Badge::Orange, Face::Laugh), &film("b", "The Long Ridge"), now - 86_400 * 9);
    list.note("yacine", "Yacine", who(Character::Cat, Badge::Orange, Face::Laugh), &film("c", "موعد في بيروت"), now - 3_600);
    app.session.friends = list;
}

fn online(app: &mut App) {
    let status = |name: &str, room| Some(Status { name: name.into(), identity: Identity::default(), room });
    let room = RoomPeek { film: "Harbour Lights".into(), people: vec!["Rania".into(), "Sara".into()], invite: "x".into() };
    app.session.friend_status.insert("yacine".into(), (status("Yacine", None), Instant::now()));
    app.session.friend_status.insert("rania".into(), (status("Rania", Some(room)), Instant::now()));
}

fn member(name: &str, identity: Identity, ready: bool, file: bool) -> Member {
    let file = file.then(|| FileInfo { name: "The.Long.Ridge.2024.1080p.mkv".into(), size: 4_200_000_000, fingerprint: "b".into(), duration: 7_860.0, fetching: None, sharing: true });
    Member { name: name.into(), claim: identity, since_ms: 0, joined: Instant::now(), last_seen: Instant::now(), rtt: Some(40.0), position: None, paused: true, file, ready, watching: false }
}

fn in_a_room(app: &mut App) {
    app.session.stage = Stage::Lobby;
    app.session.link = Link::InRoom { invite: "ab".repeat(40) };
    app.session.members.insert("amine".into(), member("Amine", who(Character::Penguin, Badge::Green, Face::Happy), true, true));
}

#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots() {
    let mut camera = Camera::new();
    camera.app.session.name = "Hussam".into();
    camera.app.session.toasts.resolve("player");
    friends(&mut camera.app);
    camera.shoot("home", online);
    camera.shoot("home-hidden", |app| app.session.prefs.show_online = false);
    camera.app.session.prefs.show_online = true;
    camera.app.open_friend("rania");
    camera.shoot("friend", online);
    camera.app.overs.open = None;
    camera.app.open_friend("yacine");
    camera.shoot("friend-online", online);
    camera.app.overs.open = None;
    camera.row("row-friends");
    camera.app.tab = Tab::You;
    camera.shoot("settings", |_| {});
    camera.app.tab = Tab::Home;
    let lobby = |app: &mut App| {
        in_a_room(app);
        online(app);
        // The curtain's pictures are unpacked beside us.
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    camera.shoot("lobby-enter", lobby);
    std::thread::sleep(std::time::Duration::from_secs(2));
    camera.shoot("lobby", lobby);
    camera.app.open_over(Over::Invite);
    camera.shoot("lobby-invite", lobby);
    camera.app.overs.open = None;
    // A file another app sent, waiting for its answer.
    let sent = std::env::temp_dir().join(format!("lamma-shots-{}", std::process::id())).join("offered");
    std::fs::create_dir_all(&sent).unwrap();
    std::fs::write(sent.join("The.Long.Ridge.2024.1080p.WEB.x264.English.srt"), "1\n00:00:01,000 --> 00:00:02,000\nHi\n".repeat(1400)).unwrap();
    camera.app.offered(&sent.join("The.Long.Ridge.2024.1080p.WEB.x264.English.srt").to_string_lossy());
    camera.shoot("lobby-share", lobby);
    camera.app.answer_offer(false);
    camera.row("row-lobby");
    let skipping = |app: &mut App| {
        in_a_room(app);
        let text = "WEBVTT MovieContentFilter 1.1.0\n\n00:10:00.000 --> 00:10:20.000\nsex=high\n\n00:20:00.000 --> 00:20:04.000\nviolence=medium\n\n00:30:00.000 --> 00:30:01.000\nprofanity=low\n";
        app.session.skips = Some(lamma_core::skips::parse("The.Long.Ridge.2024.mcf", text).unwrap());
        app.session.skip_filter.shift = 1.0;
    };
    camera.shoot("lobby-skips", skipping);
    camera.app.open_over(Over::Settings);
    camera.shoot("lobby-settings", skipping);
    camera.app.overs.open = None;
    let watching = |app: &mut App| {
        in_a_room(app);
        app.session.stage = Stage::Watching;
    };
    camera.app.session.skips = None;
    camera.app.session.covered = Some(("Hussam".into(), Instant::now()));
    camera.shoot("watch-covered", watching);
    camera.app.session.covered = None;
    camera.row("row-watch");
    camera.app.session.link = Link::Solo;
    camera.app.session.stage = Stage::Lobby;
    camera.app.session.members.clear();
    let me = camera.app.session.me.clone();
    let id = camera.app.session.new_list("Friday nights", &["yacine".into(), "sara".into()]);
    camera.app.session.new_list("With Rania", &["rania".into()]);
    let film = |id: u64, title: &str, year: &str, series: bool| Found { series, id, title: title.into(), year: year.into(), poster: None, overview: "A lighthouse keeper finds a boat with nobody on it, and a list of names that ends with hers.".into(), rating: 7.9 };
    camera.app.session.tmdb_key = None;
    for (n, f) in [film(1, "Harbour Lights", "2023", true), film(2, "The Long Ridge", "2024", false), film(3, "موعد في بيروت", "2019", false)].iter().enumerate() {
        camera.app.session.add_to_list(&id, f, Some("https://www.tiktok.com/@films/video/1".into()));
        let list = camera.app.session.lists.get_mut(&id).unwrap();
        let entry = list.entries.last_mut().unwrap();
        entry.votes.insert("sara".into(), (Vote::In, 1));
        match n {
            0 => drop(entry.votes.insert("yacine".into(), (Vote::In, 1))),
            1 => drop(entry.votes.remove(&me)),
            _ => {}
        }
        entry.trailer = Some("abc".into());
        entry.length = if n == 0 { 2 } else { 118 };
        entry.genres = vec!["Drama".into(), "Mystery".into()];
    }
    camera.app.session.toasts = Default::default();
    camera.size = egui::vec2(360.0, 1000.0);
    camera.shoot("home-lists", online);
    camera.size = SIZE;
    camera.app.shared("");
    camera.app.session.toasts = Default::default();
    let look = film(2, "The Long Ridge", "2024", false);
    camera.shoot("list-find", move |app| app.session.matching = Some(Matching { list: String::new(), asked: "long ridge".into(), source: None, found: Some(Ok(vec![look.clone(), look.clone()])) }));
    camera.app.session.matching = None;
    let entry = camera.app.session.lists.get_mut(&id).unwrap().entries[0].clone();
    camera.app.show_entry(&id, &entry);
    camera.shoot("list-entry", |_| {});
    camera.app.overs.open = None;
    camera.app.start_list();
    camera.shoot("list-new", |_| {});
    camera.row("row-lists");
    camera.app.overs.open = None;
    camera.app.tab = Tab::You;
    camera.app.session.prefs.relay = "https://relay.example.com/?token=secret".into();
    camera.size = egui::vec2(360.0, 1250.0);
    camera.shoot("settings-all", |_| {});
    camera.size = SIZE;
    camera.app.open_relay();
    camera.shoot("relay", |_| {});
    camera.row("row-settings");
    camera.app.overs.open = None;
    camera.app.open_me();
    camera.app.session.prefs.name = "Hussam".into();
    camera.shoot("me", |_| std::thread::sleep(std::time::Duration::from_millis(15)));
    camera.app.session.members.insert("yacine".into(), member("Yacine", who(Character::Cat, Badge::Orange, Face::Laugh), true, true));
    camera.app.session.members.insert("rania".into(), member("Rania", who(Character::Cloud, Badge::Blue, Face::Happy), true, true));
    camera.app.session.prefs.identity.badge = Badge::Cyan;
    camera.shoot("me-in-a-room", |app| { in_a_room(app); app.session.resolve_identities(); });
    camera.size = egui::vec2(412.0, 892.0);
    camera.shoot("me-a36", |app| { in_a_room(app); app.session.resolve_identities(); });
    camera.row("row-me");
    camera.size = vec2(780.0, 360.0);
    camera.shoot("me-sideways", |app| { in_a_room(app); app.session.resolve_identities(); });
}

/// Fingers on the real screens (`LAMMA_SHOTS`, as above): what is open closes with a tap beside it.
#[test]
#[ignore = "needs a folder, like the pictures"]
fn taps() {
    let mut camera = Camera::new();
    camera.app.session.toasts = Default::default();
    let watching = |app: &mut App| {
        in_a_room(app);
        app.session.stage = Stage::Watching;
        app.session.members.get_mut("amine").unwrap().watching = true;
        app.pretend = Some((1_600.0, 7_860.0));
    };
    camera.size = vec2(780.0, 360.0);
    let film = pos2(300.0, 130.0);
    camera.tap(pos2(300.0, 5.0), watching);
    // The chat over the film: a tap in it keeps it, a tap on the film closes it.
    camera.app.watch.chat = true;
    camera.tap(pos2(620.0, 150.0), watching);
    assert!(camera.app.watch.chat, "a tap in the chat keeps it");
    camera.tap(film, watching);
    assert!(!camera.app.watch.chat, "a tap on the film closes the chat");
    // The reactions go first, alone.
    (camera.app.watch.chat, camera.app.session.tray_open) = (true, true);
    camera.tap(film, watching);
    assert_eq!((camera.app.watch.chat, camera.app.session.tray_open), (true, false));
    camera.app.watch.chat = false;
    camera.size = SIZE;
    camera.tap(pos2(180.0, 60.0), watching);
    camera.app.session.tray_open = true;
    camera.app.session.autohide.hide_now();
    camera.tap(pos2(180.0, 60.0), watching);
    assert!(!camera.app.session.tray_open, "upright, a tap on the film closes the reactions");
    assert!(camera.app.session.autohide.visible_now(), "and leaves the controls");

    // The icon chooser: a tap on a character wears it.
    let mut camera = Camera::new();
    camera.app.session.toasts = Default::default();
    camera.app.open_me();
    let before = camera.app.session.prefs.identity.character;
    let (first, second) = (Character::ALL[0], Character::ALL[1]);
    camera.tap(pos2(46.0, 32.0 + 204.0 + 66.0 + 30.0), |_| {});
    assert_eq!(camera.app.session.prefs.identity.character, first, "from {before:?}");
    camera.tap(pos2(46.0 + 67.0, 32.0 + 204.0 + 66.0 + 30.0), |_| {});
    assert_eq!(camera.app.session.prefs.identity.character, second);

    // An invite link puts the You page away, or the room would open behind it.
    camera.app.open_join("");
    assert!(!camera.app.me.open);
    camera.app.close_join();

    // History: the card opens its sheet, asks twice before it forgets, and forgets.
    camera.app.tab = Tab::History;
    camera.app.session.history.movies = vec![past("Harbour Lights", 1, 900.0, &[], None), past("The Long Ridge", 2, 900.0, &[], None)];
    // Its film is still open from the room we left.
    camera.app.session.file = Some(lamma_core::media::LocalFile { path: "/nowhere".into(), name: String::new(), size: 0, fingerprint: camera.app.session.history.movies[0].fingerprint.clone() });
    camera.app.session.watched = true;
    camera.tap(pos2(200.0, 190.0), |_| {});
    assert_eq!(camera.app.overs.open, Some(Over::Past));
    camera.shoot("taps-history", |_| {});
    camera.tap(pos2(180.0, 693.0), |_| {});
    assert_eq!(camera.app.session.history.movies.len(), 2, "asked first");
    camera.shoot("taps-history-sure", |_| {});
    camera.tap(pos2(180.0, 693.0), |_| {});
    assert_eq!(camera.app.session.history.movies.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["The Long Ridge"]);
    assert_eq!(camera.app.overs.open, None);
    assert!(!camera.app.session.watched, "or it would be back in ten seconds");
}

fn past(title: &str, days: i64, at: f64, with: &[&str], episode: Option<(u32, u32)>) -> lamma_core::history::Movie {
    use lamma_core::history::{EpisodeRef, Movie, Session};
    Movie {
        fingerprint: format!("{title}{episode:?}"),
        file_name: String::new(),
        path: "/nowhere".into(),
        title: title.into(),
        year: "2024".into(),
        poster: None,
        duration: 4_000.0,
        sessions: vec![Session { started: 0, last: chrono::Utc::now().timestamp() - days * 86_400, with: with.iter().map(|s| s.to_string()).collect(), position: at }],
        episode: episode.map(|(season, episode)| EpisodeRef { show: title.into(), show_title: title.into(), season, episode, name: String::new(), anime: false }),
    }
}

/// The history, one card's sheet, and both when there is nothing yet.
#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_history() {
    let mut camera = Camera::new();
    camera.app.session.toasts.resolve("player");
    camera.app.tab = Tab::History;
    camera.shoot("history-empty", |_| {});
    friends(&mut camera.app);
    let movie = past;
    camera.app.session.history.movies = vec![
        movie("Harbour Lights", 0, 1_784.0, &["Yacine", "Rania", "Amine"], Some((1, 5))),
        movie("Harbour Lights", 1, 3_990.0, &["Yacine"], Some((1, 4))),
        movie("Harbour Lights", 2, 3_990.0, &["Yacine", "Rania"], Some((1, 3))),
        movie("Starfall Academy", 3, 3_990.0, &["Yacine"], Some((2, 4))),
        movie("موعد في بيروت", 8, 3_734.0, &["Sara"], None),
        movie("The Extremely Long Voyage of the Harbour Lights and Everyone Aboard", 9, 120.0, &["Nobody Lamma knows"], None),
        movie("The Long Ridge", 45, 3_990.0, &[], None),
    ];
    camera.shoot("history", |_| {});
    camera.size = vec2(360.0, 1400.0);
    camera.shoot("history-all", |_| {});
    camera.size = SIZE;
    camera.app.open_past("Harbour Lights");
    camera.shoot("history-card", |_| {});
    camera.row("row-history");
}

/// A new version of Lamma: the card on Home and the page in the settings, at each step.
#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_updates() {
    use crate::updates::Stage;
    let mut camera = Camera::new();
    camera.app.session.toasts.resolve("player");
    friends(&mut camera.app);
    let update = lamma_core::updates::Update { version: "0.3.0".into(), notes: vec!["Lamma on Android: watch from your phone".into(), "Invitations ring like a call, also when Lamma is closed".into(), "Quicker to join a room".into()], size: 61_000_000, sha256: String::new(), kind: "android" };
    let far = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(420));
    let steps = [
        ("found", Stage::Found(update.clone())),
        ("fetching", Stage::Fetching(update.clone(), far)),
        ("ready", Stage::Ready("0.3.0".into(), "x".into())),
        ("trouble", Stage::Trouble("Couldn't reach Lamma's website. Check your internet and try again.".into(), Some(update))),
        ("quiet", Stage::Quiet),
    ];
    for (name, stage) in steps {
        camera.app.updates.stage = stage;
        camera.app.tab = Tab::Home;
        camera.size = SIZE;
        camera.shoot(&format!("update-{name}"), online);
        camera.app.tab = Tab::You;
        camera.size = egui::vec2(360.0, 1400.0);
        camera.shoot(&format!("update-{name}-settings"), |_| {});
    }
    camera.row("row-updates");
}

/// The invitation as it stands once everything has arrived (`LAMMA_SHOTS`, as above).
#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_invite() {
    let mut camera = Camera::new();
    camera.app.session.toasts.resolve("player");
    friends(&mut camera.app);
    online(&mut camera.app);
    let asking = |from: &'static str, film: &'static str| move |app: &mut App| {
        if app.session.calling_from.is_none() {
            app.session.invitations.insert(from.into(), (film.into(), "x".into()));
            app.session.calling_from = Some((from.into(), Instant::now()));
        }
        std::thread::sleep(std::time::Duration::from_millis(70));
    };
    for (name, from, film, size) in [
        ("invite", "rania", "Harbour Lights", SIZE),
        ("invite-long", "yacine", "The Extremely Long Voyage of the Harbour Lights and Everyone Aboard", SIZE),
        ("invite-arabic", "rania", "موعد في بيروت", SIZE),
        ("invite-no-film", "yacine", "", SIZE),
        ("invite-sideways", "rania", "The Long Ridge", vec2(780.0, 360.0)),
    ] {
        camera.size = size;
        camera.shoot(name, asking(from, film));
        camera.app.session.calling_from = None;
    }
    camera.row("row-invite");
}

#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_watching() {
    use lamma_core::net::Sticker;
    use lamma_core::session::{Message, Trouble};
    use lamma_design::identity::Reaction;
    let mut camera = Camera::new();
    camera.app.session.name = "Hussam".into();
    camera.app.session.toasts.resolve("player");
    let watching = |app: &mut App| {
        in_a_room(app);
        let s = &mut app.session;
        s.stage = Stage::Watching;
        s.members.insert("yacine".into(), member("Yacine", who(Character::Cat, Badge::Orange, Face::Laugh), true, true));
        s.members.insert("rania".into(), member("Rania", who(Character::Cloud, Badge::Blue, Face::Happy), true, true));
        s.room_host = Some(s.me.clone());
        s.resolve_identities();
    };
    watching(&mut camera.app);
    for (i, (name, text)) in [("yacine", "the boat again 👀".to_string()), ("rania", "لا تفتح الباب! هذا أسوأ قرار في الفيلم كله".into()), ("amine", "😂😂".into()), ("yacine", lamma_core::emoji::sticker_char(Reaction::ALL[0]).to_string()), ("rania", "I told you he knew. He has known since the first episode, look at his hands".into())].into_iter().enumerate() {
        let name_shown = camera.app.session.members[name].name.clone();
        let identity = camera.app.session.identity_of(name);
        camera.app.session.messages.push(Message { who: name_shown, identity, text, movie_time: 1200.0 + i as f64 * 31.0, local_time: "7:11 PM".into(), at: 0, id: i as u64, author: name.into(), mine: false, movie: None, earlier: false, sent: Instant::now(), overlay: true });
    }
    camera.shoot("film-upright", watching);
    let riding = move |app: &mut App| {
        watching(app);
        // Yacine wrote last, and Amine is somewhere else in the film.
        app.session.last_act.insert("yacine".into(), Instant::now());
        for (id, at) in [("yacine", 1_600.0), ("rania", 1_600.0), ("amine", 5_200.0)] {
            let m = app.session.members.get_mut(id).unwrap();
            (m.position, m.watching) = (Some(at), true);
        }
        app.pretend = Some((1_600.0, 7_860.0));
    };
    camera.shoot("film-riders", riding);
    camera.app.session.tray_open = true;
    camera.shoot("film-tray", watching);
    camera.app.session.tray_open = false;
    let react = move |app: &mut App| {
        watching(app);
        if app.session.floats.len() < 3 {
            app.session.float("Yacine".into(), Character::Cat, Sticker::Character(Reaction::ALL[app.session.floats.len()]));
            let n = app.session.floats.len() as u64;
            app.session.floats.last_mut().unwrap().born -= std::time::Duration::from_millis(700 * n);
        }
    };
    camera.shoot("film-floats", react);
    camera.app.session.floats.clear();
    let trouble = move |app: &mut App| {
        // Notices fade in by the real clock.
        std::thread::sleep(std::time::Duration::from_millis(20));
        watching(app);
        let gone = app.session.members.get_mut("amine").unwrap();
        gone.last_seen = Instant::now() - std::time::Duration::from_secs(30);
        app.session.troubled.insert("amine".into(), Trouble::Out);
    };
    camera.app.session.toasts.action("trouble-amine", "Lost touch with Amine. They haven't left. Press to wait for them", who(Character::Penguin, Badge::Green, Face::Happy));
    camera.shoot("film-lost-touch", trouble);
    camera.app.session.toasts = Default::default();
    camera.app.session.troubled.clear();
    camera.app.open_over(Over::Menu);
    camera.shoot("film-menu", watching);
    camera.app.overs.open = None;
    camera.row("row-film");
    camera.size = vec2(780.0, 360.0);
    for m in &mut camera.app.session.messages {
        m.sent = Instant::now();
    }
    camera.shoot("side", watching);
    camera.shoot("side-riders", riding);
    camera.app.session.tray_open = true;
    camera.shoot("side-tray", watching);
    camera.app.session.tray_open = false;
    camera.row("row-side-1");
    camera.app.watch.chat = true;
    camera.shoot("side-chat", watching);
    camera.app.watch.chat = false;
    camera.app.lock_film();
    camera.shoot("side-locked", watching);
    camera.app.watch.locked = false;
    camera.row("row-side-2");
    camera.app.session.toasts.action("trouble-amine", "Lost touch with Amine. They haven't left. Press to wait for them", who(Character::Penguin, Badge::Green, Face::Happy));
    camera.shoot("side-lost-touch", trouble);
    camera.app.session.toasts = Default::default();
    camera.app.open_over(Over::Menu);
    camera.shoot("side-menu", watching);
    camera.row("row-side-3");
}

/// An evening from a watch list, from the button to "Everyone has it" (`LAMMA_SHOTS`, as above).
#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_tonight() {
    use crate::room::Phone;
    use lamma_core::lists::{Entry, Person, WatchList};
    use lamma_core::tonight::{Answer, Evening, Film, Mine, Part, Plan, Wait, When};
    const SIZE_OF_IT: u64 = 2_100_000_000;
    let mut camera = Camera::new();
    // Tonight is locked for now (`lamma_core::lock`); its pictures show it open.
    camera.app.session.net.share.set_open(true);
    camera.size = vec2(390.0, 844.0);
    let folder = camera.app.folder.clone();
    // A poster to look at: a moon over a slope.
    let art = RgbaImage::from_fn(200, 300, |x, y| {
        let (dx, dy) = (f32::from(x as u16) - 148.0, f32::from(y as u16) - 100.0);
        let t = y as f32 / 300.0;
        let mix = |a: f32, b: f32| (a + (b - a) * t) as u8;
        if dx.hypot(dy) < 24.0 { Rgba([255, 217, 160, 255]) } else if y as f32 > 210.0 + (x as f32 / 22.0).sin() * 24.0 { Rgba([59, 33, 68, 255]) } else { Rgba([mix(27.0, 229.0), mix(22.0, 138.0), mix(56.0, 78.0), 255]) }
    });
    let kept = lamma_core::history::poster_file(&folder, "/ridge.png");
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    art.save_with_format(&kept, image::ImageFormat::Png).unwrap();

    let app = &mut camera.app;
    app.session.name = "Hussam".into();
    app.session.toasts.resolve("player");
    friends(app);
    app.phone = Some(Phone { free: 1_400_000_000, metered: false });
    let me = app.session.me.clone();
    let person = |id: &str, name: &str, identity| Person { id: id.into(), name: name.into(), identity };
    let people = vec![person(&me, "Hussam", app.session.my_identity()), person("yacine", "Yacine", who(Character::Cat, Badge::Pink, Face::Happy)), person("rania", "Rania", who(Character::Cloud, Badge::Blue, Face::Happy)), person("amine", "Amine", who(Character::Penguin, Badge::Green, Face::Happy))];
    let mut list = WatchList::new("list".into(), "Friday nights", people.clone(), 1);
    let votes = people.iter().map(|p| (p.id.clone(), (Vote::In, 1))).collect();
    list.entries.push(Entry { id: "entry".into(), series: false, tmdb: 1, title: "The Long Ridge".into(), year: "2024".into(), poster: Some("/ridge.png".into()), backdrop: None, overview: "A lighthouse keeper finds a boat.".into(), rating: 0.0, genres: Vec::new(), length: 131, trailer: Some("abc".into()), source: None, added_by: me.clone(), added_at: 1, votes, removed_at: 0, watched_at: 0 });
    app.session.lists.all.push(list);

    let now = chrono::Local::now();
    let nine = now.date_naive().and_hms_opt(21, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
    let nine = if nine > now.timestamp() + 60 { nine } else { nine + 86_400 };
    let clock = move |hour: i64, minute: i64| nine + (hour - 21) * 3600 + minute * 60;
    let whole = move || Part { at: 1, answer: Answer::In, film: "f".into(), whole: true, gives: true, got: SIZE_OF_IT, ..Default::default() };
    let some = move |got: f64, due: i64| Part { at: 1, answer: Answer::In, film: "f".into(), got: (got * 1e9) as u64, due, rate: if due > 0 { 1_240_000 } else { 0 }, ..Default::default() };
    let evening = move |by: &str, parts: Vec<(&str, Part)>| Evening {
        id: "tonight".into(),
        list: "list".into(),
        entry: "entry".into(),
        title: "The Long Ridge".into(),
        year: "2024".into(),
        poster: Some("/ridge.png".into()),
        people: people.clone(),
        by: by.into(),
        made: chrono::Utc::now().timestamp(),
        plan: Plan { at: 1, when: When::At(nine), ..Default::default() },
        film: Some(Film { at: 1, fingerprint: "f".into(), name: "ridge.mkv".into(), size: SIZE_OF_IT }),
        parts: parts.into_iter().map(|(who, part)| (who.to_string(), part)).collect(),
        ..Default::default()
    };
    // What the evening is right now, said again before every frame: nothing here is really fetched.
    let stand = |e: Evening, mine: Mine| {
        move |app: &mut App| {
            app.session.tonight.all = vec![e.clone()];
            app.session.tonight.mine.insert("tonight".into(), mine.clone());
        }
    };
    let have = || Mine { path: Some("/nowhere.mkv".into()), film: "f".into(), size: SIZE_OF_IT, told_ready: true, ..Default::default() };
    let coming = || vec![(me.as_str(), some(0.6, clock(19, 40))), ("yacine", whole()), ("rania", some(1.1, clock(18, 55))), ("amine", some(0.2, clock(23, 35)))];
    let mine = || vec![(me.as_str(), whole()), ("rania", some(1.1, clock(18, 55))), ("yacine", some(0.6, clock(19, 40))), ("amine", Part { slow: true, ..some(0.2, clock(23, 35)) })];

    // The list's film, the evening being set, the question.
    let entry = camera.app.session.lists.all[0].entries[0].clone();
    camera.app.show_entry("list", &entry);
    camera.shoot("tonight-1-entry", |_| {});
    camera.app.overs.open = None;
    camera.app.set_tonight("list", "entry");
    camera.shoot("tonight-2-nobody", |_| {});
    camera.app.open_over(Over::Tonight);
    camera.shoot("tonight-3-set", |_| {});
    camera.app.overs.open = None;
    let asks = || vec![("yacine", whole()), ("rania", some(1.1, clock(18, 55)))];
    camera.shoot("tonight-4-question", stand(evening("yacine", asks()), Mine::default()));
    camera.row("row-tonight-1");

    // Home, on both sides; the warning; everyone has it.
    camera.shoot("tonight-5-coming", stand(evening("yacine", coming()), Mine { warned: Vec::new(), ..Default::default() }));
    camera.app.evening = Default::default();
    camera.shoot("tonight-6-late", stand(evening(&me, mine()), have()));
    camera.app.overs.open = None;
    let warned = Mine { warned: vec![("amine".into(), nine)], ..have() };
    camera.shoot("tonight-7-mine", stand(evening(&me, mine()), warned));
    let all = || people_have(&[&me, "yacine", "rania", "amine"], whole());
    camera.shoot("tonight-8-ready", stand(evening("yacine", all()), have()));
    camera.row("row-tonight-2");

    // The moments in between.
    let waits = |wait| {
        let mut parts = coming();
        parts[0].1 = Part { wait, due: 0, ..some(0.6, 0) };
        parts
    };
    for (name, e) in [("wifi", evening("yacine", waits(Wait::Wifi))), ("room", evening("yacine", waits(Wait::Room))), ("giver", evening("yacine", waits(Wait::Giver)))] {
        camera.app.session.doing = Default::default();
        camera.app.overs.open = None;
        camera.shoot(&format!("tonight-9-{name}"), stand(e, Mine::default()));
    }
    camera.app.overs.open = None;
    let mut no = mine();
    no[1].1 = Part { at: 1, answer: Answer::Out, ..Default::default() };
    camera.shoot("tonight-9-no", stand(evening(&me, no), Mine { warned: vec![("amine".into(), nine)], ..have() }));
    camera.row("row-tonight-3");
    camera.app.overs.open = None;
    camera.size = vec2(780.0, 360.0);
    camera.shoot("tonight-question-sideways", stand(evening("yacine", asks()), Mine::default()));
}

fn people_have<'a>(who: &[&'a str], part: lamma_core::tonight::Part) -> Vec<(&'a str, lamma_core::tonight::Part)> {
    who.iter().map(|who| (*who, part.clone())).collect()
}

/// Getting films from friends while it is locked: dimmed, and what a press says.
#[test]
#[ignore = "makes pictures, checks nothing"]
fn shots_locked() {
    use lamma_core::lists::{Entry, Person, WatchList};
    let mut camera = Camera::new();
    camera.app.session.name = "Hussam".into();
    camera.app.session.toasts.resolve("player");
    friends(&mut camera.app);
    let lobby = |app: &mut App| {
        in_a_room(app);
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    camera.shoot("locked-lobby-enter", lobby);
    std::thread::sleep(std::time::Duration::from_secs(2));
    camera.shoot("locked-lobby", lobby);
    camera.app.session.say_locked();
    camera.shoot("locked-lobby-pressed", lobby);
    camera.app.session.toasts = Default::default();
    camera.app.session.link = Link::Solo;
    camera.app.session.members.clear();

    let app = &mut camera.app;
    let me = app.session.me.clone();
    let person = |id: &str, name: &str, identity| Person { id: id.into(), name: name.into(), identity };
    let people = vec![person(&me, "Hussam", app.session.my_identity()), person("yacine", "Yacine", who(Character::Cat, Badge::Pink, Face::Happy)), person("rania", "Rania", who(Character::Cloud, Badge::Blue, Face::Happy))];
    let mut list = WatchList::new("list".into(), "Friday nights", people.clone(), 1);
    let votes = people.iter().map(|p| (p.id.clone(), (Vote::In, 1))).collect();
    list.entries.push(Entry { id: "entry".into(), series: false, tmdb: 1, title: "The Long Ridge".into(), year: "2024".into(), poster: None, backdrop: None, overview: "A lighthouse keeper finds a boat.".into(), rating: 0.0, genres: Vec::new(), length: 131, trailer: Some("abc".into()), source: None, added_by: me, added_at: 1, votes, removed_at: 0, watched_at: 0 });
    app.session.lists.all.push(list);
    let entry = app.session.lists.all[0].entries[0].clone();
    app.show_entry("list", &entry);
    camera.shoot("locked-tonight", |_| {});
    camera.app.set_tonight("list", "entry");
    camera.shoot("locked-tonight-pressed", |_| std::thread::sleep(std::time::Duration::from_millis(20)));
    camera.app.overs.open = None;
    camera.app.session.toasts = Default::default();
    camera.app.tab = Tab::You;
    camera.size = vec2(SIZE.x, 1700.0);
    camera.shoot("locked-settings", |_| {});
}
