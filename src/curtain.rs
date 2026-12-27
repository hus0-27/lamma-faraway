//! The painted curtain: behind a room being found, and behind the lobby until the film's own
//! picture arrives. Then it opens onto that picture. Everything is in the painting's own
//! measure, 2560 × 1440, with the numbers of the key art of 27 December 2026.

use crate::art::unpack;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, TextureHandle, Vec2, epaint::Vertex, pos2, vec2};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

/// From back to front.
static LAYERS: [&[u8]; 4] = [include_bytes!("../assets/art/curtain-left.webp"), include_bytes!("../assets/art/curtain-llama.webp"), include_bytes!("../assets/art/curtain-right.webp"), include_bytes!("../assets/art/curtain-front.webp")];

const SIZE: Vec2 = vec2(2560.0, 1440.0);
const ROWS: u32 = 48;
/// How long it takes to open, and how long the picture behind it goes on settling.
const OPENING: f32 = 1.7;
const SETTLED: f32 = 3.0;
/// With less motion: a plain fade to the picture.
const FADE: f32 = 0.3;

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide a cloth still is at `y`, from 1 to a tenth: the top leads and the hem follows.
fn pull(open: f32, y: f32) -> f32 {
    1.0 - 0.9 * smooth(1.16 * open - 0.16 * (y / 1050.0).min(1.0).powf(1.6))
}

/// A cloth's outer edge at `y`, which never moves, and its free edge while closed.
fn edges(left: bool, y: f32) -> (f32, f32) {
    if left { (196.0 - 53.0 * (y / 930.0).min(1.5), 2080.0) } else { (2219.0 - 18.0 * ((y - 160.0) / 820.0).max(-0.2), 1970.0) }
}

/// The four layers are 33 MB unpacked, so they are here only while the curtain is.
#[derive(Default)]
pub struct Curtain {
    layers: [Option<TextureHandle>; 4],
    coming: Option<Receiver<(usize, egui::ColorImage)>>,
    /// Since when all four are here.
    since: Option<Instant>,
    /// It hangs closed in the lobby: a picture that arrives now is one to open onto.
    waiting: bool,
    opened: Option<Instant>,
}

