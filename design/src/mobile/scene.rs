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

// --- The ridge at dusk: behind the lobby when the film has no still of its own. Shapes and
// colours measured from the lobby guide, 360 by 300 points. ---

/// How far down (points), and the sky there.
const DUSK: [(f32, [f32; 3]); 12] = [
    (0.0, [18.0, 15.0, 42.0]),
    (24.0, [26.0, 18.0, 51.0]),
    (48.0, [36.0, 22.0, 61.0]),
    (72.0, [46.0, 28.0, 71.0]),
    (108.0, [65.0, 35.0, 89.0]),
    (144.0, [68.0, 36.0, 87.0]),
    (156.0, [72.0, 38.0, 82.0]),
    (168.0, [79.0, 41.0, 74.0]),
    (180.0, [84.0, 44.0, 67.0]),
    (192.0, [88.0, 46.0, 59.0]),
    (204.0, [89.0, 46.0, 52.0]),
    (228.0, [89.0, 47.0, 45.0]),
];
/// The glow of the sun: how far from its middle, and how much of it is left there.
const GLOW: [(f32, f32); 8] = [(0.0, 0.73), (25.0, 0.66), (40.0, 0.56), (52.0, 0.44), (62.0, 0.34), (72.0, 0.2), (86.0, 0.07), (108.0, 0.0)];
const SUN: ([f32; 2], [f32; 3]) = ([262.0, 206.0], [150.0, 132.0, 96.0]);
const STARS: [(f32, f32, f32); 5] = [(91.0, 26.5, 0.8), (197.5, 49.0, 0.6), (2.0, 57.5, 0.6), (144.0, 84.0, 0.5), (318.0, 22.0, 0.5)];
const RIDGES: [&[(f32, f32)]; 3] = [
    &[(0.0, 231.0), (69.0, 191.0), (144.5, 231.0), (206.5, 213.5), (286.5, 249.0), (360.0, 200.0)],
    &[(0.0, 252.0), (46.0, 266.0), (132.0, 250.0), (225.0, 275.0), (322.0, 248.5), (360.0, 256.0)],
    &[(0.0, 300.0), (110.0, 284.0), (230.0, 297.0), (290.0, 280.0), (360.0, 262.0)],
];
/// The far ridge pales towards its top; the nearer two sink into the night.
const FAR_TONES: [(f32, [f32; 3]); 5] = [(190.0, [76.0, 38.0, 62.0]), (204.0, [70.0, 36.0, 59.0]), (228.0, [59.0, 32.0, 49.0]), (252.0, [48.0, 27.0, 40.0]), (300.0, [26.0, 17.0, 30.0])];
const MID_TONES: [(f32, [f32; 3]); 3] = [(250.0, [27.0, 18.0, 32.0]), (276.0, [22.0, 15.0, 26.0]), (300.0, [14.0, 13.0, 18.0])];
const NEAR_TONES: [(f32, [f32; 3]); 2] = [(262.0, [17.0, 13.0, 21.0]), (300.0, [14.0, 13.0, 18.0])];
/// The llama looking out over it.
const LLAMA: [(f32, f32); 15] = [(324.5, 272.0), (324.2, 250.0), (325.8, 241.0), (325.8, 234.0), (327.5, 230.5), (329.6, 237.0), (331.8, 237.0), (333.6, 230.0), (335.3, 235.0), (335.2, 239.0), (342.5, 243.0), (343.8, 245.6), (342.4, 247.6), (335.2, 249.5), (336.0, 272.0)];

fn along<const N: usize>(steps: &[(f32, [f32; N])], at: f32) -> [f32; N] {
    let next = steps.iter().position(|s| s.0 >= at).unwrap_or(steps.len() - 1).max(1);
    let ((a, from), (b, to)) = (steps[next - 1], steps[next]);
    let t = ((at - a) / (b - a)).clamp(0.0, 1.0);
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t)
}

fn height(line: &[(f32, f32)], x: f32) -> f32 {
    let next = line.iter().position(|p| p.0 >= x).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (line[next - 1], line[next]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

fn inside(shape: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut odd = false;
    let mut last = shape[shape.len() - 1];
    for &now in shape {
        if (now.1 > y) != (last.1 > y) && x < (last.0 - now.0) * (y - now.1) / (last.1 - now.1) + now.0 {
            odd = !odd;
        }
        last = now;
    }
    odd
}

/// The ridge, `w` pixels wide and five sixths as tall.
pub fn ridge(w: usize) -> ColorImage {
    let w = w.max(6);
    let h = w * 5 / 6;
    let pt = 360.0 / w as f32;
    let glow: [(f32, [f32; 1]); 8] = GLOW.map(|(d, a)| (d, [a]));
    let lines: Vec<[f32; 3]> = (0..w).map(|x| RIDGES.map(|r| height(r, (x as f32 + 0.5) * pt))).collect();
    let mut pixels = Vec::with_capacity(w * h);
    for row in 0..h {
        let y = (row as f32 + 0.5) * pt;
        let (sky, far, mid, near) = (along(&DUSK, y), along(&FAR_TONES, y), along(&MID_TONES, y), along(&NEAR_TONES, y));
        for (column, tops) in lines.iter().enumerate() {
            let x = (column as f32 + 0.5) * pt;
            let mut c = sky;
            let mut over = |tone: [f32; 3], a: f32| (0..3).for_each(|i| c[i] += (tone[i] - c[i]) * a);
            let d = (x - SUN.0[0]).hypot(y - SUN.0[1]);
            over(SUN.1, along(&glow, d)[0]);
            for (sx, sy, r) in STARS {
                over([200.0, 196.0, 210.0], ((r - (x - sx).hypot(y - sy)) / pt + 0.5).clamp(0.0, 1.0));
            }
            // One pixel of soft edge along each ridge.
            let cover = |top: f32| ((y - top) / pt + 0.5).clamp(0.0, 1.0);
            over(far, cover(tops[0]));
            over(mid, cover(tops[1]));
            if (323.0..345.0).contains(&x) && y > 229.0 {
                let hits = (0..16).filter(|i| inside(&LLAMA, x + (f32::from(*i as u8 % 4) - 1.5) / 4.0 * pt, y + (f32::from(*i as u8 / 4) - 1.5) / 4.0 * pt)).count();
                over([16.0, 12.0, 21.0], hits as f32 / 16.0);
            }
            over(near, cover(tops[2]));
            pixels.push(Color32::from_rgb(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8));
        }
    }
    ColorImage { size: [w, h], pixels }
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

    #[test]
    fn the_ridge_is_the_guides() {
        let image = ridge(720);
        assert_eq!(image.size, [720, 600]);
        let near = |x: usize, y: usize, want: [u8; 3]| {
            let got = image.pixels[y * 2 * 720 + x * 2].to_array();
            assert!((0..3).all(|i| got[i].abs_diff(want[i]) <= 12), "{x},{y}: {got:?}, not {want:?}");
        };
        // Points picked from screen-2a-lobby.png.
        near(8, 60, [41, 24, 65]);
        near(180, 132, [67, 36, 87]);
        near(8, 204, [89, 46, 52]);
        near(260, 200, [130, 112, 85]);
        near(264, 160, [112, 75, 82]);
        near(180, 240, [55, 32, 46]);
        near(180, 276, [22, 15, 26]);
    }
}
