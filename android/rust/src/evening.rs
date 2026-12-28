//! Tonight, on the phone: setting an evening from a watch list, a friend's question, its card on
//! Home, and the few things in between. What happens is decided in the core
//! (`session/evenings.rs`), and every text is in `lamma_core::tonight::words`.

use crate::glide::Glide;
use crate::app::{App, Ask};
use crate::home::{CARD_EDGE, broken, line};
use crate::room::{Over, top};
use egui::{Align2, Color32, Context, FontId, Id, Mesh, Order, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::lists::{Entry, Person};
use lamma_core::session::Link;
use lamma_core::tonight::words::{self, Tone};
use lamma_core::tonight::{self, Answer, Evening, Wait, When};
use lamma_design::avatar::Source;
use lamma_design::icons::{self, Icon};
use lamma_design::identity::{Identity, Reaction};
use lamma_design::mobile::insets::Insets;
use lamma_design::mobile::scene::Scene;
use lamma_design::mobile::sheet::Floor;
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, BUTTON_H_HOME, text};
use lamma_design::mobile::widgets::{self, Kind, button_sized};
use lamma_design::{theme, tokens::color, tokens::radius};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// The card once everyone has the film.
const READY: Color32 = Color32::from_rgb(0x10, 0x20, 0x1F);
const READY_EDGE: Color32 = Color32::from_rgb(0x1F, 0x5A, 0x52);
const READY_LINE: Color32 = Color32::from_rgb(0x2C, 0x7A, 0x6F);
/// The ground under a friend's question.
const DARK: Color32 = Color32::from_rgb(0x0B, 0x0A, 0x0F);
/// The buttons of a card.
const CARD_BUTTON: f32 = 46.0;
/// Between two looks at the phone's room and connection while an evening is on.
const LOOK: Duration = Duration::from_secs(10);

/// An evening being set, or its hour being changed.
#[derive(Clone)]
struct Choose {
    list: String,
    entry: Entry,
    people: Vec<Person>,
    /// Who else has a copy, by id.
    holders: Vec<String>,
    /// The evening that is being changed.
    change: Option<String>,
    when: When,
    /// The hour is being picked by the quarter.
    other: bool,
    hours: [i64; 3],
    /// Our copy: its address and size.
    file: Option<(String, u64)>,
}

/// What an answer to a small question does.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Read,
    GoOn,
    Another,
    CallOff,
    TryAgain,
    NotTonight,
    Mobile,
    Pause,
    ChooseFile,
    Anyway,
    Forget,
}

/// One small question about an evening. It keeps its words while its sheet slides away.
struct Small {
    evening: String,
    /// Who it is about, when it is about someone who said no.
    who: String,
    /// The trouble it tells of; it goes when that does.
    trouble: Option<Wait>,
    beside: Result<Identity, (Icon, Color32)>,
    title: String,
    note: String,
    ways: [(&'static str, Way); 2],
    /// Put away without an answer.
    away: Way,
}

/// The early warning.
struct Late {
    evening: String,
    title: String,
    note: String,
    face: Identity,
    part: f32,
    ways: [(String, String); 3],
    to: i64,
    chosen: usize,
}

/// The notification while a film comes here, or goes from here to friends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    evening: String,
    pub title: String,
    pub words: String,
    /// Hundredths of the film; none while others get it from here.
    pub part: Option<u8>,
    /// Its buttons, and what comes back when they are pressed (`App::noticed`).
    pub buttons: Vec<(&'static str, i32)>,
}

/// Something to tell while Lamma is off the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Say {
    pub key: String,
    pub title: String,
    pub words: String,
    /// With Android's own sound, as a message has.
    pub loud: bool,
}

/// Android wakes for the hour, and rings by itself when nothing of Lamma runs any more.
#[derive(Clone, Debug, PartialEq)]
pub struct Alarm {
    /// As the invitation takes it.
    pub from: String,
    pub at: i64,
    pub title: String,
    pub words: String,
}

#[derive(Default)]
pub struct Evenings {
    choose: Option<Choose>,
    small: Option<Small>,
    late: Option<Late>,
    /// When the question came up, by evening: it fades in.
    asked: Option<(String, f64)>,
    /// What was seen here, or told by a notification.
    said: HashSet<String>,
    notice: Notice,
    /// "Stop" was pressed on the notification: not again until Lamma is opened.
    stopped: bool,
    alarm: Option<Option<Alarm>>,
    looked: Option<Instant>,
}

/// A button exactly there.
fn button(ui: &mut Ui, at: Rect, words: &str, icon: Option<Icon>, kind: Kind) -> bool {
    let mut child = ui.new_child(UiBuilder::new().max_rect(at).id_salt(words));
    button_sized(&mut child, words, icon, kind, Some(at.width()), at.height(), true).clicked()
}

/// Words broken over lines, the first with its top at `at`. Returns where they end.
fn told(p: &Painter, words: &str, at: Pos2, width: f32, font: FontId, tone: Color32, (tall, rows): (f32, usize), align: Align2) -> f32 {
    let mut y = at.y;
    for row in broken(p, words, &font, width, rows) {
        p.text(pos2(at.x, y + tall / 2.0), align, row, font.clone(), tone);
        y += tall;
    }
    y
}

impl App {
    // --- Setting one ---

