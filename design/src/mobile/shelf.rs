//! A row of cards that scrolls sideways inside a page that scrolls up and down (Continue on
//! Home). The finger's first movement decides: mostly sideways moves the row, mostly up or
//! down moves the page, and it stays that way until the finger lifts.

use super::tokens::gesture::SLOP;
use egui::{Pos2, Rect, Ui, UiBuilder, Vec2};

#[derive(Default)]
pub struct Shelf {
    /// How far the row has moved to the left, in points.
    offset: f32,
    /// Points per second after the finger lifts.
    speed: f32,
    /// Where the finger went down on the row, and who it moves once that is known.
    grab: Option<(Pos2, Option<bool>)>,
}

/// `Some(true)`: the row moves. `Some(false)`: the page moves. `None`: too early to say.
fn sideways(moved: Vec2) -> Option<bool> {
    (moved.length() >= SLOP).then(|| moved.x.abs() > moved.y.abs())
}

impl Shelf {
    /// True while the finger is moving the row: the page around it must stay still.
    pub fn dragging(&self) -> bool {
        matches!(self.grab, Some((_, Some(true))))
    }

    /// Lays out the row in `rect`, clipped to it. `content` is the full width of the cards;
    /// `add` gets the x of the row's left edge.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, content: f32, add: impl FnOnce(&mut Ui, f32)) {
        let over = ui.rect_contains_pointer(rect);
        let (pressed, down, at, delta, velocity, dt) = ui.input(|i| {
            let p = &i.pointer;
            (
                p.primary_pressed(),
                p.primary_down(),
                p.latest_pos(),
                p.delta().x,
                p.velocity().x,
                i.stable_dt.min(0.05),
            )
        });
        if let (true, true, Some(at)) = (pressed, over, at) {
            self.grab = Some((at, None));
            self.speed = 0.0;
        }
        if let (Some((from, who)), Some(at)) = (&mut self.grab, at) {
            if who.is_none() {
                *who = sideways(at - *from);
            }
        }
        if self.dragging() {
            if down {
                self.offset -= delta;
                self.speed = velocity;
            }
        } else if self.speed.abs() > 8.0 {
            self.offset -= self.speed * dt;
            self.speed *= (-4.0 * dt).exp();
            ui.ctx().request_repaint();
        }
        if !down {
            self.grab = None;
        }
        let most = (content - rect.width()).max(0.0);
        if self.offset < 0.0 || self.offset > most {
            self.offset = self.offset.clamp(0.0, most);
            self.speed = 0.0;
        }
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        add(&mut inside, rect.left() - self.offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn the_first_movement_decides_who_moves() {
        assert_eq!(sideways(vec2(4.0, 3.0)), None);
        assert_eq!(sideways(vec2(-14.0, 5.0)), Some(true));
        assert_eq!(sideways(vec2(6.0, 20.0)), Some(false));
    }
}
