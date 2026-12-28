//! Small controls shared by the solid screens (home, lobby, settings, identity),
//! drawn with the design system's tokens.

use crate::ld::icons::{self, Icon};
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use lamma_core::lock;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType};

/// A line of text in one of the design system's faces.
pub fn label(ui: &mut Ui, words: impl Into<String>, font: egui::FontId, tint: Color32) -> Response {
    let words: String = words.into();
    let words = crate::ld::bidi::visual(&words).into_owned();
    ui.label(RichText::new(words).font(font).color(tint))
}

/// Body text that wraps and is cut short with "…" after `rows` lines.
pub fn clipped(ui: &mut Ui, words: &str, font: egui::FontId, tint: Color32, rows: usize) -> Response {
    let mut job = egui::text::LayoutJob::simple(crate::ld::bidi::visual(words).into_owned(), font, tint, ui.available_width());
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    ui.label(job)
}

/// The raised surface for cards on solid screens.
pub fn card() -> egui::Frame {
    egui::Frame::new().fill(color::NIGHT_2).stroke(Stroke::new(1.0_f32, color::LINE)).corner_radius(radius::PANEL).inner_margin(egui::Margin::same(24))
}

/// The ground of every solid screen.
pub fn ground() -> egui::Frame {
    egui::Frame::new().fill(color::NIGHT)
}

fn hover_of(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && response.enabled(), 0.12)
}

/// How a text button is filled.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// Smoke with a hairline: the everyday button.
    Plain,
    /// Soft amber with amber words: the main action on a card.
    Amber,
    /// Solid wool with ink words: confirm.
    Wool,
    /// Red words: erase.
    Danger,
}

/// A 44 pt text button, with an icon in front if given.
pub fn button(ui: &mut Ui, words: &str, icon: Option<Icon>, look: Look, enabled: bool) -> Response {
    let (fill, fg, stroke) = match look {
        Look::Plain => (color::NIGHT_2, color::WOOL, color::LINE),
        Look::Amber => (color::AMBER_SOFT, color::AMBER, color::AMBER.gamma_multiply(0.6)),
        Look::Wool => (color::WOOL, color::INK, color::WOOL),
        Look::Danger => (color::NIGHT_2, color::BAD, color::LINE),
    };
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::medium(text::BUTTON), fg);
    let icon_w = if icon.is_some() { 26.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + icon_w + 32.0, 44.0);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, words));
    let a = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(rect, radius::M, fill.gamma_multiply(a));
    painter.rect_stroke(rect, radius::M, Stroke::new(1.0_f32, stroke.gamma_multiply(a)), StrokeKind::Inside);
    let hover = hover_of(ui, &response);
    if hover > 0.0 {
        painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
    }
    let mut x = rect.left() + 16.0;
    if let Some(icon) = icon {
        icons::paint(painter, Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(18.0)), icon, fg.gamma_multiply(a));
        x += icon_w;
    }
    painter.galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, fg.gamma_multiply(a));
    theme::focus_ring(painter, rect, radius::M, &response);
    response
}

/// A button that is locked for now (see `lamma_core::lock`): dimmed like any disabled one, with
/// a lock and "Coming soon". It can be pressed, to say why.
pub fn locked_button(ui: &mut Ui, words: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::medium(text::BUTTON), color::WOOL);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 26.0 + 10.0 + soon(ui).size().x + 32.0, 44.0), Sense::hover());
    locked(ui, rect, words, words)
}

fn soon(ui: &Ui) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(lock::SOON.to_owned(), theme::body(text::SMALL), color::TEXT_2)
}