    /// "Tonight" was pressed on a watch list's entry.
    pub fn set_tonight(&mut self, list: &str, entry: &str) {
        if !self.session.films_open() {
            self.session.say_locked();
            return;
        }
        let evening = self.session.evening_of(list, entry).cloned();
        if let Some(e) = evening.as_ref().filter(|e| e.by != self.session.me) {
            // A friend set it already: their question comes back, or Home shows the evening.
            self.session.ask_me_again(&e.id);
            self.overs.open = None;
            self.home.to_top = true;
            return;
        }
        let Some(list) = self.session.lists.all.iter().find(|l| l.id == list) else { return };
        let Some(entry) = list.entries.iter().find(|e| e.id == entry).cloned() else { return };
        let holders: Vec<String> = list.holders(&entry.id).into_iter().filter(|p| p.id != self.session.me).map(|p| p.id.clone()).collect();
        let mut people: Vec<Person> = list.people().cloned().collect();
        people.sort_by_key(|p| p.id != self.session.me);
        let list = list.id.clone();
        let hours = tonight::hours(chrono::Local::now());
        let when = evening.as_ref().map_or(When::NoTime, |e| e.plan.when);
        let file = self.session.copy_of_entry(&entry);
        let unsure = evening.is_none() && file.is_none() && (entry.series || holders.is_empty());
        if unsure {
            let (title, note) = if entry.series { words::which_episode(&entry.title) } else { words::nobody_has(&entry.title) };
            let ways = [(words::CHOOSE_FILE, Way::ChooseFile), (words::ANYWAY, Way::Anyway)];
            self.evening.small = Some(Small { evening: String::new(), who: String::new(), trouble: None, beside: Err((Icon::Film, color::AMBER)), title, note, ways, away: Way::Forget });
        }
        let other = matches!(when, When::At(at) if !hours.contains(&at));
        self.evening.choose = Some(Choose { list, entry, people, holders, change: evening.map(|e| e.id), when, other, hours, file });
        self.open_over(if unsure { Over::Small } else { Over::Tonight });
    }

    /// The film that was just picked is our copy for the evening being set. False: it is for a room.
    pub fn took_evening_film(&mut self, address: &str) -> bool {
        let waiting = self.overs.open == Some(Over::Small) && self.evening.choose.is_some();
        let Some(choose) = self.evening.choose.as_mut().filter(|_| waiting) else { return false };
        match lamma_core::media::open_film(address).and_then(|f| f.metadata()) {
            Ok(film) => {
                choose.file = Some((address.to_string(), film.len()));
                self.overs.open = Some(Over::Tonight);
            }
            Err(_) => self.session.toasts.info("That file couldn't be opened"),
        }
        true
    }

    pub fn tonight_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let Some(mut choose) = self.evening.choose.clone() else { return };
        let me = self.session.me.clone();
        let evening = choose.change.as_ref().and_then(|id| self.session.tonight.get(id)).cloned();
        let has = |id: &str| if id == me { choose.file.is_some() } else { choose.holders.iter().any(|h| h == id) };
        let size = choose.file.as_ref().map_or(0, |(_, size)| *size);
        let facts = words::facts(if choose.entry.series { 0 } else { choose.entry.length }, size, evening.is_none());
        let area = top(ui, &words::ask(&choose.entry.title), &facts);
        let (left, width) = (area.left(), area.width());
        let mut y = area.top() - 4.0;

