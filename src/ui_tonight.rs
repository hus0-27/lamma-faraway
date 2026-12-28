//! Tonight, on the computer: setting an evening from a watch list, answering a friend's, and
//! its card on Home. What happens is decided in the core (`session/evenings.rs`), and every
//! text is in `lamma_core::tonight::words`.

use crate::App;
use crate::ld::icons::{self, Icon};
use crate::ld::identity::Identity;
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common as common;
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Id, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::tonight::words::{self, Tone};
use lamma_core::tonight::{self, Answer, Evening, Wait, When};

/// The card once everyone has the film.
const READY: Color32 = Color32::from_rgb(0x10, 0x20, 0x1F);
const READY_LINE: Color32 = Color32::from_rgb(0x1F, 0x5A, 0x52);

/// An evening being set, or its hour being changed.
struct Choose {
    list: String,
    entry: String,
    change: Option<String>,
    when: When,
    /// The hour is being picked by the quarter.
    other: bool,
    hours: [i64; 3],
    /// Our copy: its path and size.
    file: Option<(String, u64)>,
    /// "Nobody has it yet" was answered.
    go_on: bool,
}

#[derive(Default)]
pub struct TonightUi {
    choose: Option<Choose>,
    /// The chosen way out in the late warning.
    late: usize,
    /// Closing the window with a film on its way asks first.
    closing: bool,
    pub quit: bool,
    /// The question the window has already asked attention for.
    asked: Option<String>,
    pub awake: crate::awake::Awake,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pill {
    Amber,
    Smoke,
    Line,
    Quiet,
}

fn pill_width(ui: &Ui, words: &str, icon: Option<Icon>, size: f32) -> f32 {
    ui.painter().layout_no_wrap(words.to_owned(), theme::semibold(size), color::WOOL).size().x + 40.0 + if icon.is_some() { size + 13.0 } else { 0.0 }
}

/// A round-ended button in the place given. `of`: what it belongs to, where the same words
/// can stand on the page twice.
pub fn pill_at(ui: &Ui, rect: Rect, of: &str, words: &str, icon: Option<Icon>, look: Pill, size: f32) -> Response {
    let response = ui.interact(rect, ui.id().with(("pill", of, words)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, words));
    let (fill, tone, edge) = match look {
        Pill::Amber => (color::AMBER, color::INK, None),
        Pill::Smoke => (color::SMOKE, color::WOOL, None),
        Pill::Line => (Color32::TRANSPARENT, color::TEXT_2, Some(color::LINE)),
        Pill::Quiet => (Color32::TRANSPARENT, color::TEXT_2, None),
    };
    let p = ui.painter();
    p.rect_filled(rect, radius::PILL, fill);
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    p.rect_filled(rect, radius::PILL, if look == Pill::Amber { color::WHITE_16 } else { color::WHITE_08 }.gamma_multiply(hover));
    if let Some(edge) = edge {
        p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    }
    let galley = p.layout_no_wrap(words.to_owned(), theme::semibold(size), tone);
    let mark = size + 4.0;
    let wide = galley.size().x + if icon.is_some() { mark + 9.0 } else { 0.0 };
    let mut x = rect.center().x - wide / 2.0;
    if let Some(icon) = icon {
        icons::paint(p, Rect::from_center_size(pos2(x + mark / 2.0, rect.center().y), Vec2::splat(mark)), icon, tone);
        x += mark + 9.0;
    }
    p.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, tone);
    theme::focus_ring(p, rect, radius::PILL, &response);
    response
}

pub fn pill(ui: &mut Ui, words: &str, icon: Option<Icon>, look: Pill, tall: f32) -> Response {
    let size = vec2(pill_width(ui, words, icon, text::BUTTON), tall);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    pill_at(ui, rect, "", words, icon, look, text::BUTTON)
}