/// The inside of a locked button in the place given: the lock and its words at 45 %, and
/// "Coming soon" readable beside them. `of`: what it belongs to, where the same words can
/// stand on the page twice. A low one (under 44) is a pill, with everything a little smaller.
pub fn locked(ui: &Ui, rect: Rect, of: &str, words: &str) -> Response {
    let response = ui.interact(rect, ui.id().with(("locked", of)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, lock::name_of(words)));
    let low = rect.height() < 44.0;
    let (round, font, icon, gap) = if low { (radius::PILL, theme::semibold(13.0), 14.0, 6.0) } else { (radius::M, theme::medium(text::BUTTON), 16.0, 10.0) };
    let painter = ui.painter();
    painter.rect_filled(rect, round, color::SMOKE.gamma_multiply(0.45));
    painter.rect_filled(rect, round, color::WHITE_08.gamma_multiply(hover_of(ui, &response)));
    let dim = color::WOOL.gamma_multiply(0.45);
    let galley = painter.layout_no_wrap(words.to_owned(), font, dim);
    let soon = if low { painter.layout_no_wrap(lock::SOON.to_owned(), theme::body(12.0), color::TEXT_2) } else { soon(ui) };
    let mut x = rect.center().x - (icon + gap + galley.size().x + gap + soon.size().x) / 2.0;
    icons::paint(painter, Rect::from_center_size(Pos2::new(x + icon / 2.0, rect.center().y), Vec2::splat(icon)), Icon::Lock, dim);
    x += icon + gap;
    let after = x + galley.size().x + gap;
    painter.galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, dim);
    painter.galley(Pos2::new(after, rect.center().y - soon.size().y / 2.0), soon, color::TEXT_2);
    painter.rect_stroke(rect, round, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    theme::focus_ring(painter, rect, round, &response);
    response.on_hover_text(lock::WORDS)
}

/// A switch that is locked for now: off and dimmed, with a lock and "Coming soon". True when
/// it was pressed.
pub fn locked_toggle(ui: &mut Ui, name: &str) -> bool {
    let soon = soon(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(56.0 + 12.0 + soon.size().x + 24.0, 44.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, lock::name_of(name)));
    let painter = ui.painter();
    let track = Rect::from_min_size(Pos2::new(rect.right() - 56.0, rect.center().y - 16.0), Vec2::new(56.0, 32.0));
    painter.rect_filled(track, radius::PILL, color::SMOKE_2.gamma_multiply(0.45));
    painter.circle_filled(Pos2::new(track.left() + 16.0, track.center().y), 11.0, color::WOOL.gamma_multiply(0.45));
    let x = track.left() - 12.0 - soon.size().x;
    icons::paint(painter, Rect::from_center_size(Pos2::new(x - 14.0, rect.center().y), Vec2::splat(16.0)), Icon::Lock, color::TEXT_2);
    painter.galley(Pos2::new(x, rect.center().y - soon.size().y / 2.0), soon, color::TEXT_2);
    theme::focus_ring(painter, track, radius::PILL, &response);
    response.on_hover_text(lock::WORDS).clicked()
}

/// A 44 pt icon-only button on a solid screen.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
    let painter = ui.painter();
    painter.rect_filled(rect, radius::M, color::NIGHT_2);
    painter.rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    let hover = hover_of(ui, &response);
    if hover > 0.0 {
        painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
    }
    icons::paint(painter, Rect::from_center_size(rect.center(), Vec2::splat(20.0)), icon, color::WOOL);
    theme::focus_ring(painter, rect, radius::M, &response);
    response.on_hover_text(tip)
}

