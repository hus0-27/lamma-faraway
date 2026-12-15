//! Bottom sheets: join a room, your identity, room settings, subtitles. They rise from the
//! bottom over a scrim, have a drag handle, and close by dragging down, tapping the scrim,
//! or the back gesture. The keyboard pushes them up.

use super::tokens::{EDGE, SHEET_HANDLE, SHEET_RADIUS, TOUCH};
use crate::motion::{Motion, ease_out_cubic};
use crate::tokens::{color, motion as t};
use egui::epaint::RectShape;
use egui::{
    Color32, Context, CornerRadius, Id, LayerId, Order, Rect, Sense, Shape, Stroke, StrokeKind, TextureId,
    Ui, UiBuilder, pos2, vec2,
};

/// What happened to the sheet this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetEvent {
    None,
    /// Dragged down, scrim tapped: close it (and pop `Layer::Sheet` from the back stack).
    Dismissed,
}

/// Where a sheet stands.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub screen: Rect,
    /// The status bar at the top: a sheet never reaches under it.
    pub top_inset: f32,
    /// The gesture area at the bottom of the screen.
    pub bottom_inset: f32,
    /// How much of the bottom the keyboard covers.
    pub keyboard: f32,
    /// A blurred picture of the screen behind, shown under the scrim.
    pub behind: Option<TextureId>,
}

/// Dragging this far down closes the sheet.
const LET_GO: f32 = 90.0;

pub struct Sheet {
    id: Id,
    /// Points dragged down right now.
    drag: f32,
}

