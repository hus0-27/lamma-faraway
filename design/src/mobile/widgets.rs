//! Phone controls in the Lamma style. Every one is at least 48 pt where it is tapped, has
//! pressed and focus states and an accessible name.

use super::tokens::{BUTTON_H, BUTTON_H_2, SEAT_AVATAR, SEAT_RING, TOUCH, text};
use crate::avatar::{AvatarKit, Source};
use crate::glass::{self, Backdrop, GlassKind};
use crate::icons::{self, Icon};
use crate::identity::Identity;
use crate::motion::{Motion, ease_out_back, ease_out_cubic};
use crate::theme;
use crate::tokens::{color, radius};
use egui::{
    Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType,
    pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Amber fill: Start a room, I'm ready, Join room, Play now.
    Primary,
    /// Smoke fill: Join with a code, Change.
    Secondary,
    /// Teal outline: Sync.
    Sync,
    /// Smoke fill, red words: Leave.
    Danger,
    /// Only this edge around it: Open the room now.
    Outline(Color32),
}

/// Full-width (or `width`) pill button with an optional leading icon.
pub fn button(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    kind: Kind,
    width: Option<f32>,
    enabled: bool,
) -> Response {
    let h = if kind == Kind::Primary {
        BUTTON_H
    } else {
        BUTTON_H_2
    };
    button_sized(ui, label, icon, kind, width, h, enabled)
}

/// [`button`] with its own height, where a screen asks for one (Home's Start a room is 50).
pub fn button_sized(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    kind: Kind,
    width: Option<f32>,
    h: f32,
    enabled: bool,
) -> Response {
    let w = width.unwrap_or_else(|| ui.available_width());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let press =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
    let r = rect.shrink(press * 1.5);
    let a = if enabled { 1.0 } else { 0.45 };
    let (fill, fg, stroke) = match kind {
        Kind::Primary => (color::AMBER, color::INK, Stroke::NONE),
        Kind::Secondary => (color::SMOKE, color::WOOL, Stroke::NONE),
        Kind::Danger => (color::SMOKE, color::BAD, Stroke::NONE),
        Kind::Outline(edge) => (Color32::TRANSPARENT, color::WOOL, Stroke::new(1.0_f32, edge)),
        Kind::Sync => (
            crate::tokens::rgba(0x2E, 0xE6, 0xC5, 36),
            color::TEAL,
            Stroke::new(1.0_f32, crate::tokens::rgba(0x2E, 0xE6, 0xC5, 153)),
        ),
    };
    let p = ui.painter();
    p.rect_filled(r, radius::PILL, fill.gamma_multiply(a));
    if stroke.width > 0.0 {
        p.rect_stroke(r, radius::PILL, stroke, egui::StrokeKind::Inside);
    }
    if press > 0.0 {
        p.rect_filled(
            r,
            radius::PILL,
            Color32::from_black_alpha((30.0 * press) as u8),
        );
    }
    let font = match kind {
        Kind::Primary => theme::semibold(text::BODY),
        Kind::Secondary | Kind::Danger | Kind::Outline(_) => theme::medium(text::SMALL + 1.0),
        Kind::Sync => theme::semibold(text::SMALL + 1.0),
    };
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font, fg));
    let iw = if icon.is_some() { 21.0 + 8.0 } else { 0.0 };
    let x = r.center().x - (galley.size().x + iw) / 2.0;
    if let Some(i) = icon {
        icons::paint(
            p,
            Rect::from_center_size(pos2(x + 10.5, r.center().y), Vec2::splat(21.0)),
            i,
            fg.gamma_multiply(a),
        );
    }
    p.galley(
        pos2(x + iw, r.center().y - galley.size().y / 2.0),
        galley,
        fg.gamma_multiply(a),
    );
    theme::focus_ring(p, r, radius::PILL, &resp);
    resp
}

