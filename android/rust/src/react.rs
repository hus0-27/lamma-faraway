//! Reactions over the film: the tray of twelve, holding the film to slide to one, pinning one
//! to this second, and the faces that rise.

use crate::app::App;
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::net::Sticker;
use lamma_design::avatar::Source;
use lamma_design::glass::{self, Backdrop, GlassKind};
use lamma_design::mobile::tokens::{gesture::SLOP, text};
use lamma_design::motion::{ease_out_back, ease_out_cubic};
use lamma_design::tokens::{color, radius};
use lamma_design::{bidi, theme};
use std::time::Instant;

/// Held this long, a reaction in the tray is pinned to this second of the film.
const PIN: f32 = 0.6;

/// A finger resting on the film, with the tray open around it.
pub struct Hold {
    from: Pos2,
    at: Pos2,
    /// Resting where it landed chooses nothing: it has to slide to a reaction.
    moved: bool,
    tray: Rect,
    /// Let go: whatever is under the finger is sent.
    pub over: bool,
}

impl Hold {
    pub fn new(at: Pos2, screen: Rect) -> Self {
        let size = vec2(348.0_f32.min(screen.width() - 20.0), 130.0);
        let room = screen.shrink2(vec2(10.0, 30.0));
        // Above the finger, or below it where there is no room above.
        let top = if at.y - 24.0 - size.y > room.top() { at.y - 24.0 - size.y } else { at.y + 24.0 };
        let left = (at.x - size.x / 2.0).clamp(room.left(), room.right() - size.x);
        let tray = Rect::from_min_size(pos2(left, top.min(room.bottom() - size.y)), size);
        Self { from: at, at, moved: false, tray, over: false }
    }

    pub fn slide(&mut self, at: Pos2) {
        self.at = at;
        self.moved |= (at - self.from).length() > SLOP;
    }
}

/// The twelve places in a tray.
fn cell(tray: Rect, top: f32, i: usize) -> Rect {
    let inside = Rect::from_min_max(tray.min + vec2(12.0, 12.0 + top), tray.max - vec2(12.0, 12.0));
    let size = vec2(inside.width() / 6.0, inside.height() / 2.0);
    Rect::from_min_size(inside.min + vec2(size.x * (i % 6) as f32, size.y * (i / 6) as f32), size)
}

impl App {
    /// The tray in `rect`. A tap sends, holding pins; with a `finger` sliding over it, what is
    /// under it lights up and comes back as the answer.
    pub fn tray(&mut self, ui: &mut Ui, rect: Rect, backdrop: Backdrop, alpha: f32, finger: Option<Pos2>) -> Option<Sticker> {
        let p = ui.painter().clone();
        let mut top = 0.0;
        if let Backdrop::None = backdrop {
            p.rect_filled(rect, 24.0, color::NIGHT_2.gamma_multiply(alpha));
            p.rect_stroke(rect, 24.0, Stroke::new(1.0_f32, color::LINE.gamma_multiply(alpha)), StrokeKind::Inside);
        } else {
            glass::paint_with_alpha(&p, rect, egui::CornerRadius::same(24), GlassKind::Text, backdrop, alpha);
        }
        // The ground takes taps, so they don't fall through between two faces.
        ui.interact(rect, ui.id().with("tray-ground"), Sense::click());
        if rect.height() > 140.0 {
            top = 30.0;
            p.text(rect.min + vec2(17.0, 22.0), Align2::LEFT_CENTER, "Your reactions", theme::semibold(text::SMALL), color::WOOL.gamma_multiply(alpha));
            p.text(pos2(rect.right() - 17.0, rect.top() + 22.0), Align2::RIGHT_CENTER, "Tap fast to spam", theme::body(12.0), color::TEXT_3.gamma_multiply(alpha));
        }
        let mut under = None;
        for (i, sticker) in self.session.tray_stickers().iter().enumerate() {
            let at = cell(rect, top, i);
            let lit = finger.is_some_and(|f| at.contains(f));
            if lit {
                under = Some(sticker.clone());
            }
            self.sticker_cell(ui, at, i, sticker, alpha, lit);
        }
        under
    }

    /// One reaction to tap (as fast as you like) or hold.
    pub fn sticker_cell(&mut self, ui: &mut Ui, at: Rect, i: usize, sticker: &Sticker, alpha: f32, lit: bool) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(at, ui.id().with(("sticker", i)), if alpha > 0.5 { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, if let Sticker::Character(r) = sticker { r.label() } else { "Send" }));
        let down = resp.is_pointer_button_down_on();
        let press = ctx.animate_bool_with_time(resp.id.with("p"), down, 0.06);
        let glow = ctx.animate_bool_with_time(resp.id.with("l"), lit || down, 0.1);
        let p = ui.painter();
        if glow > 0.0 {
            p.rect_filled(Rect::from_center_size(at.center(), Vec2::splat(at.height().min(at.width()))), radius::M, color::WHITE_08.gamma_multiply(glow * alpha));
        }
        let side = at.height().min(at.width()) - 8.0 - press * 6.0 + if lit { 8.0 } else { 0.0 };
        let face = Rect::from_center_size(at.center(), Vec2::splat(side));
        let me = self.session.my_identity().character;
        match sticker {
            Sticker::Character(reaction) => self.avatars.paint(p, face, me, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(alpha)),
            Sticker::Emoji(key) => self.watch.emoji.paint(p, face.shrink(3.0), key, alpha),
        }
        theme::focus_ring(p, at, radius::M, &resp);