        // Who is in, and who has it.
        let half = (width - 12.0) / 2.0;
        let rows = choose.people.len().div_ceil(2) as f32;
        let sideways = floor.screen.width() > floor.screen.height();
        let list = Rect::from_min_size(pos2(left, y), vec2(width, (rows * 50.0).min(if sideways { 50.0 } else { 150.0 })));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(list));
        ScrollArea::vertical().id_salt("tonight-people").max_height(list.height()).auto_shrink(false).glide(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for pair in choose.people.chunks(2) {
                let (row, _) = ui.allocate_exact_size(vec2(width, 50.0), Sense::hover());
                for (i, person) in pair.iter().enumerate() {
                    let mine = person.id == me;
                    let (note, good) = match &evening {
                        Some(e) => {
                            let line = self.session.evening_line(e, &person.id, "phone");
                            (line.note, line.tone == Tone::Good)
                        }
                        None => (words::before(has(&person.id), mine, "phone"), has(&person.id)),
                    };
                    let at = row.min + vec2(i as f32 * (half + 12.0), 0.0);
                    let p = ui.painter();
                    self.avatars.paint_identity(p, Rect::from_min_size(at + vec2(0.0, 5.0), Vec2::splat(36.0)), &person.identity);
                    let name = if mine { words::YOU } else { &person.name };
                    p.galley(at + vec2(46.0, 4.0), line(p, name, theme::semibold(15.0), color::WOOL, half - 46.0), color::WOOL);
                    let tone = if good { color::TEAL } else { color::TEXT_2 };
                    let small = |size: f32| p.layout_no_wrap(note.clone(), theme::body(size), tone).size().x <= half - 46.0;
                    let size = [13.0, 12.0].into_iter().find(|s| small(*s)).unwrap_or(11.0);
                    p.galley(at + vec2(46.0, 24.0), line(p, &note, theme::body(size), tone, half - 46.0), tone);
                }
            }
        });
        y = list.bottom() + 8.0;
        let p = ui.painter().clone();
        let small = |words: &str, y: f32| told(&p, words, pos2(left, y), width, theme::body(text::SMALL), color::TEXT_2, (20.0, 4), Align2::LEFT_CENTER);
        if evening.is_none() {
            let need = choose.people.iter().filter(|q| !has(&q.id)).count();
            y = small(words::how_it_goes(need, choose.file.is_some()), y) + 8.0;
        }
        y += 8.0;

        // The hour, if they want one.
        widgets::heading(&p, pos2(left, y), words::WHAT_TIME, text::TITLE, color::WOOL);
        y = small(words::WHY_A_TIME, y + 26.0) + 12.0;
        y = pick_hour(ui, &mut choose, Rect::from_min_size(pos2(left, y), vec2(width, 0.0))) + 20.0;

        let row = Rect::from_min_size(pos2(left, y), vec2(width, BUTTON_H));
        let split = row.left() + ((width - 10.0) / 2.35).floor();
        let (first, second) = (row.with_max_x(split), row.with_min_x(split + 10.0));
        let put_off = button(ui, first, if evening.is_some() { words::CALL_OFF } else { words::NOT_NOW }, None, Kind::Secondary);
        let done = button(ui, second, if evening.is_some() { words::SAVE_TIME } else { words::ASK }, Some(Icon::Moon), Kind::Primary);
        ui.allocate_rect(row, Sense::hover());
        if self.overs.open != Some(Over::Tonight) {
            return;
        }
        if put_off || done {
            self.overs.open = None;
        }
        match (&evening, done, put_off) {
            (Some(e), _, true) => self.session.call_off(&e.id),
            (Some(e), true, _) => self.session.set_when(&e.id, choose.when),
            (None, true, _) => {
                self.session.ask_tonight(&choose.list, &choose.entry.id, choose.when, choose.file.as_ref().map(|(path, _)| path.as_str()));
                self.tab = lamma_design::mobile::navbar::Tab::Home;
                self.home.to_top = true;
            }
            _ => {}
        }
        self.evening.choose = Some(choose);
    }

    // --- A friend asks ---

    /// The question on the screen now. One thing at a time: it waits until nothing else is open.
    pub fn evening_question(&mut self) -> Option<Evening> {
        let busy = !matches!(self.session.link, Link::Solo) || self.session.calling_from.is_some() || self.overs.open.is_some() || self.join.open || self.me.open || self.typing.is_open();
        let e = self.session.question().filter(|_| !busy).cloned();
        if self.evening.asked.as_ref().map(|(id, _)| id) != e.as_ref().map(|e| &e.id) {
            self.evening.asked = None;
        }
        e
    }

    pub fn question_scene(&mut self, ctx: &Context, insets: Insets, e: &Evening) {
        let screen = ctx.screen_rect();
        let safe = insets.shrink(screen);
        let now = ctx.input(|i| i.time);
        let since = self.evening.asked.get_or_insert_with(|| (e.id.clone(), now)).1;
        let shown = ((now - since) as f32 / self.motion.fading(Duration::from_millis(260)).as_secs_f32().max(0.001)).clamp(0.0, 1.0);
        if shown < 1.0 {
            ctx.request_repaint();
        }
        let copy = self.session.question_copy(e);
        let needs = !self.session.has_copy(e);
        let identity = e.person(&e.by).map_or(self.session.prefs.identity, |p| p.identity);
        let mut answer = None;
        egui::Area::new(Id::new("evening-question")).order(Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let _ = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(screen, 0.0, DARK);
            ui.set_opacity(shown);
            let p = ui.painter().clone();
            let upright = screen.height() > screen.width();
            // The poster behind, whole across and going dark downwards. Held sideways it stands beside.
            let art = if upright { Rect::from_min_size(screen.min, vec2(screen.width(), screen.height() * 0.557)) } else { Rect::from_min_size(screen.min, vec2(screen.height() / 1.5, screen.height())) };
            match self.list_poster(ui, e.poster.as_ref()) {
                Some(picture) => {
                    let part = Rect::from_min_max(Pos2::ZERO, pos2(1.0, (art.height() / (art.width() * 1.5)).min(1.0)));
                    p.image(picture.id(), art, part, Color32::WHITE);
                }
                None => self.home.scenes.paint(&p, art, 0, Scene::for_title(&e.title)),
            }
            if upright {
                let mut dusk = Mesh::default();
                for (i, (at, dark)) in [(0.0, 0.0), (0.55, 0.1), (1.0, 1.0)].into_iter().enumerate() {
                    let y = art.top() + art.height() * at;
                    dusk.colored_vertex(pos2(art.left(), y), DARK.gamma_multiply(dark));
                    dusk.colored_vertex(pos2(art.right(), y), DARK.gamma_multiply(dark));
                    if i > 0 {
                        let n = i as u32 * 2;
                        dusk.add_triangle(n - 2, n - 1, n);
                        dusk.add_triangle(n - 1, n, n + 1);
                    }
                }
                p.add(Shape::mesh(dusk));
            }

            // From the bottom up: the thumb's buttons, the copy, the film, the friend.
            let side = 24.0;
            let column = if upright { Rect::from_min_max(pos2(safe.left() + side, safe.top()), pos2(safe.right() - side, safe.bottom())) } else { Rect::from_min_max(pos2(art.right() + side, safe.top()), pos2(safe.right() - side, safe.bottom())) };
            let (cx, width) = (column.center().x, column.width());
            let (face, title) = if upright { (92.0, 34.0) } else { (56.0, 26.0) };
            let buttons = Rect::from_min_size(pos2(column.left(), column.bottom() - BUTTON_H - if upright { 20.0 } else { 12.0 }), vec2(width, BUTTON_H));
            let count = |words: &str, font: FontId, rows: usize| broken(&p, words, &font, width, rows).len() as f32;
            let titles = count(&e.title, theme::semibold(title), 2);
            let copies = count(&copy, theme::body(text::BODY), 4);
            let leave = if needs { 14.0 + 21.0 } else { 0.0 };
            let mut y = buttons.top() - 24.0 - leave - copies * 24.0 - 10.0 - titles * title * 1.15 - 6.0 - 24.0 - 16.0 - face;
            y = y.max(safe.top() + 8.0);
            self.avatars.paint_identity(&p, Rect::from_center_size(pos2(cx, y + face / 2.0), Vec2::splat(face)), &identity);
            y = told(&p, &words::says(e), pos2(cx, y + face + 16.0), width, theme::semibold(17.0), color::AMBER, (24.0, 1), Align2::CENTER_CENTER) + 6.0;
            y = told(&p, &e.title, pos2(cx, y), width, theme::semibold(title), color::WOOL, (title * 1.15, 2), Align2::CENTER_CENTER) + 10.0;
            y = told(&p, &copy, pos2(cx, y), width, theme::body(text::BODY), color::TEXT_2, (24.0, 4), Align2::CENTER_CENTER);
            if needs {
                told(&p, words::CAN_LEAVE, pos2(cx, y + 14.0), width, theme::body(text::SMALL), color::TEXT_2, (21.0, 1), Align2::CENTER_CENTER);
            }
            let split = buttons.left() + ((width - 10.0) / 2.35).floor();
            if button(ui, buttons.with_max_x(split), words::NOT_TONIGHT, None, Kind::Secondary) {
                answer = Some(false);
            }
            let (yes, icon) = if needs { (words::GET_IT, Icon::Download) } else { (words::IM_IN, Icon::Check) };
            if button(ui, buttons.with_min_x(split + 10.0), yes, Some(icon), Kind::Primary) {
                answer = Some(true);
            }
        });
        if let Some(yes) = answer {
            self.home.to_top = true;
            self.session.answer_tonight(&e.id, yes);
        }
    }

    // --- What whoever is in should know ---

    /// Opens the sheet for whatever happened, when nothing else is open.
    pub fn evening_sheets(&mut self) {
        // The trouble went by itself: so does what told of it.
        if self.overs.open == Some(Over::Small) {
            let over = self.evening.small.as_ref().is_some_and(|s| s.trouble.is_some() && self.session.tonight.get(&s.evening).and_then(|e| self.session.trouble(e)) != s.trouble);
            if over {
                self.overs.open = None;
            }
        }
        let busy = !matches!(self.session.link, Link::Solo) || self.session.calling_from.is_some() || self.overs.open.is_some() || self.join.open || self.me.open || self.typing.is_open();
        if busy || self.session.question().is_some() {
            return;
        }
        let me = self.session.me.clone();
        if let Some(e) = self.session.late_news().cloned() {
            let (Some((title, note)), Some((person, due))) = (words::late(&e, &me), e.late().first().map(|(p, due)| ((*p).clone(), *due))) else { return };
            let to = tonight::after(due);
            let part = self.session.evening_line(&e, &person.id, "phone").part;
            self.evening.late = Some(Late { evening: e.id.clone(), title, note, face: person.identity, part, ways: [words::leave_it(&e, &me), words::move_it(to), words::another_evening()], to, chosen: 0 });
            self.open_over(Over::Late);
        } else if let Some((e, who)) = self.session.no_news().map(|(e, who)| (e.clone(), who)) {
            let (title, note) = words::said_no(&e, &who);
            let face = e.person(&who).map_or(self.session.prefs.identity, |p| p.identity);
            let ways = if e.still_in().count() < 2 { [(words::ANOTHER_EVENING, Way::Another), (words::CALL_OFF, Way::CallOff)] } else { [(words::GO_ON, Way::GoOn), (words::ANOTHER_EVENING, Way::Another)] };
            self.evening.small = Some(Small { evening: e.id, who, trouble: None, beside: Ok(face), title, note, ways, away: Way::GoOn });
            self.open_over(Over::Small);
        } else if let Some((e, wait)) = self.session.evenings_here().into_iter().find_map(|e| Some((e.clone(), self.session.trouble(e)?))) {
            let (beside, title, note, ways) = match wait {
                // Not before Android has said what this connection is.
                Wait::Wifi if self.phone.is_none() => return,
                Wait::Wifi => (Err((Icon::Download, color::AMBER)), words::NOT_ON_WIFI.to_string(), words::not_on_wifi(&e), [(words::WAIT_WIFI, Way::Read), (words::USE_MOBILE, Way::Mobile)]),
                Wait::Room => (Err((Icon::Library, color::BAD)), words::NO_ROOM.to_string(), words::no_room(&e, self.phone.map(|p| p.free)), [(words::TRY_AGAIN, Way::TryAgain), (words::NOT_TONIGHT, Way::NotTonight)]),
                _ => {
                    let Some(giver) = e.people.iter().find(|p| p.id != me && e.part(&p.id).whole) else { return };
                    let (title, note) = words::waiting(&e, &giver.name, &me);
                    (Ok(giver.identity), title, note, [(words::KEEP_WAITING, Way::Read), (words::STOP, Way::Pause)])
                }
            };
            self.evening.small = Some(Small { evening: e.id, who: String::new(), trouble: Some(wait), beside, title, note, ways, away: Way::Read });
            self.open_over(Over::Small);
        }
    }

    pub fn small_inside(&mut self, ui: &mut Ui) {
        let Some(small) = &self.evening.small else { return };
        let page = ui.max_rect();
        let p = ui.painter().clone();
        let tile = Rect::from_min_size(page.min + vec2(0.0, 38.0), Vec2::splat(44.0));
        match small.beside {
            Err((icon, tone)) => {
                p.rect_filled(tile, radius::M, tone.gamma_multiply(0.18));
                icons::paint(&p, tile.shrink(11.0), icon, tone);
            }
            Ok(identity) => self.avatars.paint_identity(&p, tile, &identity),
        }
        let (x, width) = (tile.right() + 14.0, page.width() - 58.0);
        let y = told(&p, &small.title, pos2(x, tile.top() - 1.0), width, theme::semibold(18.0), color::WOOL, (24.0, 3), Align2::LEFT_CENTER) + 6.0;
        let y = told(&p, &small.note, pos2(x, y), width, theme::body(text::SMALL), color::TEXT_2, (21.0, 6), Align2::LEFT_CENTER).max(tile.bottom());
        let row = Rect::from_min_size(pos2(page.left(), y + 22.0), vec2(page.width(), BUTTON_H_2));
        let half = (row.width() - 10.0) / 2.0;
        let ways = small.ways;
        let mut chosen = None;
        for (i, ((words, way), kind)) in ways.into_iter().zip([Kind::Primary, Kind::Secondary]).enumerate() {
            let at = Rect::from_min_size(row.min + vec2(i as f32 * (half + 10.0), 0.0), vec2(half, row.height()));
            if button(ui, at, words, None, kind) {
                chosen = Some(way);
            }
        }
        ui.allocate_rect(row, Sense::hover());
        if let Some(way) = chosen.filter(|_| self.overs.open == Some(Over::Small)) {
            // The file is still to come: the question stays until it has.
            if way != Way::ChooseFile {
                self.overs.open = None;
            }
            self.go(way);
        }
    }

    fn go(&mut self, way: Way) {
        let Some(small) = &self.evening.small else { return };
        let (id, who) = (small.evening.clone(), small.who.clone());
        if !who.is_empty() {
            self.session.go_on_without(&id, &who);
        }
        match way {
            Way::GoOn => {}
            Way::Read => self.session.trouble_read(&id),
            Way::Another => self.session.set_when(&id, When::Later),
            Way::CallOff => self.session.call_off(&id),
            Way::TryAgain => {
                self.evening.looked = None;
                self.session.try_again(&id);
            }
            Way::NotTonight => self.session.answer_tonight(&id, false),
            Way::Mobile => self.session.use_mobile_data(&id),
            Way::Pause => self.session.pause_copy(&id, true),
            Way::ChooseFile => self.asks.push(Ask::PickFilm { folder: String::new() }),
            Way::Anyway => self.overs.open = Some(Over::Tonight),
            Way::Forget => self.evening.choose = None,
        }
    }

    pub fn late_inside(&mut self, ui: &mut Ui) {
        let Some(late) = &mut self.evening.late else { return };
        let page = ui.max_rect();
        let p = ui.painter().clone();
        let ring = Rect::from_min_size(page.min + vec2(0.0, 36.0), Vec2::splat(64.0));
        theme::part_ring(&p, ring, late.part, color::WARN);
        self.avatars.paint_identity(&p, ring.shrink(6.0), &late.face);
        let (x, width) = (ring.right() + 14.0, page.width() - 78.0);
        let rows = broken(&p, &late.title, &theme::semibold(22.0), width, 3).len() as f32;
        let end = told(&p, &late.title, pos2(x, (ring.center().y - rows * 13.75).max(ring.top())), width, theme::semibold(22.0), color::WOOL, (27.5, 3), Align2::LEFT_CENTER);
        let mut y = told(&p, &late.note, pos2(page.left(), end.max(ring.bottom()) + 16.0), page.width(), theme::body(15.0), color::TEXT_2, (22.5, 4), Align2::LEFT_CENTER) + 18.0;
        for (i, (title, note)) in late.ways.iter().enumerate() {
            let at = Rect::from_min_size(pos2(page.left(), y), vec2(page.width(), 68.0));
            let on = late.chosen == i;
            let resp = ui.interact(at, ui.id().with(("late", i)), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, title));
            p.rect_filled(at, radius::L, if on { color::AMBER.gamma_multiply(0.12) } else { Color32::TRANSPARENT });
            p.rect_stroke(at, radius::L, Stroke::new(1.0_f32, if on { color::AMBER } else { color::LINE }), StrokeKind::Inside);
            p.galley(at.min + vec2(16.0, 12.0), line(&p, title, theme::semibold(text::BODY), color::WOOL, at.width() - 32.0), color::WOOL);
            p.galley(at.min + vec2(16.0, 36.0), line(&p, note, theme::body(13.0), color::TEXT_2, at.width() - 32.0), color::TEXT_2);
            theme::focus_ring(&p, at, radius::L, &resp);
            if resp.clicked() {
                late.chosen = i;
            }
            y += 78.0;
        }
        let at = Rect::from_min_size(pos2(page.left(), y + 6.0), vec2(page.width(), 54.0));
        let done = button(ui, at, words::DONE, None, Kind::Primary);
        ui.allocate_rect(at, Sense::hover());
        if done && self.overs.open == Some(Over::Late) {
            self.overs.open = None;
            let (id, to, chosen) = (late.evening.clone(), late.to, late.chosen);
            self.session.late_read(&id);
            match chosen {
                1 => self.session.set_when(&id, When::At(to)),
                2 => self.session.set_when(&id, When::Later),
                _ => {}
            }
        }
    }

    /// A sheet of an evening was put away without an answer.
    pub fn evening_put_away(&mut self, over: Over) {
        match over {
            Over::Small => {
                let away = self.evening.small.as_ref().map(|s| s.away);
                away.into_iter().for_each(|way| self.go(way));
            }
            Over::Late => {
                let id = self.evening.late.as_ref().map(|l| l.evening.clone());
                id.into_iter().for_each(|id| self.session.late_read(&id));
            }
            _ => {}
        }
    }

    // --- Home ---

    /// The evenings, from `y` down. Returns where they end.
    pub fn evening_cards(&mut self, ui: &mut Ui, left: f32, right: f32, mut y: f32) -> f32 {
        let evenings: Vec<Evening> = self.session.evenings_here().into_iter().cloned().collect();
        for e in &evenings {
            y = self.evening_card(ui, Rect::from_min_max(pos2(left, y), pos2(right, y)), e) + 14.0;
        }
        y
    }

    fn evening_card(&mut self, ui: &mut Ui, at: Rect, e: &Evening) -> f32 {
        #[derive(Clone, Copy)]
        enum Act {
            Yes,
            No,
            Pause(bool),
            Time,
            Open,
            Give(bool),
        }
        let me = self.session.me.clone();
        let mine = e.part(&me);
        let ready = e.everyone_has_it();
        let asked = mine.answer == Answer::Asked;
        let open = self.session.in_evening_room(e) || e.called_at(chrono::Utc::now().timestamp()).is_some();
        let edge = if ready { READY_LINE } else { color::LINE };

        // Two to a row; the last one alone has the whole width.
        let mut buttons: Vec<(&str, Kind, Act)> = Vec::new();
        if asked {
            buttons.push((words::NOT_TONIGHT, Kind::Secondary, Act::No));
            buttons.push((if self.session.has_copy(e) { words::IM_IN } else { words::GET_IT }, Kind::Primary, Act::Yes));
        } else {
            if e.by == me {
                buttons.push((words::CHANGE_TIME, Kind::Secondary, Act::Time));
            }
            if !mine.whole && e.film.is_some() {
                let paused = mine.wait == Wait::Paused;
                buttons.push((if paused { words::GO_AHEAD } else { words::PAUSE }, Kind::Secondary, Act::Pause(!paused)));
            }
            if e.by != me {
                buttons.push((words::NOT_TONIGHT, Kind::Secondary, Act::No));
            }
            if open {
                buttons.push((words::JOIN, Kind::Primary, Act::Open));
            } else if mine.whole || e.by == me {
                buttons.push((if ready { words::START_NOW } else { words::OPEN_NOW }, Kind::Outline(edge), Act::Open));
            }
            if !ready && mine.whole && e.still_in().any(|p| !e.part(&p.id).whole) {
                buttons.push(if mine.gives || mine.wait == Wait::Wifi { (words::STOP_GIVING, Kind::Secondary, Act::Give(false)) } else { (words::GIVE_AGAIN, Kind::Secondary, Act::Give(true)) });
            }
        }

        let p = ui.painter().clone();
        let ground = p.add(Shape::Noop);
        let inner = at.shrink2(vec2(18.0, 0.0));
        let mut y;
        if ready {
            // Everyone cheers, side by side, closer together when there are many.
            let count = e.people.iter().filter(|q| e.answer(&q.id) == Answer::In).count();
            let step = 56.0_f32.min((inner.width() - 66.0) / (count.max(2) - 1) as f32);
            let mut x = at.center().x - (step * (count - 1) as f32 + 66.0) / 2.0;
            for person in e.people.iter().filter(|q| e.answer(&q.id) == Answer::In) {
                let face = Rect::from_min_size(pos2(x, at.top() + 22.0), Vec2::splat(66.0));
                p.circle_filled(face.center(), 37.0, READY);
                self.avatars.paint(&p, face, person.identity.character, Reaction::Hype, Some(person.identity.badge), Source::Auto, Color32::WHITE);
                x += step;
            }
            let title = pos2(at.center().x, at.top() + 22.0 + 66.0 + 18.0);
            y = told(&p, words::EVERYONE_HAS_IT, title, inner.width(), theme::semibold(26.0), color::WOOL, (32.0, 1), Align2::CENTER_CENTER) + 4.0;
            y = told(&p, &words::ready(e), pos2(at.center().x, y), inner.width(), theme::body(15.0), color::TEXT_2, (22.5, 4), Align2::CENTER_CENTER) + 20.0;
        } else {
            let art = Rect::from_min_size(inner.min + vec2(0.0, 18.0), vec2(72.0, 102.0));
            let picture = self.list_poster(ui, e.poster.as_ref());
            crate::lists::poster(&p, art, picture.as_ref(), 12);
            let (x, width) = (art.right() + 14.0, inner.right() - art.right() - 14.0);
            let heading = if asked { words::says(e) } else { words::heading(e) };
            let (small, large) = (theme::semibold(15.0), theme::semibold(24.0));
            let rows = [(&heading, &small), (&e.title, &large)].map(|(words, font)| broken(&p, words, font, width, 2).len() as f32);
            let start = art.center().y - (rows[0] * 20.0 + 3.0 + rows[1] * 29.0) / 2.0;
            let below = told(&p, &heading, pos2(x, start), width, small, color::AMBER, (20.0, 2), Align2::LEFT_CENTER) + 3.0;
            told(&p, &e.title, pos2(x, below), width, large, color::WOOL, (29.0, 2), Align2::LEFT_CENTER);
            // The people, you first.
            y = art.bottom() + 18.0;
            let mut people: Vec<&Person> = e.people.iter().collect();
            people.sort_by_key(|q| q.id != me);
            for person in people {
                let told = self.session.evening_line(e, &person.id, "phone");
                let ring = Rect::from_min_size(pos2(inner.left(), y), Vec2::splat(46.0));
                theme::part_ring(&p, ring, told.part, if told.part >= 1.0 { color::TEAL } else { person.identity.badge.color() });
                self.avatars.paint_identity(&p, ring.shrink(6.0), &person.identity);
                let tone = match told.tone {
                    Tone::Good => color::TEAL,
                    Tone::Warn => color::WARN,
                    Tone::Plain => color::TEXT_2,
                };
                let end = theme::to_the_right(&p, told.end, theme::medium(13.0), tone);
                let (x, room) = (ring.right() + 12.0, inner.right() - ring.right() - 12.0 - end.size().x - if end.size().x > 0.0 { 10.0 } else { 0.0 });
                let name = if person.id == me { words::YOU } else { &person.name };
                p.galley(pos2(x, ring.center().y - 19.0), line(&p, name, theme::semibold(15.0), color::WOOL, room), color::WOOL);
                p.galley(pos2(x, ring.center().y + 2.0), line(&p, &told.note, theme::body(13.0), color::TEXT_2, room), color::TEXT_2);
                p.galley(pos2(inner.right(), ring.center().y - end.size().y / 2.0), end, tone);
                y += 58.0;
            }
            y += 6.0;
        }

        let mut act = None;
        let tall = if ready { BUTTON_H_2 } else { CARD_BUTTON };
        let half = (inner.width() - 10.0) / 2.0;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner.with_min_y(y)).id_salt(&e.id));
        for row in buttons.chunks(2) {
            let wide = if row.len() == 2 { half } else { inner.width() };
            for (i, (words, kind, what)) in row.iter().enumerate() {
                if button(&mut inside, Rect::from_min_size(pos2(inner.left() + i as f32 * (half + 10.0), y), vec2(wide, tall)), words, None, *kind) {
                    act = Some(*what);
                }
            }
            y += tall + 10.0;
        }
        let card = Rect::from_min_max(at.min, pos2(at.right(), y - 10.0 + if ready { 22.0 } else { 18.0 }));
        let (fill, edge) = if ready { (READY, READY_EDGE) } else { (color::NIGHT_2, CARD_EDGE) };
        p.set(ground, egui::epaint::RectShape::new(card, 24, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside));
        match act {
            Some(Act::Yes) => self.session.answer_tonight(&e.id, true),
            Some(Act::No) => self.session.answer_tonight(&e.id, false),
            Some(Act::Pause(on)) => self.session.pause_copy(&e.id, on),
            Some(Act::Time) => self.set_tonight(&e.list, &e.entry),
            Some(Act::Open) => self.session.open_evening(&e.id),
            Some(Act::Give(on)) => self.session.give(&e.id, on),
            None => {}
        }
        card.bottom()
    }

    /// "Start a room" and "Join" in one row, while an evening has the first place on Home.
    pub fn start_row(&mut self, ui: &mut Ui, left: f32, right: f32, y: f32, starting: bool) -> (Rect, bool, bool) {
        let card = Rect::from_min_max(pos2(left, y), pos2(right, y + BUTTON_H_HOME + 36.0));
        ui.painter().rect(card, 24, color::NIGHT_2, Stroke::new(1.0_f32, CARD_EDGE), StrokeKind::Inside);
        let row = card.shrink(18.0);
        let split = row.right() - 84.0;
        let start = button(ui, row.with_max_x(split - 10.0), if starting { "Starting…" } else { "Start a room" }, Some(Icon::Plus).filter(|_| !starting), Kind::Primary);
        (card, start, button(ui, row.with_min_x(split), "Join", None, Kind::Secondary))
    }

    // --- Off the screen ---

    /// Every frame and every tick, before the session's own turn.
    pub fn look_at_phone(&mut self) {
        if let Some(phone) = self.phone {
            (self.session.doing.metered, self.session.doing.free) = (phone.metered, Some(phone.free));
        }
        let now = chrono::Utc::now().timestamp();
        if self.session.tonight.all.iter().any(|e| e.live(now)) && self.evening.looked.is_none_or(|at| at.elapsed() > LOOK) {
            self.evening.looked = Some(Instant::now());
            self.asks.push(Ask::Phone);
        }
    }

    /// What there is to tell about the evenings right now.
    fn evening_news(&self) -> Vec<Say> {
        let s = &self.session;
        let mut news = Vec::new();
        let mut say = |key: String, (title, words): (String, String), loud| news.push(Say { key, title, words, loud });
        if let Some(e) = s.question() {
            say(format!("asks-{}", e.id), (words::says(e), e.title.clone()), true);
        }
        if let Some((e, late)) = s.late_news().and_then(|e| Some((e, words::late(e, &s.me)?))) {
            say(format!("late-{}-{}", e.id, e.hour().unwrap_or(0)), late, true);
        }
        if let Some((e, who)) = s.no_news() {
            say(format!("no-{}-{who}", e.id), words::said_no(e, &who), false);
        }
        for e in s.evenings_here().into_iter().filter(|e| e.everyone_has_it() && e.answer(&s.me) == Answer::In) {
            say(format!("all-{}", e.id), (words::EVERYONE_HAS_IT.into(), words::ready(e)), false);
        }
        news
    }

    /// On the screen everything is there to see, so none of it is told again later.
    pub fn evening_seen(&mut self) {
        self.evening.stopped = false;
        for say in self.evening_news() {
            self.evening.said.insert(say.key);
        }
    }

    /// Off the screen: tell what is new.
    pub fn evening_unseen(&mut self) {
        for say in self.evening_news() {
            if self.evening.said.insert(say.key.clone()) {
                self.asks.push(Ask::Say(say));
            }
        }
    }

    fn evening_notice(&self) -> Notice {
        let s = &self.session;
        let now = chrono::Utc::now().timestamp();
        let live = || s.tonight.all.iter().filter(|e| e.live(now) && e.answer(&s.me) == Answer::In);
        if let Some((e, film)) = live().find_map(|e| Some((e, e.film.as_ref().filter(|_| !e.part(&s.me).whole)?))).filter(|_| !self.evening.stopped) {
            let part = e.part(&s.me);
            let (title, words) = words::notice(e, &s.me);
            let first = match part.wait {
                Wait::Paused => (words::GO_AHEAD, 2),
                Wait::Wifi => (words::USE_MOBILE, 4),
                Wait::Room => (words::TRY_AGAIN, 5),
                _ => (words::PAUSE, 1),
            };
            let part = Some((part.got as f64 / film.size.max(1) as f64 * 100.0) as u8);
            return Notice { evening: e.id.clone(), title, words, part, buttons: vec![first, (words::STOP, 3)] };
        }
        let given = live().find(|e| s.giving(e));
        given.map_or_else(Notice::default, |e| {
            let (title, words) = words::notice_giving(e, &s.me);
            Notice { evening: e.id.clone(), title, words, part: None, buttons: vec![(words::STOP_GIVING, 6)] }
        })
    }

    /// Android keeps us running while a film is on its way, and wakes for the hour.
    pub fn tell_android_tonight(&mut self) {
        let notice = self.evening_notice();
        if notice != self.evening.notice {
            self.evening.notice = notice.clone();
            self.asks.push(Ask::Evening(notice));
        }
        let s = &self.session;
        let now = chrono::Utc::now().timestamp();
        let next = s.tonight.all.iter().filter(|e| s.films_open() && e.live(now) && e.answer(&s.me) == Answer::In && s.has_copy(e) && e.called_at(now).is_none()).filter_map(|e| Some((e.hour().filter(|h| *h > now)?, e))).min_by_key(|(hour, _)| *hour);
        let alarm = next.map(|(at, e)| Alarm { from: format!("tonight-{}", e.id), at, title: words::call(e, &e.by, &s.me), words: e.title.clone() });
        // The first time also when there is none: an older one may still be set.
        if self.evening.alarm.as_ref() != Some(&alarm) {
            self.evening.alarm = Some(alarm.clone());
            self.asks.push(Ask::Alarm(alarm));
        }
    }

    /// A button on that notification, by its number.
    pub fn noticed(&mut self, what: i32) {
        let id = self.evening.notice.evening.clone();
        match what {
            1 => self.session.pause_copy(&id, true),
            2 => self.session.pause_copy(&id, false),
            3 => {
                self.session.pause_copy(&id, true);
                self.evening.stopped = true;
            }
            4 => self.session.use_mobile_data(&id),
            5 => {
                self.evening.looked = None;
                self.session.try_again(&id);
            }
            6 => self.session.give(&id, false),
            _ => {}
        }
    }

    /// An evening is on, so there is something to look after now and then.
    pub fn evening_on(&self) -> bool {
        !self.evening.notice.title.is_empty()
    }
}