/// A button that is locked for now: dimmed like a disabled one, with a lock and `note`
/// ("Coming soon") beside its words. It can be pressed, so that it can say why.
pub fn locked_button(ui: &mut Ui, label: &str, note: &str, h: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{label}, {}", note.to_lowercase())));
    let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
    let r = rect.shrink(press * 1.5);
    let p = ui.painter();
    p.rect_filled(r, radius::PILL, color::SMOKE.gamma_multiply(0.45 + 0.35 * press));
    let dim = color::WOOL.gamma_multiply(0.45);
    let words = p.layout_no_wrap(label.to_owned(), theme::semibold(text::SMALL + 1.0), dim);
    let note = p.layout_no_wrap(note.to_owned(), theme::body(text::SMALL), color::TEXT_2);
    let (icon, gap) = (18.0, 8.0);
    let mut x = r.center().x - (icon + gap + words.size().x + gap + note.size().x) / 2.0;
    icons::paint(p, Rect::from_center_size(pos2(x + icon / 2.0, r.center().y), Vec2::splat(icon)), Icon::Lock, dim);
    x += icon + gap;
    let after = x + words.size().x + gap;
    p.galley(pos2(x, r.center().y - words.size().y / 2.0), words, dim);
    p.galley(pos2(after, r.center().y - note.size().y / 2.0), note, color::TEXT_2);
    theme::focus_ring(p, r, radius::PILL, &resp);
    resp
}

/// A switch that is locked for now: off and dimmed, with a lock on its knob. `note` ("Coming
/// soon") is for screen readers; the row says it too.
pub fn locked_switch(ui: &mut Ui, label: &str, note: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(56.0, TOUCH), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{label}, {}", note.to_lowercase())));
    let p = ui.painter();
    let track = Rect::from_center_size(rect.center(), vec2(52.0, 32.0));
    p.rect_filled(track, 16.0, color::LINE.gamma_multiply(0.45));
    let knob = pos2(track.left() + 16.0, track.center().y);
    p.circle_filled(knob, 12.0, color::TEXT_3.gamma_multiply(0.45));
    icons::paint(p, Rect::from_center_size(knob, Vec2::splat(15.0)), Icon::Lock, color::WOOL);
    theme::focus_ring(p, track, radius::PILL, &resp);
    resp
}

/// A small pill inside a field or a card (Paste, Change). `rect` is what shows; it is tapped
/// over at least 48 pt.
pub fn pill(ui: &Ui, rect: Rect, label: &str, icon: Option<Icon>) -> Response {
    let hit = Rect::from_center_size(rect.center(), rect.size().max(Vec2::splat(TOUCH)));
    let resp = ui.interact(hit, ui.id().with(("pill", label)), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let press =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
    let r = rect.shrink(press * 1.5);
    let p = ui.painter();
    p.rect_filled(
        r,
        radius::PILL,
        color::SMOKE.lerp_to_gamma(color::SMOKE_2, press),
    );
    let words = p.layout_no_wrap(label.to_owned(), theme::medium(text::SMALL), color::WOOL);
    let iw = if icon.is_some() { 22.0 } else { 0.0 };
    let x = r.center().x - (words.size().x + iw) / 2.0;
    if let Some(icon) = icon {
        let at = Rect::from_center_size(pos2(x + 7.5, r.center().y), Vec2::splat(15.0));
        icons::paint(p, at, icon, color::WOOL);
    }
    p.galley(
        pos2(x + iw, r.center().y - words.size().y / 2.0),
        words,
        color::WOOL,
    );
    theme::focus_ring(p, r, radius::PILL, &resp);
    resp
}

/// Round icon button (48 pt), solid or glass.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    fill: Option<Color32>,
    backdrop: Option<Backdrop>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(TOUCH), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, icon.label()));
    let p = ui.painter();
    match (fill, backdrop) {
        (Some(c), _) => {
            p.circle_filled(rect.center(), TOUCH / 2.0, c);
        }
        (None, Some(b)) => glass::paint(p, rect, radius::PILL, GlassKind::Control, b),
        _ => {}
    }
    let fg = if fill == Some(color::AMBER) || fill == Some(color::ROSE) {
        color::INK
    } else {
        color::WOOL
    };
    icons::paint(
        p,
        Rect::from_center_size(rect.center(), Vec2::splat(22.0)),
        icon,
        fg,
    );
    theme::focus_ring(p, rect, radius::PILL, &resp);
    resp
}

/// Library filter chips. Nothing selected = everything shows; tap a kind to filter, tap it
/// again to clear. Returns the new selection.
pub fn filter_chips(ui: &mut Ui, labels: &[&str], selected: Option<usize>) -> Option<usize> {
    let mut out = selected;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, l) in labels.iter().enumerate() {
            let on = selected == Some(i);
            let font = theme::medium(text::SMALL);
            let (fill, fg) = if on {
                (color::WOOL, color::INK)
            } else {
                (color::SMOKE, color::TEXT_2)
            };
            let words = crate::bidi::visual(l).into_owned();
            let galley = ui.fonts(|f| f.layout_no_wrap(words, font, fg));
            let (rect, resp) =
                ui.allocate_exact_size(vec2(galley.size().x + 32.0, TOUCH), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, *l));
            let chip = Rect::from_center_size(rect.center(), vec2(rect.width(), 40.0));
            ui.painter().rect_filled(chip, radius::PILL, fill);
            ui.painter()
                .galley(chip.center() - galley.size() / 2.0, galley, fg);
            theme::focus_ring(ui.painter(), chip, radius::PILL, &resp);
            if resp.clicked() {
                out = if on { None } else { Some(i) };
            }
        }
    });
    out
}

