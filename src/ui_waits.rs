//! The moments between screens: the app opening, and a room being opened or found.
//! They only ever cover a wait that is really happening. A wait shorter than a third of a
//! second shows nothing; once shown, a moment leaves with a short ending of its own rather
//! than being cut; and nothing here holds the app back when it is ready.

use crate::ld::motion::{ease_out_back, ease_out_cubic};
use crate::ld::theme;
use crate::ld::tokens::{color, text};
use crate::ui_common::{self as common, Look};
use crate::{App, Link, Page};
use eframe::egui::{self, Color32, Id, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::time::Instant;

/// A wait this short is not worth a screen of its own.
const PATIENCE: f32 = 0.3;
const ARRIVE: f32 = 0.28;
const LEAVE: f32 = 0.3;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl App {
    /// True while the opening moment still owns the logo.
    pub(crate) fn starting(&self) -> bool {
        self.first_frame.is_none_or(|at| at.elapsed().as_secs_f32() < START)
    }

    /// The app opening: the llama mark arrives in the middle of the night, then walks to its
    /// place in the corner while the first screen comes up under it. It never blocks a click.
    pub(crate) fn start_moment(&mut self, ctx: &egui::Context) {
        let at = *self.first_frame.get_or_insert_with(Instant::now);
        let t = at.elapsed().as_secs_f32();
        if t >= START {
            return;
        }
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        let reduced = self.motion.reduced;
        // Painted straight onto the top layer: nothing to click, and it is there from the very first frame.
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("start-moment")));
        {
            // The night lifts as the mark sets off.
            let veil = 1.0 - smooth((t - 0.38) / 0.4);
            painter.rect_filled(screen, 0.0, color::NIGHT.gamma_multiply(veil));
            if reduced {
                return;
            }
            // Where the logo lives on the first screen, if that screen has one.
            let home = self.home_logo.filter(|_| self.page == Page::Main && matches!(self.link, Link::Solo));
            let pop = ease_out_back((t / 0.34).min(1.0));
            let walk = smooth((t - 0.36) / 0.46);
            let from = Rect::from_center_size(screen.center(), Vec2::splat(132.0 * (0.72 + 0.28 * pop)));
            let (rect, alpha) = match home {
                Some(to) => (Rect::from_center_size(from.center() + (to.center() - from.center()) * walk, from.size() + (to.size() - from.size()) * walk), (t / 0.14).min(1.0)),
                None => (from.expand(10.0 * walk), (t / 0.14).min(1.0) * (1.0 - walk)),
            };
            // A warm breath behind the mark while it stands in the middle.
            let glow = (1.0 - walk) * alpha;
            for (grow, strength) in [(1.5_f32, 0.05_f32), (1.15, 0.07), (0.85, 0.09)] {
                painter.circle_filled(rect.center(), rect.width() * grow * (0.9 + 0.1 * pop), color::AMBER.gamma_multiply(strength * glow));
            }
            let mut mark = painter.clone();
            mark.set_opacity(alpha);
            self.logo.paint(ctx, &mark, rect);
            if home.is_none() || walk < 0.05 {
                let words = painter.layout_no_wrap("Lamma Faraway".to_owned(), theme::semibold(22.0), color::WOOL);
                let rise = ease_out_cubic(((t - 0.16) / 0.3).clamp(0.0, 1.0));
                painter.galley(pos2(screen.center().x - words.size().x / 2.0, from.bottom() + 22.0 + 8.0 * (1.0 - rise)), words, color::WOOL.gamma_multiply(rise * (1.0 - walk * 20.0).clamp(0.0, 1.0)));
            }
        }
    }

    /// A room being opened or found: your seat is taken, the others light up in turn while
    /// the connection is made. It fades into the lobby when the room answers.
    pub(crate) fn connect_moment(&mut self, ctx: &egui::Context) {
        let connecting = matches!(self.link, Link::Connecting);
        match (connecting, self.connect_since) {
            (true, None) => {
                self.connect_since = Some(Instant::now());
                self.connect_exit = None;
            }
            (false, Some(_)) => {
                self.connect_since = None;
                // Leave from however far it had come in.
                self.connect_exit = (self.connect_shown > 0.0).then(Instant::now);
            }
            _ => {}
        }
        let alpha = match (self.connect_since, self.connect_exit) {
            (Some(since), _) => {
                let a = ease_out_cubic(((since.elapsed().as_secs_f32() - PATIENCE) / ARRIVE).clamp(0.0, 1.0));
                self.connect_shown = a;
                a
            }
            (None, Some(exit)) => {
                let out = exit.elapsed().as_secs_f32() / LEAVE;
                if out >= 1.0 {
                    self.connect_exit = None;
                    self.connect_shown = 0.0;
                    return;
                }
                self.connect_shown * (1.0 - ease_out_cubic(out))
            }
            (None, None) => return,
        };
        ctx.request_repaint();
        if alpha <= 0.0 {
            return;
        }
        let leaving = self.connect_exit.map_or(0.0, |exit| ease_out_cubic((exit.elapsed().as_secs_f32() / LEAVE).min(1.0)));
        let waited = self.connect_since.map_or(0.0, |since| since.elapsed().as_secs_f32());
        let reduced = self.motion.reduced;
        let screen = ctx.screen_rect();
        let me = self.my_identity();
        let mut avatars = std::mem::take(&mut self.avatars);
        let mut cancel = false;
        let area = egui::Area::new(Id::new("connect-moment")).order(egui::Order::Foreground).fixed_pos(screen.min).constrain(false);
        area.show(ctx, |ui| {
            // Everything under it waits: clicks stop here.
            ui.allocate_rect(screen, Sense::click());
            let mut painter = ui.painter().clone();
            painter.set_opacity(alpha);
            painter.rect_filled(screen, 0.0, color::NIGHT);
            // The same evening sky the lobby opens on, so arriving there is one movement.
            self.art.lobby_backdrop(&painter, screen, None, reduced);
            painter.rect_filled(screen, 0.0, color::NIGHT.gamma_multiply(0.35));

            // On the way out the group opens up a little, as if the room takes it over.
            let grow = 1.0 + 0.07 * leaving;
            let c = screen.center() - vec2(0.0, 36.0);
            let (side, gap) = (76.0 * grow, 24.0 * grow);
            let seats = 4;
            let width = seats as f32 * side + (seats - 1) as f32 * gap;
            let now = ctx.input(|i| i.time) as f32;
            for i in 0..seats {
                let centre = pos2(c.x - width / 2.0 + side / 2.0 + i as f32 * (side + gap), c.y);
                let r = side / 2.0;
                if i == 0 {
                    // Your seat: taken, with a calm teal ring.
                    painter.circle_filled(centre, r + 7.0, color::TEAL.gamma_multiply(0.16));
                    painter.circle_stroke(centre, r + 4.0, Stroke::new(2.0_f32, color::TEAL));
                    avatars.paint_identity(&painter, Rect::from_center_size(centre, Vec2::splat(side)), &me);
                    continue;
                }
                // The seats waiting for friends: a light passes along them, again and again.
                let wave = if reduced { 0.35 } else { (1.0 - ((now * 0.55 - i as f32 * 0.22).rem_euclid(1.0) - 0.15).abs() / 0.3).clamp(0.0, 1.0) };
                let lit = smooth(wave);
                painter.circle_filled(centre, r, Color32::from_rgba_unmultiplied(19, 16, 24, 200));
                painter.circle_filled(centre, r + 6.0 * lit, color::AMBER.gamma_multiply(0.10 * lit));
                common::dashed_circle(&painter, centre, r, Stroke::new(1.5_f32, color::WHITE_16.lerp_to_gamma(color::AMBER, lit)));
                painter.circle_filled(centre, 3.0 + 2.5 * lit, color::TEXT_3.lerp_to_gamma(color::AMBER, lit));
            }

            let dots = if reduced { 3 } else { 1 + (now * 2.2) as usize % 3 };
            let words = if self.creating { "Opening your room" } else { "Finding the room" };
            let line = painter.layout_no_wrap(words.to_owned(), theme::semibold(text::TITLE), color::WOOL);
            let at = pos2(c.x - line.size().x / 2.0, c.y + side / 2.0 + 34.0);
            painter.text(pos2(at.x + line.size().x + 2.0, at.y + line.size().y / 2.0), egui::Align2::LEFT_CENTER, ".".repeat(dots), theme::semibold(text::TITLE), color::AMBER);
            painter.galley(at, line.clone(), color::WOOL);
            // Only once it has taken a while: say that this can be normal.
            let patience = smooth((waited - 5.0) / 0.6);
            let note = if self.creating { "Setting up the connection. This can take a few seconds." } else { "Still looking. A friend far away can take a little longer to reach." };
            painter.text(pos2(c.x, at.y + line.size().y + 18.0), egui::Align2::CENTER_CENTER, note, theme::body(text::SMALL), color::TEXT_2.gamma_multiply(patience));

            if self.connect_since.is_some() {
                let size = vec2(108.0, 44.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(pos2(c.x, at.y + line.size().y + 66.0), size)).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
                child.set_opacity(alpha);
                cancel = common::button(&mut child, "Cancel", None, Look::Plain, true).clicked();
            }
        });
        self.avatars = avatars;
        if cancel || (self.connect_since.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            // Step back at once; whatever the network still answers for this try is ignored.
            self.ignore_join = true;
            self.creating = false;
            self.net.send(crate::net::Cmd::Leave);
            self.link = Link::Solo;
        }
    }
}

/// How long the opening moment lasts.
const START: f32 = 0.86;