/// Text laid out to wrap in `width`, in at most `rows` lines.
fn laid(ui: &Ui, words: &str, font: egui::FontId, tone: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(crate::ld::bidi::visual(words).into_owned(), font, tone, width.max(40.0));
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// A window over everything, as tall as what is in it. A click beside it, or Esc, puts it away.
fn window(ctx: &egui::Context, id: &str, wide: f32, pad: i8, body: impl FnOnce(&mut Ui)) -> bool {
    let screen = ctx.screen_rect();
    let mut away = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    egui::Area::new(Id::new((id, "veil"))).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (veil, response) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(veil, 0.0, color::NIGHT.gamma_multiply(0.72));
        away |= response.clicked();
    });
    let wide = wide.min(screen.width() - 48.0);
    egui::Area::new(Id::new((id, "window"))).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
        let shadow = egui::Shadow { offset: [0, 24], blur: 64, spread: 0, color: Color32::from_black_alpha(150) };
        egui::Frame::new().fill(color::NIGHT_2).stroke(Stroke::new(1.0_f32, color::LINE)).corner_radius(radius::PANEL).inner_margin(egui::Margin::same(pad)).shadow(shadow).show(ui, |ui| {
            ui.set_width(wide - 2.0 * f32::from(pad));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            body(ui);
        });
    });
    away
}

/// What stands beside a question's words.
enum Beside {
    Icon(Icon, Color32),
    Face(Identity),
}

/// One small question: a picture, a title, a few words and two answers. `Some(n)`: the answer
/// pressed; `Some(2)`: put away.
fn question(app: &mut App, ctx: &egui::Context, beside: Beside, (title, note): (&str, &str), answers: [&str; 2]) -> Option<usize> {
    let mut pressed = None;
    let away = window(ctx, "tonight-question", 440.0, 24, |ui| {
        let words = ui.available_width() - 58.0;
        let title = laid(ui, title, theme::semibold(18.0), color::WOOL, words, 3);
        let note = laid(ui, note, theme::body(14.0), color::TEXT_2, words, 6);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), (title.size().y + 6.0 + note.size().y).max(44.0)), Sense::hover());
        let tile = Rect::from_min_size(rect.min, Vec2::splat(44.0));
        match beside {
            Beside::Icon(icon, tone) => {
                ui.painter().rect_filled(tile, radius::M, tone.gamma_multiply(0.18));
                icons::paint(ui.painter(), tile.shrink(11.0), icon, tone);
            }
            Beside::Face(identity) => app.avatars.paint_identity(ui.painter(), tile, &identity),
        }
        let at = rect.min + vec2(58.0, 0.0);
        let below = at + vec2(0.0, title.size().y + 6.0);
        ui.painter().galley(at, title, color::WOOL);
        ui.painter().galley(below, note, color::TEXT_2);
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (i, (words, look)) in answers.into_iter().zip([Pill::Amber, Pill::Smoke]).enumerate() {
                if pill(ui, words, None, look, 44.0).clicked() {
                    pressed = Some(i);
                }
            }
        });
    });
    pressed.or(away.then_some(2))
}

/// The hours to choose from: none, three likely ones, or any quarter of an hour.
fn pick_hour(ui: &mut Ui, choose: &mut Choose) {
    let hour = |ui: &mut Ui, words: &str, on: bool| {
        let wide = ui.painter().layout_no_wrap(words.to_owned(), theme::semibold(text::BODY), color::WOOL).size().x + 36.0;
        let (rect, response) = ui.allocate_exact_size(vec2(wide, 44.0), Sense::click());
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, words));
        let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && !on, 0.12);
        let p = ui.painter();
        p.rect_filled(rect, radius::PILL, if on { color::WOOL } else { color::WHITE_08.gamma_multiply(hover) });
        if !on {
            p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        }
        p.text(rect.center(), Align2::CENTER_CENTER, words, theme::semibold(text::BODY), if on { color::INK } else { color::TEXT_2 });
        theme::focus_ring(p, rect, radius::PILL, &response);
        response.clicked()
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        if hour(ui, words::NO_TIME, choose.when == When::NoTime) {
            (choose.when, choose.other) = (When::NoTime, false);
        }
        for at in choose.hours {
            if hour(ui, &words::clock(at), !choose.other && choose.when == When::At(at)) {
                (choose.when, choose.other) = (When::At(at), false);
            }
        }
        let When::At(at) = choose.when else {
            if hour(ui, words::OTHER, false) {
                (choose.when, choose.other) = (When::At(tonight::after(chrono::Utc::now().timestamp() + 30 * 60)), true);
            }
            return;
        };
        if !choose.other {
            choose.other = hour(ui, words::OTHER, false);
            return;
        }
        let mut step = 0;
        if hour(ui, "−", false) {
            step = -900;
        }
        hour(ui, &words::clock(at), true);
        if hour(ui, "+", false) {
            step = 900;
        }
        // Never into the past, and never past tomorrow.
        let now = chrono::Utc::now().timestamp();
        choose.when = When::At((at + step).clamp(tonight::after(now), tonight::after(now + 24 * 3600)));
    });
}