/// Pick one of a few: the chosen cell is wool. Returns the cell clicked.
pub fn segmented(ui: &mut Ui, labels: &[&str], chosen: Option<usize>) -> Option<usize> {
    let font = theme::medium(text::SMALL);
    let widths: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), color::WOOL).size().x + 30.0).collect();
    let cell = widths.iter().copied().fold(44.0, f32::max);
    let size = Vec2::new(cell * labels.len() as f32 + 8.0, 44.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, radius::M, color::NIGHT);
    ui.painter().rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    let mut clicked = None;
    for (i, words) in labels.iter().enumerate() {
        let cell_rect = Rect::from_min_size(rect.min + Vec2::new(4.0 + cell * i as f32, 4.0), Vec2::new(cell, 36.0));
        let response = ui.interact(cell_rect, ui.id().with(("segment", rect.min.x as i32, rect.min.y as i32, i)), Sense::click());
        let on = chosen == Some(i);
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, *words));
        if on {
            ui.painter().rect_filled(cell_rect, CornerRadius::same(10), color::WOOL);
        } else {
            let hover = hover_of(ui, &response);
            if hover > 0.0 {
                ui.painter().rect_filled(cell_rect, CornerRadius::same(10), color::WHITE_08.gamma_multiply(hover));
            }
        }
        ui.painter().text(cell_rect.center(), egui::Align2::CENTER_CENTER, *words, font.clone(), if on { color::INK } else { color::WOOL });
        theme::focus_ring(ui.painter(), cell_rect, CornerRadius::same(10), &response);
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// An on/off switch. Returns true when it was flipped.
pub fn toggle(ui: &mut Ui, on: bool, name: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(56.0, 32.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
    let t = ui.ctx().animate_bool_with_time(response.id.with("t"), on, 0.14);
    let track = Color32::from_rgb(
        (color::SMOKE_2.r() as f32 + (0x25 as f32 - color::SMOKE_2.r() as f32) * t) as u8,
        (color::SMOKE_2.g() as f32 + (0xB8 as f32 - color::SMOKE_2.g() as f32) * t) as u8,
        (color::SMOKE_2.b() as f32 + (0x9E as f32 - color::SMOKE_2.b() as f32) * t) as u8,
    );
    ui.painter().rect_filled(rect, radius::PILL, track);
    let x = rect.left() + 16.0 + t * (rect.width() - 32.0);
    ui.painter().circle_filled(Pos2::new(x, rect.center().y), 11.0, color::WOOL);
    theme::focus_ring(ui.painter(), rect, radius::PILL, &response);
    response.clicked()
}

/// A small fact about the film, in the data face.
pub fn chip(ui: &mut Ui, words: &str) {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::mono(text::SMALL), color::TEXT_2);
    let (rect, _) = ui.allocate_exact_size(galley.size() + Vec2::new(22.0, 12.0), Sense::hover());
    ui.painter().rect_filled(rect, radius::XS, color::WHITE_08);
    ui.painter().rect_stroke(rect, radius::XS, Stroke::new(1.0_f32, color::WHITE_16), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color::TEXT_2);
}

/// A dashed outline with round corners, for places a file can be dropped.
pub fn dashed(painter: &egui::Painter, rect: Rect, r: f32, stroke: Stroke) {
    let mut points = Vec::new();
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ];
    for (centre, from) in corners {
        for step in 0..=8 {
            let angle = (from + step as f32 * 90.0 / 8.0).to_radians();
            points.push(centre + r * Vec2::new(angle.cos(), angle.sin()));
        }
    }
    points.push(points[0]);
    painter.extend(egui::Shape::dashed_line(&points, stroke, 5.0, 4.0));
}

/// One setting: its name and what it does on the left, its control on the right.
pub fn setting_row(ui: &mut Ui, title: &str, note: &str, last: bool, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(64.0);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 330.0).max(220.0));
            ui.spacing_mut().item_spacing.y = 4.0;
            label(ui, title, theme::medium(16.0), color::WOOL);
            ui.add(egui::Label::new(RichText::new(note).font(theme::body(text::SMALL)).color(color::TEXT_2)).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
    if !last {
        ui.add_space(8.0);
        let line = ui.available_rect_before_wrap();
        ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, color::LINE));
        ui.add_space(12.0);
    }
}

/// Connection strength as four bars.
pub fn signal(painter: &egui::Painter, at: Pos2, ms: f32) {
    let lit = if ms < 80.0 { 4 } else if ms < 160.0 { 3 } else if ms < 320.0 { 2 } else { 1 };
    let tint = if lit >= 3 { color::TEAL } else { color::WARN };
    for i in 0..4 {
        let h = 4.0 + 3.3 * i as f32;
        let bar = Rect::from_min_max(Pos2::new(at.x + 4.5 * i as f32, at.y + 7.0 - h), Pos2::new(at.x + 4.5 * i as f32 + 3.0, at.y + 7.0));
        painter.rect_filled(bar, 1.0, if i < lit { tint } else { color::WHITE_16 });
    }
}

/// A scrolling page on the solid ground, with its content centred and no wider than `max`.
pub fn page(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let full = ui.available_width();
        let width = (full - 96.0).min(max);
        ui.add_space(28.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space((full - width) / 2.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                add(ui);
            });
        });
        ui.add_space(28.0);
    });
}

/// A 44 pt icon button that stays lit while what it opens is open.
pub fn toggle_icon_button(ui: &mut Ui, icon: Icon, on: bool, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, tip));
    let painter = ui.painter();
    let lit = ui.ctx().animate_bool_with_time(response.id.with("on"), on, 0.14);
    painter.rect_filled(rect, radius::M, color::NIGHT_2.lerp_to_gamma(color::WOOL, lit));
    painter.rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    let hover = hover_of(ui, &response);
    if hover > 0.0 {
        painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
    }
    icons::paint(painter, Rect::from_center_size(rect.center(), Vec2::splat(20.0)), icon, color::WOOL.lerp_to_gamma(color::INK, lit));
    theme::focus_ring(painter, rect, radius::M, &response);
    response.on_hover_text(tip)
}

