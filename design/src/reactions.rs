//! Reactions: the tray (your character doing the 12 reactions, 6 × 2, stays open so you can
//! spam) and the faces that rise over the film when anyone reacts.

use crate::avatar::{AvatarKit, Source};
use crate::glass::{self, Backdrop, GlassKind};
use crate::identity::{Badge, Character, Reaction};
use crate::motion::{Motion, ease_out_back, ease_out_cubic};
use crate::theme;
use crate::tokens::{color, motion as t, radius, size, space, text};
use egui::{Color32, Painter, Pos2, Rect, Sense, Ui, Vec2, WidgetInfo, WidgetType};
use std::collections::VecDeque;
use std::time::Instant;

/// The tray. Returns the reaction clicked this frame, if any.
/// Lay it out above the reaction button; `alpha` is the open/close fade.
pub fn tray(
    ui: &mut Ui,
    avatars: &mut AvatarKit,
    character: Character,
    backdrop: Backdrop,
    alpha: f32,
) -> Option<Reaction> {
    let cell = size::TRAY_CELL;
    let pad = space::XS;
    let inner = Vec2::new(cell * 6.0 + pad * 5.0, cell * 2.0 + pad);
    let (rect, _) = ui.allocate_exact_size(inner + Vec2::splat(space::S * 2.0), Sense::hover());
    glass::paint_with_alpha(
        ui.painter(),
        rect,
        radius::XL,
        GlassKind::Text,
        backdrop,
        alpha,
    );
    let mut picked = None;
    for (i, r) in Reaction::ALL.iter().enumerate() {
        let (col, row) = ((i % 6) as f32, (i / 6) as f32);
        let cell_rect = Rect::from_min_size(
            rect.min + Vec2::splat(space::S) + Vec2::new(col * (cell + pad), row * (cell + pad)),
            Vec2::splat(cell),
        );
        let resp = ui.interact(cell_rect, ui.id().with(("tray", i)), Sense::click());
        let key = if i < 6 {
            format!("{}", i + 1)
        } else {
            format!("Shift {}", i - 5)
        };
        let label = format!("Send {}", r.label().to_lowercase());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
        let hover = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
        let press = ui.ctx().animate_bool_with_time(
            resp.id.with("p"),
            resp.is_pointer_button_down_on(),
            0.06,
        );
        if hover > 0.0 {
            ui.painter().rect_filled(
                cell_rect,
                radius::M,
                color::WHITE_08.gamma_multiply(hover * alpha),
            );
        }
        let face = cell_rect
            .shrink(4.0 + press * 3.0)
            .translate(Vec2::new(0.0, -hover * 2.0));
        avatars.paint(
            ui.painter(),
            face,
            character,
            *r,
            None,
            Source::Auto,
            Color32::WHITE.gamma_multiply(alpha),
        );
        theme::focus_ring(ui.painter(), cell_rect, radius::M, &resp);
        if resp.clicked() {
            picked = Some(*r);
        }
        resp.on_hover_text(format!("{} ({key})", r.label()));
    }
    picked
}

struct Float {
    who: String,
    character: Character,
    badge: Option<Badge>,
    reaction: Reaction,
    born: Instant,
    x: f32,
    sway: f32,
}

/// Reactions rising over the film.
pub struct Floating {
    items: VecDeque<Float>,
    seed: u32,
}

impl Default for Floating {
    fn default() -> Self {
        Self {
            items: VecDeque::new(),
            seed: 0x9E37_79B9,
        }
    }
}

const MAX_FLOATING: usize = 40;

impl Floating {
    pub fn new() -> Self {
        Self::default()
    }

    fn rand(&mut self) -> f32 {
        // xorshift: enough to spread faces, no extra dependency.
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x % 10_000) as f32 / 10_000.0
    }

    /// Someone reacted. `who` shows under the face (empty for yourself).
    pub fn push(
        &mut self,
        who: impl Into<String>,
        character: Character,
        badge: Option<Badge>,
        reaction: Reaction,
    ) {
        let x = self.rand();
        let sway = self.rand() * std::f32::consts::TAU;
        self.items.push_back(Float {
            who: who.into(),
            character,
            badge,
            reaction,
            born: Instant::now(),
            x,
            sway,
        });
        while self.items.len() > MAX_FLOATING {
            self.items.pop_front();
        }
    }

    /// Paints over the film. `lane` is where faces start (a strip above the reaction button).
    pub fn paint(
        &mut self,
        painter: &Painter,
        lane: Rect,
        avatars: &mut AvatarKit,
        motion: &Motion,
    ) {
        let life = if motion.reduced {
            std::time::Duration::from_millis(900)
        } else {
            t::FLOAT
        };
        self.items.retain(|f| f.born.elapsed() < life);
        let s = size::REACTION_FLOAT;
        for f in &self.items {
            let p = (f.born.elapsed().as_secs_f32() / life.as_secs_f32()).clamp(0.0, 1.0);
            let alpha = if p < 0.1 {
                p / 0.1
            } else if p > 0.7 {
                1.0 - (p - 0.7) / 0.3
            } else {
                1.0
            };
            let (dy, dx, scale) = if motion.reduced {
                (0.0, 0.0, 1.0)
            } else {
                let rise = ease_out_cubic(p) * 180.0;
                let sway = (p * 5.0 + f.sway).sin() * 10.0 * p;
                (rise, sway, 0.6 + 0.4 * ease_out_back((p / 0.12).min(1.0)))
            };
            let x = lane.left() + f.x * lane.width() + dx;
            let y = lane.bottom() - dy - s / 2.0;
            let rect = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(s * scale));
            avatars.paint(
                painter,
                rect,
                f.character,
                f.reaction,
                f.badge,
                Source::Auto,
                Color32::WHITE.gamma_multiply(alpha),
            );
            if !f.who.is_empty() {
                let font = theme::medium(text::CAPTION);
                let galley =
                    painter.layout_no_wrap(f.who.clone(), font, color::WOOL.gamma_multiply(alpha));
                let at = Pos2::new(x - galley.size().x / 2.0, rect.bottom() + 2.0);
                let bg = Rect::from_min_size(at, galley.size()).expand2(Vec2::new(6.0, 2.0));
                painter.rect_filled(
                    bg,
                    radius::PILL,
                    Color32::from_black_alpha((150.0 * alpha) as u8),
                );
                painter.galley(at, galley, color::WOOL.gamma_multiply(alpha));
            }
        }
        if !self.items.is_empty() {
            painter.ctx().request_repaint();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Small helper so a response from `tray` can also be triggered by keys 1–6 / Shift 1–6.
pub fn reaction_for_key(index: usize) -> Option<Reaction> {
    Reaction::ALL.get(index).copied()
}