/// A 2–3 way choice (drift 1/2/3 s, countdown 3/5/Off, reduce motion System/On/Off).
pub fn segmented(ui: &mut Ui, options: &[&str], selected: &mut usize) -> Response {
    let font = theme::medium(text::SMALL - 1.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|o| {
            ui.fonts(|f| {
                f.layout_no_wrap((*o).to_owned(), font.clone(), color::WOOL)
                    .size()
                    .x
            }) + 22.0
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(total, TOUCH), Sense::hover());
    let track = Rect::from_center_size(rect.center(), vec2(total, 36.0));
    ui.painter().rect_filled(track, 14.0, color::NIGHT);
    let mut x = track.left() + 3.0;
    for (i, (o, w)) in options.iter().zip(&widths).enumerate() {
        let seg = Rect::from_min_size(pos2(x, track.top() + 3.0), vec2(*w, 30.0));
        let hit = Rect::from_center_size(seg.center(), vec2(*w, TOUCH));
        let r = ui.interact(hit, resp.id.with(i), Sense::click());
        let on = *selected == i;
        r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, *o));
        if on {
            ui.painter().rect_filled(seg, 11.0, color::LINE);
        }
        ui.painter().text(
            seg.center(),
            egui::Align2::CENTER_CENTER,
            *o,
            font.clone(),
            if on { color::WOOL } else { color::TEXT_3 },
        );
        theme::focus_ring(ui.painter(), seg, egui::CornerRadius::same(11), &r);
        if r.clicked() && !on {
            *selected = i;
            resp.mark_changed();
        }
        x += w;
    }
    resp
}

/// On/off switch (52 × 32, amber when on).
pub fn switch(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(56.0, TOUCH), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.16);
    let track = Rect::from_center_size(rect.center(), vec2(52.0, 32.0));
    ui.painter()
        .rect_filled(track, 16.0, color::LINE.lerp_to_gamma(color::AMBER, t));
    let knob = pos2(track.left() + 16.0 + t * 20.0, track.center().y);
    ui.painter()
        .circle_filled(knob, 12.0, color::TEXT_3.lerp_to_gamma(color::INK, t));
    theme::focus_ring(ui.painter(), track, radius::PILL, &resp);
    resp
}

/// A settings row: label on the left, whatever `trailing` lays out on the right. 56 pt tall.
pub fn row(ui: &mut Ui, label: &str, trailing: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 56.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(label)
                    .font(theme::body(text::BODY - 1.0))
                    .color(color::WOOL),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                trailing(ui);
            });
        },
    );
}

/// The room creator's crown: amber, tilted, sitting on the top-left of an avatar of `side`.
pub fn paint_crown(p: &Painter, avatar: Rect) {
    let s = (avatar.width() * 0.42).clamp(12.0, 26.0);
    let c = avatar.left_top() + vec2(s * 0.25, s * 0.05);
    let ang = -18f32.to_radians();
    let rot = |x: f32, y: f32| {
        let (x, y) = ((x - 12.0) * s / 24.0, (y - 12.0) * s / 24.0);
        let (sn, cs) = ang.sin_cos();
        c + vec2(x * cs - y * sn, x * sn + y * cs)
    };
    let outline = Stroke::new((s / 16.0).max(1.0), color::INK);
    // Band, then three points (each convex, so they fill cleanly).
    let band = vec![
        rot(3.0, 17.5),
        rot(21.0, 17.5),
        rot(21.0, 21.0),
        rot(3.0, 21.0),
    ];
    for tri in [
        [(3.0, 17.6), (4.6, 8.0), (9.4, 17.6)],
        [(8.0, 17.6), (12.0, 5.0), (16.0, 17.6)],
        [(14.6, 17.6), (19.4, 8.0), (21.0, 17.6)],
    ] {
        p.add(Shape::convex_polygon(
            tri.iter().map(|&(x, y)| rot(x, y)).collect(),
            color::AMBER,
            outline,
        ));
    }
    p.add(Shape::convex_polygon(band, color::AMBER, outline));
}

