//! Bottom sheets: join a room, your identity, room settings, subtitles. They rise from the
//! bottom over a scrim, have a drag handle, and close by dragging down, tapping the scrim,
//! or the back gesture.

use super::tokens::{SHEET_HANDLE, SHEET_RADIUS};
use crate::motion::{Motion, ease_out_cubic};
use crate::tokens::{color, motion as t};
use egui::{Color32, Context, CornerRadius, Id, Order, Rect, Sense, Ui, Vec2, pos2, vec2};

/// What happened to the sheet this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetEvent {
    None,
    /// Dragged down, scrim tapped: close it (and pop `Layer::Sheet` from the back stack).
    Dismissed,
}

pub struct Sheet {
    id: Id,
    /// Pixels dragged down right now.
    drag: f32,
}

impl Sheet {
    pub fn new(id: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(("lamma-sheet", id)),
            drag: 0.0,
        }
    }

    /// Shows the sheet over `screen` (bottom inset included in `bottom_inset`) while `open`.
    /// `content` lays out the sheet's inside; the sheet sizes to it.
    pub fn show(
        &mut self,
        ctx: &Context,
        screen: Rect,
        bottom_inset: f32,
        open: bool,
        motion: &Motion,
        content: impl FnOnce(&mut Ui),
    ) -> SheetEvent {
        let p = ctx.animate_bool_with_time_and_easing(
            self.id,
            open,
            motion.fading(t::PANEL).as_secs_f32(),
            ease_out_cubic,
        );
        if p <= 0.0 {
            self.drag = 0.0;
            return SheetEvent::None;
        }
        let mut event = SheetEvent::None;
        // Scrim.
        egui::Area::new(self.id.with("scrim"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(r, 0.0, Color32::from_black_alpha((120.0 * p) as u8));
                if resp.clicked() {
                    event = SheetEvent::Dismissed;
                }
            });
        // Sheet: measure its height last frame; slide by (1 - p) of it.
        let h: f32 = ctx
            .data(|d| d.get_temp(self.id.with("h")))
            .unwrap_or(screen.height() * 0.5);
        let rise = if motion.reduced { 0.0 } else { (1.0 - p) * h };
        let top = screen.bottom() - h + rise + self.drag;
        egui::Area::new(self.id.with("body"))
            .order(Order::Foreground)
            .fixed_pos(pos2(screen.left(), top))
            .show(ctx, |ui| {
                ui.set_width(screen.width());
                let frame = egui::Frame::new()
                    .fill(color::NIGHT_2.gamma_multiply(if motion.reduced { p } else { 1.0 }))
                    .stroke(egui::Stroke::new(1.0_f32, color::LINE))
                    .corner_radius(CornerRadius {
                        nw: SHEET_RADIUS,
                        ne: SHEET_RADIUS,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 20,
                        top: 10,
                        bottom: (bottom_inset + 16.0) as i8,
                    });
                let r = frame.show(ui, |ui| {
                    ui.set_width(screen.width() - 40.0);
                    // Drag handle: a 36×4 pill; the whole top strip drags.
                    let (strip, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::drag());
                    let handle = Rect::from_center_size(
                        pos2(strip.center().x, strip.top() + 4.0),
                        SHEET_HANDLE,
                    );
                    ui.painter().rect_filled(
                        handle,
                        2.0,
                        color::LINE.lerp_to_gamma(color::TEXT_3, 0.4),
                    );
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Other,
                            true,
                            "Drag down to close",
                        )
                    });
                    if resp.dragged() {
                        self.drag = (self.drag + resp.drag_delta().y).max(0.0);
                    }
                    if resp.drag_stopped() {
                        if self.drag > 90.0 {
                            event = SheetEvent::Dismissed;
                        }
                        self.drag = 0.0;
                    }
                    content(ui);
                });
                ctx.data_mut(|d| d.insert_temp(self.id.with("h"), r.response.rect.height()));
            });
        if p < 1.0 || self.drag > 0.0 {
            ctx.request_repaint();
        }
        let _ = Vec2::ZERO;
        event
    }
}