impl Sheet {
    pub fn new(id: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(("lamma-sheet", id)),
            drag: 0.0,
        }
    }

    /// Shows the sheet on `floor` while `open`; call it every frame, also while closed, so it
    /// can slide both ways. `content` gets a `Ui` as wide as the screen less its edges, whose
    /// top is the sheet's top edge (the handle takes the first 28 points), and draws down from
    /// there; the sheet is as tall as what it covers.
    pub fn show(
        &mut self,
        ctx: &Context,
        floor: &Floor,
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
        // The keyboard arrives all at once; the sheet follows it smoothly.
        let keys = ctx.animate_value_with_time(
            self.id.with("keys"),
            floor.keyboard,
            if motion.reduced || p <= 0.0 { 0.0 } else { 0.16 },
        );
        if p <= 0.0 {
            self.drag = 0.0;
            return SheetEvent::None;
        }
        let mut event = SheetEvent::None;
        let screen = floor.screen;
        let area = |name: &str| {
            egui::Area::new(self.id.with(name))
                .order(Order::Foreground)
                .constrain(false)
                .fade_in(false)
        };
        area("scrim").fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if let Some(picture) = floor.behind {
                ui.painter()
                    .image(picture, r, whole, Color32::WHITE.gamma_multiply(p));
            }
            ui.painter()
                .rect_filled(r, 0.0, color::SCRIM.gamma_multiply(p));
            if resp.clicked() && open {
                event = SheetEvent::Dismissed;
            }
        });

        // A tap on the scrim brings it to the front, and it would stay there: keep the sheet
        // right on top of it.
        let layer = |name: &str| LayerId::new(Order::Foreground, self.id.with(name));
        ctx.set_sublayer(layer("scrim"), layer("body"));

        // The height it had last frame; it slides by the part not shown yet.
        let h: f32 = ctx
            .data(|d| d.get_temp(self.id.with("h")))
            .unwrap_or(screen.height() * 0.5);
        let rise = if motion.reduced { 0.0 } else { (1.0 - p) * h };
        // Where there is no room for all of it (sideways, with the keyboard up) the top stays.
        let resting = (screen.bottom() - keys - h).max(screen.top() + floor.top_inset);
        let top = resting + rise.max(self.drag);
        area("body")
            .fixed_pos(pos2(screen.left(), top))
            .show(ctx, |ui| {
                if motion.reduced {
                    ui.set_opacity(p);
                }
                // The ground reaches past the bottom, so nothing shows through under a sheet
                // that is dragged, sliding or changing height.
                let ground = Rect::from_min_max(
                    pos2(screen.left(), top),
                    pos2(screen.right(), screen.bottom().max(top) + 60.0),
                );
                ui.expand_to_include_rect(ground);
                ui.interact(ground, self.id.with("ground"), Sense::click());
                let corners = CornerRadius {
                    nw: SHEET_RADIUS,
                    ne: SHEET_RADIUS,
                    sw: 0,
                    se: 0,
                };
                ui.painter()
                    .add(RectShape::filled(ground, corners, color::NIGHT_2));
                let edge = ui.painter().add(Shape::Noop);

                // The whole top strip drags, a thumb high.
                let strip = Rect::from_min_size(ground.min, vec2(ground.width(), TOUCH));
                let resp = ui.interact(strip, self.id.with("handle"), Sense::drag());
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Drag down to close")
                });
                ui.painter().rect_filled(
                    Rect::from_center_size(pos2(strip.center().x, top + 13.0), SHEET_HANDLE),
                    2.0,
                    color::LINE.lerp_to_gamma(color::TEXT_3, 0.21),
                );
                if resp.dragged() {
                    self.drag = (self.drag + resp.drag_delta().y).max(0.0);
                } else if resp.drag_stopped() && self.drag > LET_GO {
                    event = SheetEvent::Dismissed;
                } else if open && !resp.drag_stopped() && self.drag > 0.0 {
                    // Let go too early: it settles back up.
                    let dt = ctx.input(|i| i.stable_dt).min(0.05);
                    self.drag = if motion.reduced || self.drag < 0.5 {
                        0.0
                    } else {
                        self.drag * (-dt * 18.0).exp()
                    };
                }

                let inside = Rect::from_min_max(
                    pos2(screen.left() + EDGE, top),
                    pos2(screen.right() - EDGE, top + screen.height() * 2.0),
                );
                let mut body = ui.new_child(UiBuilder::new().max_rect(inside));
                content(&mut body);
                let end = body.min_rect().bottom() - top;
                let h = end + 14.0 + (floor.bottom_inset - keys).max(0.0);
                ui.painter().set(
                    edge,
                    // A hairline along the top; its sides fall just outside the screen.
                    RectShape::stroke(
                        ground.expand2(vec2(1.0, 0.0)),
                        corners,
                        Stroke::new(1.0_f32, color::LINE),
                        StrokeKind::Inside,
                    ),
                );
                ctx.data_mut(|d| d.insert_temp(self.id.with("h"), h));
            });
        if p < 1.0 || self.drag > 0.0 {
            ctx.request_repaint();
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    const SCREEN: Rect = Rect {
        min: Pos2::ZERO,
        max: pos2(400.0, 800.0),
    };

    fn frame(ctx: &Context, sheet: &mut Sheet, time: f64, open: bool, events: Vec<Event>) -> SheetEvent {
        let floor = Floor {
            screen: SCREEN,
            top_inset: 0.0,
            bottom_inset: 0.0,
            keyboard: 0.0,
            behind: None,
        };
        let input = RawInput {
            screen_rect: Some(SCREEN),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut event = SheetEvent::None;
        let _ = ctx.run(input, |ctx| {
            event = sheet.show(ctx, &floor, open, &Motion::default(), |ui| {
                ui.allocate_space(vec2(300.0, 300.0));
            });
        });
        event
    }

    /// Tapping the scrim once left it in front, and the next sheet opened hidden behind it.
    #[test]
    fn a_sheet_closed_by_tapping_beside_it_is_in_front_the_next_time() {
        let ctx = Context::default();
        let mut sheet = Sheet::new("test");
        let mut time = 0.0;
        let mut run = |sheet: &mut Sheet, open: bool, events: Vec<Event>| {
            time += 0.1;
            frame(&ctx, sheet, time, open, events)
        };
        let beside = pos2(200.0, 50.0);
        let press = |pressed| Event::PointerButton {
            pos: beside,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run(&mut sheet, false, vec![]);
        for _ in 0..10 {
            run(&mut sheet, true, vec![]);
        }
        run(&mut sheet, true, vec![Event::PointerMoved(beside)]);
        run(&mut sheet, true, vec![press(true)]);
        assert_eq!(
            run(&mut sheet, true, vec![press(false)]),
            SheetEvent::Dismissed
        );
        for open in [false, true] {
            for _ in 0..10 {
                run(&mut sheet, open, vec![]);
            }
        }
        let front = ctx.layer_id_at(pos2(200.0, 700.0)).unwrap();
        assert_eq!(front.id, sheet.id.with("body"));
    }
}