/// Someone in the lobby.
pub struct Seat<'a> {
    pub id: &'a Identity,
    pub name: &'a str,
    pub state: &'a str,
    pub tone: Color32,
    pub ready: bool,
    /// Made the room: wears the crown.
    pub creator: bool,
    /// Dropped, but has not left: greyed, with the bad-network sign.
    pub trouble: bool,
    /// Seconds since they came in; the face pops into its place.
    pub age: f32,
    /// Tapping it does something (your own seat).
    pub tap: bool,
}

/// A lobby seat around `centre`, the middle of its ring: face, ring (it fills in teal as they
/// get ready), name and state, in `width`.
pub fn seat(ui: &Ui, avatars: &mut AvatarKit, motion: &Motion, centre: Pos2, width: f32, seat: &Seat) -> Response {
    let hit = Rect::from_min_max(centre - vec2(width / 2.0, SEAT_RING / 2.0), centre + vec2(width / 2.0, 76.0));
    let resp = ui.interact(hit, ui.id().with(("seat", seat.name, hit.left() as i32)), if seat.tap { Sense::click() } else { Sense::hover() });
    let label = format!("{}, {}{}", seat.name, seat.state, if seat.creator { ", made the room" } else { "" });
    let kind = if seat.tap { WidgetType::Button } else { WidgetType::Label };
    resp.widget_info(|| WidgetInfo::labeled(kind, true, &label));
    let pop = if motion.reduced { 1.0 } else { ease_out_back((seat.age / 0.4).clamp(0.0, 1.0)) };
    let lit = ui.ctx().animate_bool_with_time(resp.id.with("ready"), seat.ready, if motion.reduced { 0.0 } else { 0.25 });
    if seat.age < 0.4 {
        ui.ctx().request_repaint();
    }
    let p = ui.painter();
    let press = if seat.tap && resp.is_pointer_button_down_on() { 0.96 } else { 1.0 };
    let r = SEAT_RING / 2.0 * press - 1.0;
    p.circle_stroke(centre, r, Stroke::new(2.0_f32, color::LINE));
    if lit >= 1.0 {
        p.circle_stroke(centre, r, Stroke::new(2.0_f32, color::TEAL));
    } else if lit > 0.0 {
        let arc = (0..=48).map(|i| centre + r * Vec2::angled(std::f32::consts::TAU * (lit * i as f32 / 48.0 - 0.25)));
        p.add(Shape::line(arc.collect(), Stroke::new(2.0_f32, color::TEAL)));
    }
    let face = Rect::from_center_size(centre, Vec2::splat(SEAT_AVATAR * press * (0.4 + 0.6 * pop)));
    let tint = if seat.trouble { Color32::from_gray(110) } else { Color32::WHITE };
    avatars.paint(p, face, seat.id.character, seat.id.face, Some(seat.id.badge), Source::Auto, tint);
    if seat.trouble {
        icons::bad_network(p, face.right_bottom() - Vec2::splat(5.0), 8.0, 1.0);
    }
    if seat.creator {
        paint_crown(p, Rect::from_center_size(centre, Vec2::splat(SEAT_RING)));
    }
    let line = |words: &str, font, tone, y: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(crate::bidi::visual(words).into_owned(), font, tone);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width - 4.0);
        let galley = p.layout_job(job);
        p.galley(centre + vec2(-galley.size().x / 2.0, y - galley.size().y / 2.0), galley, tone);
    };
    line(seat.name, theme::medium(text::SMALL - 1.0), color::WOOL, 44.5);
    line(seat.state, theme::body(text::CAPTION - 1.0), seat.tone, 67.0);
    theme::focus_ring(p, hit, radius::M, &resp);
    resp
}

/// The empty seat beside them: a dashed ring with a plus.
pub fn empty_seat(ui: &Ui, centre: Pos2, width: f32, words: &str) -> Response {
    let hit = Rect::from_min_max(centre - vec2(width / 2.0, SEAT_RING / 2.0), centre + vec2(width / 2.0, 76.0));
    let resp = ui.interact(hit, ui.id().with("empty-seat"), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, words));
    let p = ui.painter();
    let r = SEAT_RING / 2.0 - 1.0;
    let tone = if resp.is_pointer_button_down_on() { color::WOOL } else { color::TEXT_3 };
    let ring: Vec<Pos2> = (0..=72).map(|i| centre + r * Vec2::angled(std::f32::consts::TAU * i as f32 / 72.0)).collect();
    p.extend(Shape::dashed_line(&ring, Stroke::new(1.5_f32, tone), 5.0, 5.0));
    icons::paint(p, Rect::from_center_size(centre, Vec2::splat(20.0)), Icon::Plus, color::WOOL);
    p.text(centre + vec2(0.0, 44.5), egui::Align2::CENTER_CENTER, words, theme::medium(text::SMALL - 1.0), color::TEXT_2);
    theme::focus_ring(p, hit, radius::M, &resp);
    resp
}