impl App {
    /// "Tonight" was pressed on a watch list's entry.
    pub(crate) fn set_tonight(&mut self, list: &str, entry: &str) {
        if !self.films_open() {
            self.say_locked();
            return;
        }
        self.lists_ui.open = None;
        let evening = self.evening_of(list, entry).cloned();
        if let Some(e) = evening.as_ref().filter(|e| e.by != self.me) {
            // A friend set it already: their question comes back, or Home shows the evening.
            self.ask_me_again(&e.id);
            return;
        }
        let Some(e) = self.lists.all.iter().find(|l| l.id == list).and_then(|l| l.entries.iter().find(|e| e.id == entry)).cloned() else { return };
        let hours = tonight::hours(chrono::Local::now());
        let when = evening.as_ref().map_or(When::NoTime, |e| e.plan.when);
        self.evening_ui.choose = Some(Choose {
            list: list.into(),
            entry: entry.into(),
            other: matches!(when, When::At(at) if !hours.contains(&at)),
            go_on: evening.is_some(),
            change: evening.map(|e| e.id),
            when,
            hours,
            file: self.copy_of_entry(&e),
        });
    }

    /// Everything about an evening that can stand over Home: setting one, a friend's question,
    /// and what whoever is in should know.
    pub(crate) fn tonight_windows(&mut self, ctx: &egui::Context) {
        if self.calling_shown.is_some() || self.evening_ui.closing {
            return;
        }
        if self.evening_ui.choose.is_some() {
            self.choose_window(ctx);
        } else if self.lists_ui.open.is_some() || self.lists_ui.making.is_some() || matches!(self.link, crate::Link::Connecting) {
            // One thing at a time.
        } else if let Some(e) = self.question().cloned() {
            self.question_window(ctx, &e);
        } else if let Some(e) = self.late_news().cloned() {
            self.late_window(ctx, &e);
        } else if let Some((e, who)) = self.no_news().map(|(e, who)| (e.clone(), who)) {
            let (title, note) = words::said_no(&e, &who);
            let face = e.person(&who).map_or(self.prefs.identity, |p| p.identity);
            let alone = e.still_in().count() < 2;
            let answers = if alone { [words::ANOTHER_EVENING, words::CALL_OFF] } else { [words::GO_ON, words::ANOTHER_EVENING] };
            let Some(pressed) = question(self, ctx, Beside::Face(face), (&title, &note), answers) else { return };
            self.go_on_without(&e.id, &who);
            match (alone, pressed) {
                (true, 0) | (false, 1) => self.set_when(&e.id, When::Later),
                (true, 1) => self.call_off(&e.id),
                _ => {}
            }
        } else if let Some((e, wait)) = self.evenings_here().into_iter().find_map(|e| Some((e.clone(), self.trouble(e)?))) {
            if wait == Wait::Room {
                let note = words::no_room(&e, None);
                match question(self, ctx, Beside::Icon(Icon::Library, color::BAD), (words::NO_ROOM_COMPUTER, &note), [words::TRY_AGAIN, words::NOT_TONIGHT]) {
                    Some(0) => self.try_again(&e.id),
                    Some(1) => self.answer_tonight(&e.id, false),
                    Some(_) => self.trouble_read(&e.id),
                    None => {}
                }
            } else if let Some(giver) = e.people.iter().find(|p| p.id != self.me && e.part(&p.id).whole).cloned() {
                let (title, note) = words::waiting(&e, &giver.name, &self.me);
                match question(self, ctx, Beside::Face(giver.identity), (&title, &note), [words::KEEP_WAITING, words::STOP]) {
                    Some(1) => self.pause_copy(&e.id, true),
                    Some(_) => self.trouble_read(&e.id),
                    None => {}
                }
            }
        }
    }