/// The switch between the chat beside the film and over it. Shows the layout it switches to.
pub fn layout_button(ui: &mut Ui, to_over: bool, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
    let painter = ui.painter();
    painter.rect_filled(rect, radius::M, color::NIGHT_2);
    painter.rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    let hover = hover_of(ui, &response);
    if hover > 0.0 {
        painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
    }
    // A screen with the chat in it: floating inside it, or a column at its side.
    let screen = Rect::from_center_size(rect.center(), Vec2::new(22.0, 16.0));
    let line = Stroke::new(1.6_f32, color::WOOL);
    painter.rect_stroke(screen, CornerRadius::same(3), line, StrokeKind::Middle);
    if to_over {
        painter.rect_filled(Rect::from_min_max(Pos2::new(screen.right() - 9.0, screen.top() + 3.0), Pos2::new(screen.right() - 3.0, screen.bottom() - 3.0)), CornerRadius::same(1), color::WOOL);
    } else {
        painter.vline(screen.right() - 7.0, screen.y_range(), line);
        painter.rect_filled(Rect::from_min_max(Pos2::new(screen.right() - 7.0, screen.top()), screen.right_bottom()), CornerRadius::ZERO, color::WOOL.gamma_multiply(0.5));
    }
    theme::focus_ring(painter, rect, radius::M, &response);
    response.on_hover_text(tip)
}

/// A green fill that slides across a control after it copied something, with "Copied".
/// `since` is when it was pressed; nothing is drawn after two seconds.
pub fn copied_slide(painter: &egui::Painter, rect: Rect, corner: CornerRadius, since: Option<std::time::Instant>, words: &str) -> f32 {
    let Some(since) = since else { return 0.0 };
    let age = since.elapsed().as_secs_f32();
    if age > 2.2 {
        return 0.0;
    }
    let grow = crate::ld::motion::ease_out_cubic(age / 0.28);
    let fade = 1.0 - ((age - 1.9) / 0.3).clamp(0.0, 1.0);
    let green = Color32::from_rgb(0x1F, 0x9D, 0x68);
    painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width() * grow, rect.height())), corner, green.gamma_multiply(fade));
    let check = painter.layout_no_wrap(words.to_owned(), theme::medium(text::BUTTON), color::WOOL);
    let total = 20.0 + 6.0 + check.size().x;
    let start = Pos2::new(rect.center().x - total / 2.0, rect.center().y);
    let show = fade * ((age - 0.2) / 0.18).clamp(0.0, 1.0);
    icons::paint(painter, Rect::from_center_size(start + Vec2::new(10.0, 0.0), Vec2::splat(18.0)), Icon::Check, color::WOOL.gamma_multiply(show));
    painter.galley(start + Vec2::new(26.0, -check.size().y / 2.0), check, color::WOOL.gamma_multiply(show));
    painter.ctx().request_repaint();
    fade
}

/// How much a control's own words should give way to its "Copied" slide (1 = fully).
pub fn copied_amount(since: Option<std::time::Instant>) -> f32 {
    let Some(since) = since else { return 0.0 };
    let age = since.elapsed().as_secs_f32();
    ((age / 0.16).clamp(0.0, 1.0)) * (1.0 - ((age - 1.9) / 0.3).clamp(0.0, 1.0))
}

