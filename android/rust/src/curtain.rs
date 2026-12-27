//! The painted curtain at the top of the lobby until the film's own picture is there. A llama
//! looks out from behind it while you come in.

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use lamma_design::motion::ease_in_out_cubic;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// With the llama, and without.
static PICTURES: [&[u8]; 2] = [include_bytes!("../../../assets/art/curtain-llama-phone.webp"), include_bytes!("../../../assets/art/curtain-empty-phone.webp")];
/// How long the llama looks out, and how long it and the curtain take to go.
const GREETING: f32 = 1.5;
const FADE: f32 = 0.3;

#[derive(Default)]
pub struct Curtain {
    /// 16 MB unpacked, so they are here only while the curtain is.
    pictures: Option<[TextureHandle; 2]>,
    coming: Option<Receiver<Vec<ColorImage>>>,
    /// When we came into the room.
    entered: Option<Instant>,
    /// The closed curtain was on the screen, so it may not just vanish.
    seen: bool,
    /// When the film's picture began to take its place.
    leaving: Option<Instant>,
}

/// How much of something is left `t` seconds after it began to go.
fn left(t: f32) -> f32 {
    1.0 - ease_in_out_cubic((t / FADE).clamp(0.0, 1.0))
}

impl Curtain {
    /// Every frame. `wanted`: a room without a picture of its film is open, or being entered.
    pub fn tend(&mut self, ctx: &Context, in_room: bool, wanted: bool, film: bool) {
        if !in_room {
            self.entered = None;
        } else if self.entered.is_none() {
            self.entered = Some(Instant::now());
        }
        // Back from the film, or out of the room: nothing is left to open.
        if film || !(in_room || wanted) {
            *self = Self { entered: self.entered, ..Self::default() };
        } else if wanted && self.pictures.is_none() {
            let coming = self.coming.get_or_insert_with(|| {
                let (tell, coming) = channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let unpacked = PICTURES.iter().filter_map(|bytes| image::load_from_memory(bytes).ok()).map(|picture| {
                        let rgba = picture.to_rgba8();
                        ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba)
                    });
                    let _ = tell.send(unpacked.collect());
                    ctx.request_repaint();
                });
                coming
            });
            if let Some([llama, empty]) = coming.try_recv().ok().and_then(|two| <[ColorImage; 2]>::try_from(two).ok()) {
                self.pictures = Some([ctx.load_texture("curtain-llama", llama, TextureOptions::LINEAR), ctx.load_texture("curtain-empty", empty, TextureOptions::LINEAR)]);
            }
        }
    }

    /// Paints it over `rect`, its lights at the top. With the film's picture `there` it goes, if
    /// it was seen at all. The caller has painted that picture already.
    pub fn paint(&mut self, p: &Painter, rect: Rect, there: bool) {
        let shown = match there {
            true if self.seen => left(self.leaving.get_or_insert_with(Instant::now).elapsed().as_secs_f32()),
            true => 0.0,
            false => 1.0,
        };
        if shown == 0.0 {
            let entered = self.entered;
            *self = Self { entered, ..Self::default() };
            return;
        }
        let Some([llama, empty]) = &self.pictures else { return };
        self.seen = true;
        if !there {
            self.leaving = None;
        }
        let size = empty.size_vec2();
        let size = size * (rect.width() / size.x).max(rect.height() / size.y);
        let place = Rect::from_min_size(pos2(rect.center().x - size.x / 2.0, rect.top()), size);
        let greeted = self.entered.map_or(0.0, |at| at.elapsed().as_secs_f32()) - GREETING;
        let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0));
        for (picture, much) in [(empty, 1.0), (llama, left(greeted))] {
            if much > 0.0 {
                p.image(picture.id(), place, whole, Color32::WHITE.gamma_multiply(shown * much));
            }
        }
        if greeted < 0.0 && !there {
            p.ctx().request_repaint_after(Duration::from_secs_f32(-greeted));
        } else if greeted < FADE || there {
            p.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting() -> (Context, Curtain) {
        let ctx = Context::default();
        let mut curtain = Curtain::default();
        for _ in 0..200 {
            curtain.tend(&ctx, true, true, false);
            if curtain.pictures.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(curtain.pictures.is_some(), "the pictures never came");
        (ctx, curtain)
    }

    fn paint(ctx: &Context, curtain: &mut Curtain, there: bool) {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(360.0, 307.0));
        curtain.paint(&ctx.debug_painter().with_clip_rect(rect), rect, there);
    }

    #[test]
    fn it_fades_only_if_it_was_seen_and_then_lets_its_pictures_go() {
        // The film's picture was there first: no curtain at all.
        let (ctx, mut curtain) = waiting();
        paint(&ctx, &mut curtain, true);
        assert!(curtain.pictures.is_none() && curtain.leaving.is_none());
        // It was seen: it takes its time, then it is gone.
        let (ctx, mut curtain) = waiting();
        paint(&ctx, &mut curtain, false);
        paint(&ctx, &mut curtain, true);
        assert!(curtain.pictures.is_some() && curtain.leaving.is_some());
        std::thread::sleep(Duration::from_secs_f32(FADE + 0.02));
        paint(&ctx, &mut curtain, true);
        assert!(curtain.pictures.is_none() && !curtain.seen);
    }

    #[test]
    fn after_the_film_there_is_no_second_greeting() {
        let (ctx, mut curtain) = waiting();
        paint(&ctx, &mut curtain, false);
        let entered = curtain.entered;
        curtain.tend(&ctx, true, true, true);
        assert!(curtain.pictures.is_none() && !curtain.seen && curtain.entered == entered);
        // Another room is another greeting.
        curtain.tend(&ctx, false, false, false);
        assert!(curtain.entered.is_none());
    }
}
