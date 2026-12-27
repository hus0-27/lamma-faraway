//! The little landscapes that stand in for a film with no picture yet: a sky in one of four
//! moods, a pale sun and two hills. Shapes and colours are measured from the phone guides.

use crate::avatar::options;
use egui::{Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, TextureHandle, epaint::RectShape};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scene {
    Dusk,
    Night,
    Sea,
    Mauve,
}

/// The sky's colours: top left, a little past the middle, bottom right.
const fn sky(scene: Scene) -> [[f32; 3]; 3] {
    match scene {
        Scene::Dusk => [[58.0, 42.0, 122.0], [195.0, 71.0, 122.0], [185.0, 138.0, 72.0]],
        Scene::Night => [[22.0, 37.0, 68.0], [91.0, 47.0, 114.0], [176.0, 85.0, 45.0]],
        Scene::Sea => [[15.0, 58.0, 58.0], [31.0, 122.0, 108.0], [187.0, 157.0, 86.0]],
        Scene::Mauve => [[43.0, 35.0, 48.0], [107.0, 78.0, 113.0], [165.0, 128.0, 74.0]],
    }
}

/// Where the middle colour sits along the sky, and the sky's slant (160° as in CSS).
const MIDDLE: f32 = 0.55;
const SLANT: (f32, f32) = (0.342, 0.940);
/// The tops of the two hills from left to right, as a share of the height.
const FAR: [f32; 11] = [0.74, 0.693, 0.668, 0.658, 0.645, 0.62, 0.575, 0.54, 0.522, 0.527, 0.555];
const NEAR: [f32; 11] = [0.857, 0.828, 0.81, 0.802, 0.796, 0.788, 0.78, 0.766, 0.75, 0.733, 0.714];

fn hill(tops: &[f32; 11], x: f32) -> f32 {
    let at = x.clamp(0.0, 1.0) * 10.0;
    let i = (at as usize).min(9);
    let t = at - i as f32;
    let get = |n: isize| tops[(i as isize + n).clamp(0, 10) as usize];
    let (a, b, c, d) = (get(-1), get(0), get(1), get(2));
    // Catmull-Rom: a smooth line through the points.
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

impl Scene {
    /// The same title always gets the same scene.
    pub fn for_title(title: &str) -> Self {
        let sum = title.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
        [Scene::Dusk, Scene::Night, Scene::Sea, Scene::Mauve][(sum >> 5) as usize % 4]
    }

    pub fn image(self, size: [usize; 2]) -> ColorImage {
        let [w, h] = size.map(|s| s.max(1));
        let (fw, fh) = (w as f32, h as f32);
        let [top, middle, bottom] = sky(self);
        let length = fw * SLANT.0 + fh * SLANT.1;
        let mut pixels = Vec::with_capacity(w * h);
        let tops: Vec<(f32, f32)> = (0..w)
            .map(|x| {
                let u = (x as f32 + 0.5) / fw;
                (hill(&FAR, u) * fh, hill(&NEAR, u) * fh)
            })
            .collect();
        for y in 0..h {
            for (x, (far, near)) in tops.iter().enumerate() {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = ((px - fw / 2.0) * SLANT.0 + (py - fh / 2.0) * SLANT.1) / length + 0.5;
                let (a, b, t) = if t < MIDDLE {
                    (top, middle, t / MIDDLE)
                } else {
                    (middle, bottom, (t - MIDDLE) / (1.0 - MIDDLE))
                };
                let (dx, dy) = ((px / fw - 0.718) / 0.16, (py / fh - 0.271) / 0.1146);
                // How far inside the sun this pixel is, in pixels: one pixel of soft edge.
                let sun = ((1.0 - dx.hypot(dy)) * 0.1146 * fh + 0.5).clamp(0.0, 1.0) * 0.16;
                let shade = (1.0 - 0.2 * (py - far + 0.5).clamp(0.0, 1.0))
                    * (1.0 - 0.2 * (py - near + 0.5).clamp(0.0, 1.0));
                let mix = |i: usize| {
                    let c = a[i] + (b[i] - a[i]) * t;
                    ((c + (255.0 - c) * sun) * shade).round() as u8
                };
                pixels.push(Color32::from_rgb(mix(0), mix(1), mix(2)));
            }
        }
        ColorImage { size: [w, h], pixels }
    }
}

/// Keeps each scene as a texture, per size it is shown at.
#[derive(Default)]
pub struct Scenes {
    textures: HashMap<(Scene, [usize; 2]), TextureHandle>,
}

impl Scenes {
    pub fn paint(&mut self, p: &Painter, rect: Rect, corner: impl Into<CornerRadius>, scene: Scene) {
        let ppp = p.ctx().pixels_per_point();
        let size = [(rect.width() * ppp).round() as usize, (rect.height() * ppp).round() as usize];
        let texture = self.textures.entry((scene, size)).or_insert_with(|| {
            p.ctx().load_texture(format!("lamma-scene-{scene:?}"), scene.image(size), options())
        });
        p.add(RectShape::filled(rect, corner, Color32::WHITE).with_texture(
            texture.id(),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_keeps_its_scene_and_the_guides_titles_keep_theirs() {
        assert_eq!(Scene::for_title("Starfall Academy"), Scene::Dusk);
        assert_eq!(Scene::for_title("The Long Ridge"), Scene::Night);
        assert_eq!(Scene::for_title("Harbour Lights"), Scene::Sea);
        assert_eq!(Scene::Sea.image([148, 84]).pixels.len(), 148 * 84);
    }
}