/// A small crown on top of an avatar: this person started the room.
pub fn crown(painter: &egui::Painter, avatar: Rect, alpha: f32) {
    let half = avatar.width() * 0.2;
    let centre = avatar.center_top() + Vec2::new(-avatar.width() * 0.2, avatar.width() * 0.04);
    let (sin, cos) = (-0.38_f32).sin_cos();
    let at = |x: f32, y: f32, grow: f32| centre + Vec2::new(x * cos - y * sin, x * sin + y * cos) * half * grow;
    let pieces: [&[(f32, f32)]; 4] = [
        &[(-1.0, 0.1), (1.0, 0.1), (1.0, 0.6), (-1.0, 0.6)],
        &[(-1.0, 0.12), (-1.0, -0.55), (-0.38, 0.12)],
        &[(-0.6, 0.12), (0.0, -0.85), (0.6, 0.12)],
        &[(0.38, 0.12), (1.0, -0.55), (1.0, 0.12)],
    ];
    // A dark rim first, so the crown reads on any character.
    for rim in [true, false] {
        for piece in pieces {
            let points: Vec<egui::Pos2> = piece.iter().map(|(x, y)| at(*x, *y, 1.0)).collect();
            let (fill, stroke) = if rim { (color::NIGHT.gamma_multiply(alpha), Stroke::new(3.0_f32, color::NIGHT.gamma_multiply(alpha))) } else { (color::AMBER.gamma_multiply(alpha), Stroke::NONE) };
            painter.add(egui::Shape::convex_polygon(points, fill, stroke));
        }
    }
    for (x, y) in [(-1.0, -0.55), (0.0, -0.85), (1.0, -0.55)] {
        painter.circle_filled(at(x, y, 1.0), half * 0.16, color::WOOL.gamma_multiply(alpha));
    }
}

/// The settings button with the same life as the name tag: it warms up, glows and its icon pops.
pub fn settings_button(ui: &mut Ui, reduced: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Settings"));
    let on = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered() || response.has_focus(), if reduced { 0.08 } else { 0.22 });
    let press = ui.ctx().animate_bool_with_time(response.id.with("press"), response.is_pointer_button_down_on(), 0.08);
    let shown = rect.shrink(1.2 * press);
    let painter = ui.painter();
    painter.rect_filled(shown.expand(3.0 * on), CornerRadius::same(radius::M.nw + 3), color::AMBER.gamma_multiply(0.06 * on));
    painter.rect_filled(shown, radius::M, color::NIGHT_2.lerp_to_gamma(color::SMOKE, 0.7 * on));
    painter.rect_stroke(shown, radius::M, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER.gamma_multiply(0.55), on)), StrokeKind::Inside);
    let pop = if reduced { 0.0 } else { crate::ld::motion::ease_out_back(on) };
    painter.circle_filled(shown.center(), 13.0 + 2.0 * on, color::AMBER.gamma_multiply(0.16 * on));
    icons::paint(painter, Rect::from_center_size(shown.center() - Vec2::new(0.0, 1.0 * pop), Vec2::splat(20.0 * (1.0 + 0.14 * pop))), Icon::Settings, color::TEXT_2.lerp_to_gamma(color::AMBER, on));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::focus_ring(ui.painter(), rect, radius::M, &response);
    response.on_hover_text("Settings")
}

/// "Leave room": under the pointer it turns red and its arrow walks out of the door.
pub fn leave_button(ui: &mut Ui, reduced: bool) -> egui::Response {
    let words = ui.painter().layout_no_wrap("Leave room".to_owned(), theme::medium(text::BUTTON), color::WOOL);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(words.size().x + 62.0, 44.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Leave room"));
    let on = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered() || response.has_focus(), if reduced { 0.08 } else { 0.2 });
    let press = ui.ctx().animate_bool_with_time(response.id.with("press"), response.is_pointer_button_down_on(), 0.08);
    let shown = rect.shrink(1.2 * press);
    let painter = ui.painter();
    painter.rect_filled(shown.expand(3.0 * on), CornerRadius::same(radius::M.nw + 3), color::BAD.gamma_multiply(0.07 * on));
    painter.rect_filled(shown, radius::M, color::NIGHT_2.lerp_to_gamma(Color32::from_rgb(64, 24, 30), on));
    painter.rect_stroke(shown, radius::M, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::BAD.gamma_multiply(0.8), on)), StrokeKind::Inside);
    let ink = color::WOOL.lerp_to_gamma(Color32::from_rgb(255, 170, 172), on);
    // The door stays; the arrow steps out of it, to the left.
    let c = egui::pos2(shown.left() + 26.0, shown.center().y);
    let stroke = Stroke::new(1.8_f32, ink);
    painter.line(vec![c + Vec2::new(3.0, -8.0), c + Vec2::new(8.5, -8.0), c + Vec2::new(8.5, 8.0), c + Vec2::new(3.0, 8.0)], stroke);
    let walk = if reduced { 0.0 } else { 3.5 * on };
    let tip = c + Vec2::new(-8.0 - walk, 0.0);
    painter.line_segment([c + Vec2::new(3.5 - walk * 0.4, 0.0), tip], stroke);
    painter.line(vec![tip + Vec2::new(4.0, -4.0), tip, tip + Vec2::new(4.0, 4.0)], stroke);
    painter.galley(egui::pos2(shown.left() + 46.0, shown.center().y - words.size().y / 2.0), words, ink);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::focus_ring(ui.painter(), rect, radius::M, &response);
    response
}