impl Curtain {
    pub fn load(&mut self, ctx: &egui::Context) {
        if self.since.is_some() {
            return;
        }
        let coming = self.coming.get_or_insert_with(|| {
            let (tx, rx) = channel();
            for (which, bytes) in LAYERS.into_iter().enumerate() {
                let (tx, ctx) = (tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    if let Some(picture) = unpack(bytes) {
                        let _ = tx.send((which, picture));
                        ctx.request_repaint();
                    }
                });
            }
            rx
        });
        while let Ok((which, picture)) = coming.try_recv() {
            self.layers[which] = Some(ctx.load_texture("curtain", picture, egui::TextureOptions::LINEAR));
        }
        if self.layers.iter().all(Option::is_some) {
            self.coming = None;
            self.since = Some(Instant::now());
        }
    }

    /// Whether the lobby still needs it when it has the film's picture.
    pub fn is_opening(&self) -> bool {
        self.opened.is_some()
    }

    /// Seconds since it began to open. `None` while it is closed, and for a picture that needs
    /// no opening: one that was there before the lobby was seen.
    pub fn opening(&mut self, picture: bool, covered: bool, reduced: bool) -> Option<f32> {
        if !picture {
            self.opened = None;
            self.waiting = !covered;
            return None;
        }
        if std::mem::take(&mut self.waiting) && self.since.is_some() {
            self.opened = Some(Instant::now());
        }
        let age = self.opened?.elapsed().as_secs_f32();
        if age >= if reduced { FADE } else { SETTLED } {
            *self = Self::default();
            return None;
        }
        if age >= OPENING {
            *self = Self { opened: self.opened, ..Self::default() };
        }
        Some(age)
    }

    /// `opening`: seconds since it began to open. `llama`: how far it stands from its place in
    /// the gap, `None` when it is gone.
    pub fn paint(&self, painter: &Painter, rect: Rect, opening: Option<f32>, llama: Option<Vec2>, reduced: bool) {
        let (Some(since), [Some(left), Some(face), Some(right), Some(front)]) = (self.since, &self.layers) else { return };
        let age = since.elapsed().as_secs_f32();
        let open = opening.map_or(0.0, |t| (t / OPENING).min(1.0));
        // A slow step towards the stage; once there it hangs still and asks for no more frames.
        let near = if reduced { 1.05 } else { 1.05 + 0.07 * opening.map_or(0.0, |t| smooth((t + 0.1) / (OPENING + 0.5))) + 0.004 * age.min(6.0) };
        if age < 0.2 || (!reduced && age < 6.0) || opening.is_some() {
            painter.ctx().request_repaint();
        }
        let scale = (rect.width() / SIZE.x).max(rect.height() / SIZE.y) * near;
        let corner = rect.min + (rect.size() - SIZE * scale) * vec2(0.62, 0.5);
        let at = |x: f32, y: f32| corner + vec2(x, y) * scale;
        let mut painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        painter.multiply_opacity(smooth(age / 0.2));

        let cloth = |texture: &TextureHandle, is_left: bool| {
            let tint = Color32::WHITE.gamma_multiply(1.0 - smooth((open - 0.62) / 0.38));
            let mut mesh = Mesh::with_texture(texture.id());
            for row in 0..=ROWS {
                let y = SIZE.y * row as f32 / ROWS as f32;
                let (outer, free) = edges(is_left, y);
                for (x, from) in [(outer, outer), (outer + (free - outer) * pull(open, y), free)] {
                    mesh.vertices.push(Vertex { pos: at(x, y), uv: pos2(from / SIZE.x, y / SIZE.y), color: tint });
                }
                if row > 0 {
                    let n = row * 2;
                    mesh.add_triangle(n - 2, n - 1, n);
                    mesh.add_triangle(n - 1, n, n + 1);
                }
            }
            mesh
        };
        let whole = |texture: &TextureHandle, moved: Vec2, tint: Color32| {
            painter.image(texture.id(), Rect::from_min_size(at(moved.x, moved.y), SIZE * scale), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tint);
        };
        painter.add(cloth(left, true));
        if let Some(moved) = llama {
            whole(face, moved, Color32::WHITE);
        }
        painter.add(cloth(right, false));
        whole(front, Vec2::ZERO, Color32::WHITE.gamma_multiply(1.0 - smooth((open - 0.3) / 0.62)));
    }
}

/// Where the llama stands `t` seconds after it starts to hide: a tiny dip back, then away
/// behind the right cloth. Before that it nods.
pub fn llama(t: f32, seconds: f32) -> Option<Vec2> {
    let h = t / 0.42;
    match h {
        ..=0.0 => {
            let nod = (seconds * 1.7).sin() * 1.6;
            Some(vec2(nod * 0.6, nod))
        }
        0.0..1.0 => Some(vec2(h * h * (2.2 * h - 1.2) * 250.0, 0.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_of_the_cloth_leads_and_the_hem_follows() {
        for y in [0.0, 700.0, 1440.0] {
            assert_eq!(pull(0.0, y), 1.0);
            assert!((pull(1.0, y) - 0.1).abs() < 1e-4);
        }
        assert!(pull(0.4, 0.0) < pull(0.4, 700.0) && pull(0.4, 700.0) < pull(0.4, 1440.0));
    }

    #[test]
    fn it_opens_only_onto_a_picture_people_were_waiting_for() {
        let here = || Curtain { since: Some(Instant::now()), ..Default::default() };
        // There before the lobby was seen, or on the way back from a film: shown at once.
        assert_eq!(here().opening(true, false, false), None);
        let mut covered = here();
        covered.opening(false, true, false);
        assert_eq!(covered.opening(true, false, false), None);
        // Arrived while the lobby was waiting: it opens.
        let mut waiting = here();
        assert_eq!(waiting.opening(false, false, false), None);
        assert!(waiting.opening(true, false, false).is_some_and(|t| t < 0.5));
        assert!(waiting.opening(true, false, false).is_some() && waiting.is_opening());
        // Another film was chosen: closed again, ready for its picture.
        assert_eq!(waiting.opening(false, false, false), None);
        assert!(!waiting.is_opening() && waiting.opening(true, false, false).is_some());
    }

    #[test]
    fn the_layers_unpack_to_one_size() {
        for bytes in LAYERS {
            assert_eq!(unpack(bytes).map(|p| p.size), Some([1920, 1080]));
        }
    }
}