    fn choose_window(&mut self, ctx: &egui::Context) {
        let Some(mut choose) = self.evening_ui.choose.take() else { return };
        let Some(list) = self.lists.all.iter().find(|l| l.id == choose.list).cloned() else { return };
        let Some(entry) = list.entries.iter().find(|e| e.id == choose.entry).cloned() else { return };
        let holders: Vec<String> = list.holders(&entry.id).into_iter().filter(|p| p.id != self.me).map(|p| p.id.clone()).collect();
        if !choose.go_on && choose.file.is_none() && (entry.series || holders.is_empty()) {
            let (title, note) = if entry.series { words::which_episode(&entry.title) } else { words::nobody_has(&entry.title) };
            match question(self, ctx, Beside::Icon(Icon::Film, color::AMBER), (&title, &note), [words::CHOOSE_FILE, words::ANYWAY]) {
                Some(0) => {
                    if let Some(path) = crate::pick_film() {
                        choose.file = std::fs::metadata(&path).ok().map(|m| (path, m.len()));
                    }
                }
                Some(1) => choose.go_on = true,
                Some(_) => return,
                None => {}
            }
            self.evening_ui.choose = Some(choose);
            return;
        }
        let evening = choose.change.as_ref().and_then(|id| self.tonight.get(id)).cloned();
        let poster = entry.poster.clone().and_then(|p| self.list_poster(ctx, &p));
        let mut people: Vec<lamma_core::lists::Person> = list.people().cloned().collect();
        people.sort_by_key(|p| p.id != self.me);
        let has = |id: &str| if id == self.me { choose.file.is_some() } else { holders.iter().any(|h| h == id) };
        let lines: Vec<(String, Identity, String, bool)> = people
            .iter()
            .map(|p| {
                let mine = p.id == self.me;
                let name = if mine { words::YOU.to_string() } else { p.name.clone() };
                match &evening {
                    Some(e) => {
                        let line = self.evening_line(e, &p.id, "computer");
                        (name, p.identity, line.note, line.tone == Tone::Good)
                    }
                    None => (name, p.identity, words::before(has(&p.id), mine, "computer"), has(&p.id)),
                }
            })
            .collect();
        let need = people.iter().filter(|p| !has(&p.id)).count();
        let facts = words::facts(if entry.series { 0 } else { entry.length }, choose.file.as_ref().map_or(0, |(_, size)| *size), evening.is_none());
        let (mut done, mut no, mut off) = (false, false, false);
        let away = window(ctx, "tonight-choose", 760.0, 32, |ui| {
            ui.horizontal_top(|ui| {
                let (art, _) = ui.allocate_exact_size(vec2(190.0, 268.0), Sense::hover());
                crate::ui_lists::poster_art(ui.painter(), art, poster.as_ref());
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    common::clipped(ui, &words::ask(&entry.title), theme::semibold(text::HEADLINE), color::WOOL, 2);
                    ui.add_space(8.0);
                    common::label(ui, facts, theme::body(text::BODY), color::TEXT_2);
                    ui.add_space(24.0);
                    let half = (ui.available_width() - 20.0) / 2.0;
                    egui::ScrollArea::vertical().max_height(156.0).show(ui, |ui| {
                        for pair in lines.chunks(2) {
                            let (row, _) = ui.allocate_exact_size(vec2(half * 2.0 + 20.0, 58.0), Sense::hover());
                            for (i, (name, identity, note, good)) in pair.iter().enumerate() {
                                let at = row.min + vec2(i as f32 * (half + 20.0), 0.0);
                                self.avatars.paint_identity(ui.painter(), Rect::from_min_size(at, Vec2::splat(40.0)), identity);
                                let p = ui.painter();
                                let name = common::elided(p, name, theme::semibold(text::BODY), color::WOOL, half - 52.0);
                                p.galley(at + vec2(52.0, 1.0), name, color::WOOL);
                                let tone = if *good { color::TEAL } else { color::TEXT_2 };
                                p.galley(at + vec2(52.0, 21.0), common::elided(p, note, theme::body(text::SMALL), tone, half - 52.0), tone);
                            }
                        }
                    });
                    if evening.is_none() {
                        ui.add_space(6.0);
                        common::label(ui, words::how_it_goes(need, choose.file.is_some()), theme::body(14.0), color::TEXT_2);
                    }
                });
            });
            ui.add_space(26.0);
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, color::LINE);
            ui.add_space(24.0);
            common::label(ui, words::WHAT_TIME, theme::semibold(17.0), color::WOOL);
            ui.add_space(4.0);
            common::label(ui, words::WHY_A_TIME, theme::body(14.0), color::TEXT_2);
            ui.add_space(16.0);
            pick_hour(ui, &mut choose);
            ui.add_space(30.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 48.0), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                done = pill(ui, if evening.is_some() { words::SAVE_TIME } else { words::ASK }, Some(Icon::Moon), Pill::Amber, 48.0).clicked();
                no = pill(ui, words::NOT_NOW, None, Pill::Smoke, 48.0).clicked();
                if evening.is_some() {
                    off = pill(ui, words::CALL_OFF, None, Pill::Quiet, 48.0).clicked();
                }
            });
        });
        match (&evening, done, off) {
            (Some(e), _, true) => self.call_off(&e.id),
            (Some(e), true, _) => self.set_when(&e.id, choose.when),
            (None, true, _) => {
                let file = choose.file.as_ref().map(|(path, _)| path.as_str());
                self.ask_tonight(&choose.list, &choose.entry, choose.when, file);
            }
            _ if away || no => {}
            _ => self.evening_ui.choose = Some(choose),
        }
    }

    /// A friend asks about tonight.
    fn question_window(&mut self, ctx: &egui::Context, e: &Evening) {
        if self.evening_ui.asked.as_ref() != Some(&e.id) {
            self.evening_ui.asked = Some(e.id.clone());
            // If Lamma is behind other windows, its icon asks for attention.
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        let poster = e.poster.clone().and_then(|p| self.list_poster(ctx, &p));
        let copy = self.question_copy(e);
        let needs = !self.has_copy(e);
        let identity = e.person(&e.by).map_or(self.prefs.identity, |p| p.identity);
        let (mut yes, mut no) = (false, false);
        let away = window(ctx, "tonight-asked", 640.0, 32, |ui| {
            ui.horizontal_top(|ui| {
                let (art, _) = ui.allocate_exact_size(vec2(190.0, 268.0), Sense::hover());
                crate::ui_lists::poster_art(ui.painter(), art, poster.as_ref());
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    let (face, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                    self.avatars.paint_identity(ui.painter(), face, &identity);
                    ui.add_space(12.0);
                    common::label(ui, words::says(e), theme::semibold(17.0), color::AMBER);
                    ui.add_space(4.0);
                    common::clipped(ui, &e.title, theme::semibold(text::HEADLINE), color::WOOL, 2);
                    ui.add_space(12.0);
                    common::label(ui, copy, theme::body(text::BODY), color::TEXT_2);
                    if needs {
                        ui.add_space(8.0);
                        common::label(ui, words::CAN_LEAVE, theme::body(text::SMALL), color::TEXT_2);
                    }
                });
            });
            ui.add_space(28.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 48.0), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (words, icon) = if needs { (words::GET_IT, Icon::Download) } else { (words::IM_IN, Icon::Check) };
                yes = pill(ui, words, Some(icon), Pill::Amber, 48.0).clicked();
                no = pill(ui, words::NOT_TONIGHT, None, Pill::Smoke, 48.0).clicked();
            });
        });
        if yes || no {
            self.answer_tonight(&e.id, yes);
        } else if away {
            // Not answered yet: it waits on Home.
            self.put_off_question(&e.id);
        }
    }

    /// Somebody's copy won't be there in time: said early, to whoever set the evening.
    fn late_window(&mut self, ctx: &egui::Context, e: &Evening) {
        let Some((title, note)) = words::late(e, &self.me) else { return };
        let Some((person, due)) = e.late().first().map(|(p, due)| ((*p).clone(), *due)) else { return };
        let to = tonight::after(due);
        let part = self.evening_line(e, &person.id, "computer").part;
        let ways = [words::leave_it(e, &self.me), words::move_it(to), words::another_evening()];
        let mut done = false;
        let away = window(ctx, "tonight-late", 460.0, 28, |ui| {
            let words = ui.available_width() - 84.0;
            let title = laid(ui, &title, theme::semibold(22.0), color::WOOL, words, 3);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), title.size().y.max(64.0)), Sense::hover());
            let ring = Rect::from_min_size(rect.min, Vec2::splat(64.0));
            theme::part_ring(ui.painter(), ring, part, color::WARN);
            self.avatars.paint_identity(ui.painter(), ring.shrink(7.0), &person.identity);
            ui.painter().galley(pos2(rect.left() + 84.0, rect.center().y - title.size().y / 2.0), title, color::WOOL);
            ui.add_space(16.0);
            common::label(ui, note, theme::body(text::BODY), color::TEXT_2);
            ui.add_space(18.0);
            for (i, (title, note)) in ways.iter().enumerate() {
                let on = self.evening_ui.late == i;
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::click());
                response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, title));
                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && !on, 0.12);
                let p = ui.painter();
                p.rect_filled(rect, radius::L, if on { color::AMBER.gamma_multiply(0.12) } else { color::WHITE_08.gamma_multiply(hover) });
                p.rect_stroke(rect, radius::L, Stroke::new(1.0_f32, if on { color::AMBER } else { color::LINE }), StrokeKind::Inside);
                p.galley(rect.min + vec2(18.0, 13.0), common::elided(p, title, theme::semibold(text::BODY), color::WOOL, rect.width() - 36.0), color::WOOL);
                p.galley(rect.min + vec2(18.0, 35.0), common::elided(p, note, theme::body(text::SMALL), color::TEXT_2, rect.width() - 36.0), color::TEXT_2);
                theme::focus_ring(p, rect, radius::L, &response);
                if response.clicked() {
                    self.evening_ui.late = i;
                }
                ui.add_space(10.0);
            }
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            done = pill_at(ui, rect, "", words::DONE, None, Pill::Amber, text::BUTTON).clicked();
        });
        if !done && !away {
            return;
        }
        self.late_read(&e.id);
        match std::mem::take(&mut self.evening_ui.late) {
            1 if done => self.set_when(&e.id, When::At(to)),
            2 if done => self.set_when(&e.id, When::Later),
            _ => {}
        }
    }

    /// The evenings on Home, over "Start a room".
    pub(crate) fn evening_cards(&mut self, ui: &mut Ui) {
        let evenings: Vec<Evening> = self.evenings_here().into_iter().cloned().collect();
        for e in &evenings {
            self.evening_card(ui, e);
            ui.add_space(8.0);
        }
    }

    fn evening_card(&mut self, ui: &mut Ui, e: &Evening) {
        let me = self.me.clone();
        let mine = e.part(&me);
        let ready = e.everyone_has_it();
        let asked = mine.answer == Answer::Asked;
        let open = self.in_evening_room(e) || e.called_at(chrono::Utc::now().timestamp()).is_some();
        #[derive(Clone, Copy, PartialEq)]
        enum Act {
            Yes,
            No,
            Pause(bool),
            Time,
            Open,
            Give(bool),
            Awake(bool),
        }
        let mut buttons: Vec<(&str, Pill, Act)> = Vec::new();
        if asked {
            buttons.push((if self.has_copy(e) { words::IM_IN } else { words::GET_IT }, Pill::Amber, Act::Yes));
            buttons.push((words::NOT_TONIGHT, Pill::Smoke, Act::No));
        } else {
            if e.by == me {
                buttons.push((words::CHANGE_TIME, Pill::Smoke, Act::Time));
            }
            if !mine.whole && e.film.is_some() {
                let paused = mine.wait == Wait::Paused;
                buttons.push((if paused { words::GO_AHEAD } else { words::PAUSE }, Pill::Smoke, Act::Pause(!paused)));
            }
            buttons.push(if open { (words::JOIN, Pill::Amber, Act::Open) } else { (if ready { words::START_NOW } else { words::OPEN_NOW }, Pill::Line, Act::Open) });
        }
        let on_its_way = !asked && ((!mine.whole && e.film.is_some()) || self.giving(e));
        let mut quiet: Vec<(&str, Act)> = Vec::new();
        if !asked && e.by != me {
            quiet.push((words::NOT_TONIGHT, Act::No));
        }
        if !asked && !ready && mine.whole && e.still_in().any(|p| !e.part(&p.id).whole) {
            quiet.push(if mine.gives { (words::STOP_GIVING, Act::Give(false)) } else { (words::GIVE_AGAIN, Act::Give(true)) });
        }

        // How tall it is depends on the words and on how many people there are.
        let wide = ui.available_width();
        let art = vec2(200.0, 282.0);
        let rest = wide - 56.0 - art.x - 64.0;
        let middle = rest * 0.45;
        let list = rest - middle;
        let heading = if ready { words::EVERYONE_HAS_IT.to_string() } else { words::heading(e) };
        let title = laid(ui, &e.title, theme::semibold(34.0), color::WOOL, middle, 2);
        let story = if asked { self.question_copy(e) } else { words::whats_happening(e, &me) };
        let story = laid(ui, &story, theme::body(text::BODY), color::TEXT_2, middle.min(340.0), 7);
        let mut rows = vec![Vec::new()];
        let mut x = 0.0;
        for button in buttons {
            let w = pill_width(ui, button.0, None, text::BUTTON);
            if x > 0.0 && x + w > middle {
                rows.push(Vec::new());
                x = 0.0;
            }
            rows.last_mut().expect("starts with one").push((x, w, button));
            x += w + 10.0;
        }
        let words_tall = 24.0 + 6.0 + title.size().y + 14.0 + story.size().y;
        let buttons_tall = rows.len() as f32 * 54.0 - 10.0;
        let tall = art.y.max(e.people.len() as f32 * 70.0 - 10.0).max(words_tall + 20.0 + buttons_tall);
        let strip = if on_its_way || !quiet.is_empty() { 81.0 } else { 0.0 };
        let (card, _) = ui.allocate_exact_size(vec2(wide, tall + 56.0 + strip), Sense::hover());
        let (fill, edge) = if ready { (READY, READY_LINE) } else { (color::NIGHT_2, color::LINE) };
        ui.painter().rect_filled(card, radius::PANEL, fill);
        ui.painter().rect_stroke(card, radius::PANEL, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        let poster = e.poster.clone().and_then(|p| self.list_poster(ui.ctx(), &p));
        let art = Rect::from_min_size(card.min + Vec2::splat(28.0), art);
        crate::ui_lists::poster_art(ui.painter(), art, poster.as_ref());

        let mut act = None;
        let at = pos2(art.right() + 32.0, art.top());
        ui.painter().text(at, Align2::LEFT_TOP, heading, theme::semibold(17.0), if ready { color::TEAL } else { color::AMBER });
        let below = at.y + 30.0 + title.size().y + 14.0;
        ui.painter().galley(pos2(at.x, at.y + 30.0), title, color::WOOL);
        ui.painter().galley(pos2(at.x, below), story, color::TEXT_2);
        for (i, row) in rows.iter().enumerate() {
            let y = art.top() + tall - buttons_tall + i as f32 * 54.0;
            for (x, w, (words, look, what)) in row {
                if pill_at(ui, Rect::from_min_size(pos2(at.x + x, y), vec2(*w, 44.0)), &e.id, words, None, *look, text::BUTTON).clicked() {
                    act = Some(*what);
                }
            }
        }
        // The people, you first.
        let left = at.x + middle + 32.0;
        let mut people: Vec<&lamma_core::lists::Person> = e.people.iter().collect();
        people.sort_by_key(|p| p.id != me);
        for (i, person) in people.into_iter().enumerate() {
            let line = self.evening_line(e, &person.id, "computer");
            let ring = Rect::from_min_size(pos2(left, art.top() + i as f32 * 70.0), Vec2::splat(54.0));
            let p = ui.painter();
            theme::part_ring(p, ring, line.part, if line.part >= 1.0 { color::TEAL } else { person.identity.badge.color() });
            self.avatars.paint_identity(p, ring.shrink(6.0), &person.identity);
            let tone = match line.tone {
                Tone::Good => color::TEAL,
                Tone::Warn => color::WARN,
                Tone::Plain => color::TEXT_2,
            };
            let end = theme::to_the_right(p, line.end, theme::mono(14.0), tone);
            let room = list - 68.0 - end.size().x - 12.0;
            let name = if person.id == me { words::YOU } else { person.name.as_str() };
            p.galley(pos2(ring.right() + 14.0, ring.center().y - 20.0), common::elided(p, name, theme::semibold(16.0), color::WOOL, room), color::WOOL);
            p.galley(pos2(ring.right() + 14.0, ring.center().y + 3.0), common::elided(p, &line.note, theme::body(text::SMALL), color::TEXT_2, room), color::TEXT_2);
            p.galley(pos2(card.right() - 28.0, ring.center().y - end.size().y / 2.0), end, tone);
        }
        if strip > 0.0 {
            let line = Rect::from_min_size(pos2(card.left(), card.bottom() - strip), vec2(wide, 1.0));
            ui.painter().rect_filled(line, CornerRadius::ZERO, edge);
            let row = Rect::from_min_max(line.min + vec2(28.0, 1.0), card.max - vec2(12.0, 0.0));
            let mut x = row.right();
            for (words, what) in quiet {
                let w = pill_width(ui, words, None, text::BUTTON);
                x -= w;
                if pill_at(ui, Rect::from_center_size(pos2(x + w / 2.0, row.center().y), vec2(w, 44.0)), &e.id, words, None, Pill::Quiet, text::BUTTON).clicked() {
                    act = Some(what);
                }
            }
            if on_its_way {
                let on = self.tonight.awake;
                let spot = Rect::from_center_size(pos2(row.left() + 28.0, row.center().y), vec2(56.0, 32.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(spot));
                if common::toggle(&mut child, on, words::AWAKE) {
                    act = Some(Act::Awake(!on));
                }
                ui.painter().text(pos2(spot.right() + 14.0, row.center().y - 20.0), Align2::LEFT_TOP, words::AWAKE, theme::semibold(text::BODY), color::WOOL);
                ui.painter().text(pos2(spot.right() + 14.0, row.center().y + 2.0), Align2::LEFT_TOP, words::AWAKE_NOTE, theme::body(text::SMALL), color::TEXT_2);
            }
        }
        match act {
            Some(Act::Yes) => self.answer_tonight(&e.id, true),
            Some(Act::No) => self.answer_tonight(&e.id, false),
            Some(Act::Pause(on)) => self.pause_copy(&e.id, on),
            Some(Act::Time) => self.set_tonight(&e.list, &e.entry),
            Some(Act::Open) => self.open_evening(&e.id),
            Some(Act::Give(on)) => self.give(&e.id, on),
            Some(Act::Awake(on)) => self.keep_awake(on),
            None => {}
        }
    }

    /// Closing the window while a film is on its way: it can go away without stopping it.
    /// Returns true while that is being asked.
    pub(crate) fn closing_question(&mut self, ctx: &egui::Context) -> bool {
        if ctx.input(|i| i.viewport().close_requested()) && !self.evening_ui.quit && self.film_on_its_way() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.evening_ui.closing = true;
        }
        if !self.evening_ui.closing {
            return false;
        }
        let gives = self.tonight.all.iter().any(|e| self.giving(e));
        let note = if gives { words::CLOSING_GIVER_NOTE } else { words::CLOSING_NOTE };
        let pressed = question(self, ctx, Beside::Icon(Icon::Moon, color::AMBER), (words::CLOSING, note), [words::CLOSE_WINDOW, words::QUIT]);
        self.evening_ui.closing = pressed.is_none();
        match pressed {
            Some(0) => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Some(1) => {
                self.evening_ui.quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
        self.evening_ui.closing
    }
}