/// White this thin. (`Color32::from_white_alpha` makes it far brighter than a design says.)
const fn veil(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

/// A pill over a picture (Leave, the room's code): dark glass, 40 high, at least 48 to tap.
pub fn over_picture(ui: &Ui, rect: Rect, name: &str) -> Response {
    let hit = Rect::from_center_size(rect.center(), rect.size().max(Vec2::splat(TOUCH)));
    let resp = ui.interact(hit, ui.id().with(("over", name)), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    let p = ui.painter();
    let fill = if resp.is_pointer_button_down_on() { 190 } else { 128 };
    p.rect_filled(rect, radius::PILL, Color32::from_rgba_unmultiplied(11, 8, 21, fill));
    p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, veil(33)), egui::StrokeKind::Inside);
    theme::focus_ring(p, rect, radius::PILL, &resp);
    resp
}

/// Facts in a row of small pills, as many as fit in `width`.
pub fn facts(p: &Painter, at: Pos2, width: f32, words: &[String]) {
    let mut x = at.x;
    for fact in words {
        let galley = p.layout_no_wrap(fact.clone(), theme::medium(text::SMALL - 1.0), color::WOOL);
        let rect = Rect::from_min_size(pos2(x, at.y), vec2(galley.size().x + 25.0, 30.0));
        if rect.right() > at.x + width {
            break;
        }
        p.rect_filled(rect, radius::PILL, veil(25));
        p.galley(rect.center() - galley.size() / 2.0, galley, color::WOOL);
        x = rect.right() + 6.0;
    }
}

/// Titles and headings: semibold, set a touch tighter than running text, as in the guides.
/// `at` is the top left. Returns what it covered.
pub fn heading(p: &Painter, at: Pos2, words: &str, size: f32, color: Color32) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat {
        font_id: theme::semibold(size),
        extra_letter_spacing: -0.01 * size,
        color,
        line_height: Some(size * 1.25),
        ..Default::default()
    };
    job.append(&crate::bidi::visual(words), 0.0, format);
    let galley = p.layout_job(job);
    let covered = Rect::from_min_size(at, galley.size());
    p.galley(at, galley, color);
    covered
}

/// Faces overlapping in a row (room strip, history cards). The first can wear the crown.
pub fn faces(
    p: &Painter,
    avatars: &mut AvatarKit,
    at: Pos2,
    side: f32,
    ids: &[Identity],
    creator: Option<usize>,
) -> Rect {
    let step = side - side * 0.28;
    for (i, id) in ids.iter().enumerate() {
        let r = Rect::from_min_size(at + vec2(i as f32 * step, 0.0), Vec2::splat(side));
        avatars.paint_identity(p, r, id);
        if creator == Some(i) {
            paint_crown(p, r);
        }
    }
    Rect::from_min_size(
        at,
        vec2(step * ids.len().saturating_sub(1) as f32 + side, side),
    )
}

/// Double-tap feedback: a soft circle on that side with "10 s" / "30 s".
pub fn seek_ripple(p: &Painter, zone: Rect, total: f64, age: f32, motion: &Motion) {
    let t = (age / 0.6).clamp(0.0, 1.0);
    let alpha = 1.0 - t;
    let r = zone.height().min(zone.width())
        * 0.42
        * if motion.reduced {
            1.0
        } else {
            0.8 + 0.4 * ease_out_cubic(t)
        };
    p.circle_filled(
        zone.center(),
        r,
        Color32::from_white_alpha((46.0 * alpha) as u8),
    );
    let icon = if total < 0.0 {
        Icon::Back10
    } else {
        Icon::Forward10
    };
    icons::paint(
        p,
        Rect::from_center_size(zone.center() - vec2(0.0, 12.0), Vec2::splat(30.0)),
        icon,
        color::WOOL,
    );
    p.text(
        zone.center() + vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        format!("{} s", total.abs() as i64),
        theme::semibold(text::SMALL),
        color::WOOL,
    );
}