/// The hours to choose from: none, three likely ones, or any quarter of an hour. They wrap
/// from `at` down. Returns where they end.
fn pick_hour(ui: &mut Ui, choose: &mut Choose, at: Rect) -> f32 {
    let mut next = at.min;
    let mut hour = |words: &str, on: bool| {
        let font = theme::semibold(text::BODY);
        let galley = ui.painter().layout_no_wrap(words.to_owned(), font, if on { color::INK } else { color::TEXT_2 });
        let size = vec2(galley.size().x + 32.0, CARD_BUTTON);
        if next.x > at.left() && next.x + size.x > at.right() {
            next = pos2(at.left(), next.y + CARD_BUTTON + 8.0);
        }
        let rect = Rect::from_min_size(next, size);
        next.x += size.x + 8.0;
        let resp = ui.interact(rect, ui.id().with(("hour", words)), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, words));
        let p = ui.painter();
        let pressed = resp.is_pointer_button_down_on();
        p.rect_filled(rect, radius::PILL, if on { color::WOOL } else if pressed { color::SMOKE } else { Color32::TRANSPARENT });
        if !on {
            p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        }
        p.galley(rect.center() - galley.size() / 2.0, galley, color::WOOL);
        theme::focus_ring(p, rect, radius::PILL, &resp);
        resp.clicked()
    };
    if hour(words::NO_TIME, choose.when == When::NoTime) {
        (choose.when, choose.other) = (When::NoTime, false);
    }
    for at in choose.hours {
        if hour(&words::clock(at), !choose.other && choose.when == When::At(at)) {
            (choose.when, choose.other) = (When::At(at), false);
        }
    }
    let now = chrono::Utc::now().timestamp();
    match choose.when {
        When::At(at) if choose.other => {
            let less = hour("−", false);
            hour(&words::clock(at), true);
            let step = i64::from(hour("+", false)) - i64::from(less);
            // Never into the past, and never past tomorrow.
            choose.when = When::At((at + step * 900).clamp(tonight::after(now), tonight::after(now + 24 * 3600)));
        }
        when => {
            if hour(words::OTHER, false) {
                choose.other = true;
                if !matches!(when, When::At(_)) {
                    choose.when = When::At(tonight::after(now + 30 * 60));
                }
            }
        }
    }
    next.y + CARD_BUTTON
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamma_core::tonight::{Film, Mine, Part, Plan};

    #[test]
    fn off_the_screen_android_hears_what_it_needs() {
        let folder = std::env::temp_dir().join(format!("lamma-evening-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = App::new(&Context::default(), Err("no player here".into()), folder.clone());
        app.session.net.share.set_open(true);
        let me = app.session.me.clone();
        let hour = chrono::Utc::now().timestamp() + 3600;
        let identity = app.session.prefs.identity;
        let person = |id: &str| Person { id: id.into(), name: id.into(), identity };
        let whole = Part { at: 1, answer: Answer::In, film: "f".into(), whole: true, got: 1000, ..Default::default() };
        let mut e = Evening { id: "e".into(), title: "Ridge".into(), people: vec![person(&me), person("yacine")], by: "yacine".into(), made: hour - 7200, ..Default::default() };
        e.plan = Plan { at: 1, when: When::At(hour), ..Default::default() };
        e.film = Some(Film { at: 1, fingerprint: "f".into(), name: "ridge.mkv".into(), size: 1000 });
        e.parts = [("yacine".to_string(), whole.clone())].into();
        app.session.tonight.all = vec![e];
        fn mine(app: &mut App, part: Part) {
            let me = app.session.me.clone();
            app.session.tonight.all[0].parts.insert(me, part);
        }

        // The question is told once, and not at all when it was seen on the screen.
        app.evening_unseen();
        app.evening_unseen();
        assert_eq!(app.asks.iter().filter(|a| matches!(a, Ask::Say(say) if say.loud && say.key == "asks-e")).count(), 1);
        assert!(app.evening_notice().title.is_empty(), "nobody said yes yet");

        // On its way: how far, and Pause and Stop. Stop pauses it, and the notification goes.
        mine(&mut app, Part { at: 1, answer: Answer::In, film: "f".into(), got: 300, ..Default::default() });
        app.tell_android_tonight();
        assert_eq!((app.evening.notice.part, app.evening.notice.buttons.iter().map(|b| b.1).collect::<Vec<_>>()), (Some(30), vec![1, 3]));
        assert_eq!(app.evening.alarm, Some(None), "without our copy the hour is quiet");
        app.noticed(3);
        assert!(app.session.tonight.mine["e"].paused && app.evening_notice().title.is_empty());
        app.evening_seen();
        assert!(!app.evening_notice().title.is_empty(), "Lamma was opened again");

        // Ours is whole: Android wakes for the hour, and pressing its call later brings it back.
        mine(&mut app, whole);
        app.session.tonight.mine.insert("e".into(), Mine { film: "f".into(), size: 1000, path: Some("/nowhere.mkv".into()), ..Default::default() });
        app.tell_android_tonight();
        assert_eq!(app.evening.alarm.clone().flatten().map(|a| (a.from, a.at)), Some(("tonight-e".into(), hour)));

        // Getting films from friends is locked: the hour is taken back, and none can be set.
        app.session.net.share.set_open(false);
        app.asks.clear();
        app.tell_android_tonight();
        assert!(app.evening.alarm == Some(None) && matches!(app.asks.last(), Some(Ask::Alarm(None))), "a locked Lamma left the hour ringing");
        app.set_tonight("list", "entry");
        assert!(app.evening.choose.is_none() && app.session.toasts.texts().any(|t| t == lamma_core::lock::WORDS));
        app.session.net.share.set_open(true);
        assert!(app.evening_calls("tonight-e") && !app.evening_calls("tonight-x") && !app.evening_calls("e"));

        // Nobody has the next one: the file that is picked is for the evening, not for a room.
        let entry = |id: &str| lamma_core::lists::Entry { id: id.into(), series: false, tmdb: 0, title: "Moons".into(), year: String::new(), poster: None, backdrop: None, overview: String::new(), rating: 0.0, genres: Vec::new(), length: 0, trailer: None, source: None, added_by: me.clone(), added_at: 1, votes: Default::default(), removed_at: 0, watched_at: 0 };
        let mut list = lamma_core::lists::WatchList::new("list".into(), "Friday", vec![person("yacine"), person(&me)], 1);
        list.entries.push(entry("moons"));
        app.session.lists.all.push(list);
        let film = folder.join("moons.mkv");
        std::fs::write(&film, [7u8; 90]).unwrap();
        let film = film.to_str().unwrap();
        assert!(!app.took_evening_film(film), "no evening is being set");
        app.set_tonight("list", "moons");
        assert!(app.overs.open == Some(Over::Small) && app.evening.choose.as_ref().unwrap().people[0].id == me);
        assert!(app.took_evening_film(film) && app.overs.open == Some(Over::Tonight));
        assert_eq!(app.evening.choose.as_ref().unwrap().file, Some((film.to_string(), 90)));
        std::fs::remove_dir_all(&folder).ok();
    }
}
