//! A flicked list glides on and slows down the way Android's own lists do.
//!
//! egui has a glide of its own, but on a phone the finger is gone in the same frame it lets go,
//! and egui forgets its speed with it: every list stopped dead. Its pull is also the same at any
//! speed, so a strong flick would run for thousands of points.

use egui::{Context, Event, Id, Pos2, Rect, ScrollArea, Ui, scroll_area::ScrollAreaOutput};
use lamma_design::mobile::tokens::gesture::SLOP;

/// Points per second; Android's own limit.
const FASTEST: f32 = 8000.0;

/// How fast a list still moves after `dt`: Android's curve, a fast one is held back harder.
fn slower(speed: f32, dt: f32) -> f32 {
    speed.signum() * (speed.abs() - 396.0 * speed.abs().powf(0.264) * dt).max(0.0)
}

pub trait Glide {
    /// `show`, and the list glides on after a flick.
    fn glide<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R>;
}

impl Glide for ScrollArea {
    fn glide<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
        let mut out = self.show(ui, add);
        let ctx = ui.ctx();
        let pass = ctx.cumulative_pass_nr();
        let (mut speed, seen) = ctx.data(|d| d.get_temp::<(f32, u64)>(out.id)).unwrap_or_default();
        // A page left while it was gliding lies still when it is opened again.
        if seen + 1 != pass {
            speed = 0.0;
        }
        let most = out.content_size - out.inner_rect.size();
        let along = usize::from(most.y >= most.x);
        let (velocity, dt, finger) = ctx.input(|i| (i.pointer.velocity()[along], i.stable_dt.min(0.05), i.pointer.latest_pos().is_some()));
        if ctx.is_being_dragged(out.id.with("area")) {
            speed = velocity.clamp(-FASTEST, FASTEST);
            if finger {
                // A finger that rests sends nothing, and its speed has to run out before it lifts.
                ctx.request_repaint();
            }
        } else if speed != 0.0 {
            speed = slower(speed, dt);
            let to = out.state.offset[along] - speed * dt;
            out.state.offset[along] = to.clamp(0.0, most[along].max(0.0));
            if out.state.offset[along] != to {
                speed = 0.0;
            }
            out.state.store(ctx, out.id);
            ctx.data_mut(|d| d.insert_temp(Id::new("gliding"), (out.inner_rect, pass)));
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(out.id, (speed, pass)));
        out
    }
}

/// The finger moves something inside the list: the list does not take its speed.
pub fn stop(ctx: &Context, list: Id) {
    ctx.data_mut(|d| d.remove::<(f32, u64)>(list));
}

/// Before each frame: a finger that lands on a gliding list catches it, and presses nothing there.
pub fn catch(ctx: &Context, events: &[Event]) {
    let landed: Option<Pos2> = events.iter().find_map(|e| if let Event::PointerButton { pos, pressed: true, .. } = e { Some(*pos) } else { None });
    let Some(at) = landed else { return };
    let gliding = ctx.data(|d| d.get_temp::<(Rect, u64)>(Id::new("gliding")));
    let caught = gliding.is_some_and(|(list, pass)| pass + 1 == ctx.cumulative_pass_nr() && list.contains(at));
    ctx.options_mut(|o| o.input_options.max_click_dist = if caught { -1.0 } else { SLOP });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Button, Modifiers, PointerButton, RawInput, Vec2, pos2, vec2};

    /// A list of buttons on a small screen, and the finger's messages as `shell.rs` sends them.
    struct Phone {
        ctx: Context,
        time: f64,
        offset: f32,
        pressed: usize,
    }

    impl Phone {
        fn new() -> Self {
            let mut phone = Self { ctx: Context::default(), time: 0.0, offset: 0.0, pressed: 0 };
            (0..3).for_each(|_| phone.frame(vec![]));
            phone
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            catch(&self.ctx, &events);
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360.0, 780.0))), time: Some(self.time), events, ..Default::default() };
            let (offset, pressed) = (&mut self.offset, &mut self.pressed);
            let _ = self.ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let out = ScrollArea::vertical().auto_shrink(false).glide(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        for i in 0..200 {
                            *pressed += usize::from(ui.add_sized([300.0, 60.0], Button::new(i.to_string())).clicked());
                        }
                    });
                    *offset = out.state.offset.y;
                });
            });
        }

        fn down(&mut self, y: f32) {
            let pos = pos2(150.0, y);
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        }

        fn up(&mut self, y: f32) {
            let pos = pos2(150.0, y);
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }, Event::PointerGone]);
        }

        /// A finger going up the screen at `speed` for a tenth of a second.
        fn drag(&mut self, speed: f32) -> f32 {
            let mut y = 600.0;
            self.down(y);
            for _ in 0..6 {
                y -= speed / 60.0;
                self.frame(vec![Event::PointerMoved(pos2(150.0, y))]);
            }
            y
        }

        /// How far the list goes by itself from here, and for how many frames.
        fn rest(&mut self) -> (f32, usize) {
            let (from, mut last, mut frames) = (self.offset, f32::NAN, 0);
            while self.offset != last && frames < 600 {
                last = self.offset;
                self.frame(vec![]);
                frames += 1;
            }
            (self.offset - from, frames)
        }
    }

    #[test]
    fn a_flick_glides_on_and_a_strong_one_further() {
        let far = |speed| {
            let mut phone = Phone::new();
            let y = phone.drag(speed);
            phone.up(y);
            phone.rest()
        };
        let ((soft, short), (strong, long)) = (far(1000.0), far(3000.0));
        assert!((150.0..300.0).contains(&soft), "{soft}");
        assert!((1100.0..1800.0).contains(&strong), "{strong}");
        assert!(short < long && long < 120, "{short} {long}");
    }

    #[test]
    fn a_finger_that_rests_before_it_lifts_leaves_the_list_there() {
        let mut phone = Phone::new();
        let y = phone.drag(2000.0);
        (0..12).for_each(|_| phone.frame(vec![]));
        phone.up(y);
        assert_eq!(phone.rest().0, 0.0);
    }

    #[test]
    fn a_touch_catches_the_list_and_presses_nothing() {
        let mut phone = Phone::new();
        let y = phone.drag(3000.0);
        phone.up(y);
        (0..5).for_each(|_| phone.frame(vec![]));
        let before = phone.offset;
        phone.down(300.0);
        let caught = phone.offset;
        phone.frame(vec![]);
        phone.up(300.0);
        assert!(caught - before < 60.0 && phone.rest().0 == 0.0, "it went on");
        assert_eq!(phone.pressed, 0);
        phone.down(300.0);
        phone.up(300.0);
        assert_eq!(phone.pressed, 1, "a list at rest is pressed as ever");
    }
}