        let mut pin = false;
        if down {
            match &mut self.watch.pinning {
                Some((which, since, done)) if *which == i => {
                    let t = since.elapsed().as_secs_f32() / PIN;
                    if t >= 1.0 && !*done {
                        *done = true;
                        pin = true;
                    }
                    // A ring fills; then it lands on the timeline.
                    let t = ((t - 0.2) / 0.8).clamp(0.0, 1.0);
                    if t > 0.0 {
                        let ring = (0..=40).map(|k| at.center() + at.height() * 0.5 * Vec2::angled(std::f32::consts::TAU * (t * k as f32 / 40.0 - 0.25)));
                        p.add(Shape::line(ring.collect(), Stroke::new(3.0_f32, color::AMBER.gamma_multiply(alpha))));
                    }
                }
                _ => self.watch.pinning = Some((i, Instant::now(), false)),
            }
            ctx.request_repaint();
        }
        let pinned = matches!(self.watch.pinning, Some((which, _, true)) if which == i);
        if pin {
            self.session.pin_moment(sticker.clone());
        } else if resp.clicked() && !pinned {
            self.session.react(sticker.clone());
        }
        if !down && matches!(self.watch.pinning, Some((which, ..)) if which == i) {
            self.watch.pinning = None;
        }
    }

    /// The tray around a finger that rests on the film. Letting go on a reaction sends it.
    pub fn held_tray(&mut self, ui: &mut Ui, backdrop: Backdrop) {
        let Some(hold) = self.watch.hold.take() else { return };
        let a = ui.ctx().animate_bool_with_time(Id::new("held-tray"), !hold.over, 0.12);
        let finger = hold.moved.then_some(hold.at);
        let under = ui.push_id("held", |ui| self.tray(ui, hold.tray, backdrop, a.max(0.01), finger)).inner;
        if hold.over {
            if let Some(sticker) = under {
                self.session.react(sticker);
            }
            return;
        }
        // Android may take a touch away without a word: never leave the tray hanging.
        if ui.input(|i| i.pointer.any_down()) {
            self.watch.hold = Some(hold);
        }
        ui.ctx().request_repaint();
    }

    /// Reactions rising over the film, each in its own spot of `lane`.
    pub fn floats(&mut self, ui: &Ui, film: Rect, lane: Rect) {
        let reduced = self.motion.reduced;
        let life = if reduced { 1.8 } else { 3.6 };
        self.session.floats.retain(|f| f.born.elapsed().as_secs_f32() < life);
        let p = ui.painter_at(film);
        let side = if self.watch.sideways { 64.0 } else { 46.0 };
        for f in &self.session.floats {
            let t = (f.born.elapsed().as_secs_f32() / life).clamp(0.0, 1.0);
            let a = if t < 0.05 { t / 0.05 } else if t > 0.7 { 1.0 - (t - 0.7) / 0.3 } else { 1.0 };
            let (rise, sway, scale) = if reduced {
                (0.0, 0.0, 1.0)
            } else {
                let height = lane.height() * (0.75 + 0.25 * f.x);
                (ease_out_cubic(t) * height, ((t * 6.0 + f.sway).sin() * 10.0 + f.drift * 40.0) * t, 0.5 + 0.5 * ease_out_back((t / 0.08).min(1.0)))
            };
            let at = pos2(lane.left() + side / 2.0 + f.x * (lane.width() - side) + sway, lane.bottom() - rise - side / 2.0);
            let rect = Rect::from_center_size(at, Vec2::splat(side * scale));
            match &f.sticker {
                Sticker::Character(reaction) => self.avatars.paint(&p, rect, f.character, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(a)),
                Sticker::Emoji(key) => self.watch.emoji.paint(&p, rect.shrink(4.0), key, a),
            }
            if !f.who.is_empty() {
                let (at, font, who) = (pos2(at.x, rect.bottom()), theme::medium(12.0), bidi::visual(&f.who));
                p.text(at + vec2(0.0, 1.5), Align2::CENTER_TOP, &who, font.clone(), Color32::from_black_alpha((200.0 * a) as u8));
                p.text(at, Align2::CENTER_TOP, &who, font, color::WOOL.gamma_multiply(a));
            }
        }
        if !self.session.floats.is_empty() {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_opens_on_the_screen_and_clear_of_the_finger() {
        for screen in [vec2(360.0, 780.0), vec2(780.0, 360.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, screen);
            for at in [pos2(5.0, 60.0), pos2(screen.right() - 5.0, 60.0), pos2(180.0, 200.0), pos2(180.0, screen.bottom() - 40.0)] {
                let hold = Hold::new(at, screen);
                assert!(screen.contains_rect(hold.tray), "{at:?}: {:?}", hold.tray);
                assert!(!hold.tray.contains(at), "{at:?} is under the tray {:?}", hold.tray);
            }
        }
    }

    #[test]
    fn a_finger_that_rests_chooses_nothing() {
        let mut hold = Hold::new(pos2(100.0, 300.0), Rect::from_min_size(Pos2::ZERO, vec2(360.0, 780.0)));
        hold.slide(pos2(103.0, 302.0));
        assert!(!hold.moved);
        hold.slide(pos2(100.0, 230.0));
        assert!(hold.moved);
    }
}