/// A dashed ring: an empty seat.
pub fn dashed_circle(painter: &egui::Painter, centre: Pos2, r: f32, stroke: Stroke) {
    let dashes = ((r * std::f32::consts::TAU) / 11.0).round().max(8.0) as usize;
    for i in 0..dashes {
        let a0 = i as f32 / dashes as f32 * std::f32::consts::TAU;
        let a1 = a0 + std::f32::consts::TAU / dashes as f32 * 0.55;
        let points: Vec<Pos2> = (0..=4).map(|k| { let a = a0 + (a1 - a0) * k as f32 / 4.0; centre + Vec2::new(a.cos(), a.sin()) * r }).collect();
        painter.add(egui::Shape::line(points, stroke));
    }
}

/// One line of text that ends in "…" when it is wider than `max_width`.
pub fn elided(painter: &egui::Painter, words: &str, font: egui::FontId, tone: Color32, max_width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(crate::ld::bidi::visual(words).into_owned(), font, tone);
    job.wrap = egui::text::TextWrapping { max_width: max_width.max(20.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// A placeholder that breathes while what belongs there is on its way: a soft band of light
/// crossing a quiet shape, every 1.4 seconds.
pub fn shimmer(painter: &egui::Painter, rect: Rect, corner: impl Into<CornerRadius>, seconds: f32, reduced: bool) {
    let corner = corner.into();
    painter.rect_filled(rect, corner, color::WHITE_08);
    if reduced {
        return;
    }
    let t = (seconds / 1.4).fract();
    let width = rect.width().max(120.0);
    let x = rect.left() - width * 0.6 + t * width * 2.2;
    let light = Color32::from_white_alpha(22);
    let mut mesh = egui::Mesh::default();
    for (dx, tone) in [(-width * 0.3, Color32::TRANSPARENT), (0.0, light), (width * 0.3, Color32::TRANSPARENT)] {
        mesh.colored_vertex(Pos2::new(x + dx, rect.top()), tone);
        mesh.colored_vertex(Pos2::new(x + dx, rect.bottom()), tone);
    }
    for i in [0u32, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    painter.with_clip_rect(rect.intersect(painter.clip_rect())).add(mesh);
    painter.ctx().request_repaint();
}

/// Films arriving from friends, on a timeline: each fetcher's colour fills the rail like a
/// liquid up to how much has arrived, with a bright rounded head and a slow sheen moving
/// through it. The most-arrived is drawn first, so everyone's level shows.
pub fn fetch_fills(painter: &egui::Painter, x0: f32, x1: f32, cy: f32, thick: f32, fills: &[(lamma_design::identity::Identity, f32)], seconds: f32, alpha: f32, reduced: bool) {
    let r = thick / 2.0;
    for (identity, part) in fills {
        let tint = identity.badge.color();
        let end = x0 + (x1 - x0) * part.clamp(0.0, 1.0);
        if end <= x0 + 0.5 {
            continue;
        }
        let pill = Rect::from_min_max(Pos2::new(x0, cy - r), Pos2::new(end.max(x0 + thick), cy + r));
        painter.rect_filled(pill, r, tint.gamma_multiply(0.55 * alpha));
        // The sheen: a lighter band drifting toward the head, as if it were pouring in.
        if !reduced {
            let span = (end - x0).max(1.0);
            let at = x0 + (seconds * 90.0) % (span + 60.0) - 30.0;
            let band = Rect::from_min_max(Pos2::new((at - 24.0).max(x0), cy - r), Pos2::new((at + 24.0).min(end), cy + r));
            if band.width() > 0.0 {
                painter.rect_filled(band, r, Color32::from_white_alpha((40.0 * alpha) as u8));
            }
        }
        // The head: a fuller, rounded cap with a soft glow, where the film has arrived to.
        painter.circle_filled(Pos2::new(end, cy), r + 3.0, tint.gamma_multiply(0.25 * alpha));
        painter.circle_filled(Pos2::new(end, cy), r + 1.0, tint.gamma_multiply(alpha));
    }
}
