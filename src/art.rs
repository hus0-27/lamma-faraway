//! Pictures from the design canvas: the sunset behind the lobby (in layers, so
//! it can drift), the doodle pattern behind the identity page, and the TMDB mark.

use crate::ld::theme;
use crate::ld::tokens::color;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};
use std::time::Instant;

static SKY: &[u8] = include_bytes!("../assets/art/lobby-sky.webp");
static FAR: &[u8] = include_bytes!("../assets/art/lobby-far.webp");
static MID: &[u8] = include_bytes!("../assets/art/lobby-mid.webp");
static NEAR: &[u8] = include_bytes!("../assets/art/lobby-near.webp");
static DOODLE: &[u8] = include_bytes!("../assets/art/doodle.png");
static TMDB: &[u8] = include_bytes!("../assets/art/tmdb.png");

/// Where each mountain layer starts, as a share of the 1080 px-high scene.
const FAR_TOP: f32 = 573.0 / 1080.0;
const MID_TOP: f32 = 720.0 / 1080.0;
const NEAR_TOP: f32 = 690.0 / 1080.0;
/// Stars from the canvas, in the scene's 1440 × 810 coordinates, with a few more.
const STARS: [(f32, f32, f32); 12] = [(140.0, 70.0, 1.4), (320.0, 130.0, 1.0), (520.0, 60.0, 1.6), (760.0, 110.0, 1.1), (1010.0, 50.0, 1.4), (1220.0, 140.0, 1.0), (1360.0, 80.0, 1.5), (640.0, 190.0, 0.9), (60.0, 180.0, 1.1), (420.0, 230.0, 0.8), (1120.0, 220.0, 1.0), (880.0, 30.0, 1.2)];

pub struct Art {
    textures: [Option<TextureHandle>; 6],
    started: Instant,
    /// A faint black-and-white contour map, made once (identity page).
    map: Option<TextureHandle>,
}

impl Default for Art {
    fn default() -> Self {
        Self { textures: Default::default(), started: Instant::now(), map: None }
    }
}

/// Smooth value noise that wraps every `period` cells, so the map tiles without seams.
fn value_noise(x: f32, y: f32, period: i32) -> f32 {
    let hash = |i: i32, j: i32| {
        let (i, j) = (i.rem_euclid(period) as u32, j.rem_euclid(period) as u32);
        let mut h = i.wrapping_mul(374_761_393) ^ j.wrapping_mul(668_265_263) ^ 0x5bd1_e995;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fy));
    let top = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let bottom = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    top + (bottom - top) * v
}

/// A tiling contour map: thin pale lines where the land crosses each height, a little grain.
fn contour_map(side: usize) -> egui::ColorImage {
    let mut pixels = vec![Color32::TRANSPARENT; side * side];
    let cells = 6.0;
    for y in 0..side {
        for x in 0..side {
            let (px, py) = (x as f32 / side as f32 * cells, y as f32 / side as f32 * cells);
            let mut h = 0.0;
            let mut amp = 1.0;
            let mut freq = 1.0;
            for _ in 0..4 {
                h += amp * value_noise(px * freq, py * freq, (cells * freq) as i32);
                amp *= 0.5;
                freq *= 2.0;
            }
            let levels = h * 9.0;
            let d = (levels - levels.round()).abs();
            // Every fifth line a little stronger, as on a real map.
            let major = (levels.round() as i32).rem_euclid(5) == 0;
            let width = if major { 0.07 } else { 0.045 };
            let line = (1.0 - d / width).clamp(0.0, 1.0);
            let grain = value_noise(x as f32 * 0.9, y as f32 * 0.9, (side as f32 * 0.9) as i32) * 0.25;
            let a = (line * if major { 255.0 } else { 170.0 } + grain * 60.0).min(255.0) as u8;
            pixels[y * side + x] = Color32::from_white_alpha(a);
        }
    }
    egui::ColorImage { size: [side, side], pixels }
}

fn load(ctx: &egui::Context, name: &str, bytes: &[u8], options: TextureOptions) -> Option<TextureHandle> {
    let picture = image::load_from_memory(bytes).ok()?.to_rgba8();
    let pixels = egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture);
    Some(ctx.load_texture(name, pixels, options))
}

fn smooth() -> TextureOptions {
    TextureOptions { magnification: egui::TextureFilter::Linear, minification: egui::TextureFilter::Linear, wrap_mode: egui::TextureWrapMode::ClampToEdge, mipmap_mode: Some(egui::TextureFilter::Linear) }
}

/// A rectangle shaded from one colour to the next along y (or x), through `stops` (share, colour).
pub fn gradient(painter: &Painter, rect: Rect, stops: &[(f32, Color32)], across: bool) {
    let mut mesh = Mesh::default();
    for (i, (at, colour)) in stops.iter().enumerate() {
        let (a, b) = if across {
            (pos2(rect.left() + rect.width() * at, rect.top()), pos2(rect.left() + rect.width() * at, rect.bottom()))
        } else {
            (pos2(rect.left(), rect.top() + rect.height() * at), pos2(rect.right(), rect.top() + rect.height() * at))
        };
        mesh.colored_vertex(a, *colour);
        mesh.colored_vertex(b, *colour);
        if i > 0 {
            let n = (i as u32) * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(mesh);
}

/// A soft round glow: `colour` in the middle, fading to nothing at `radius`.
fn glow(painter: &Painter, centre: Pos2, radius: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    let steps = 48;
    for i in 0..=steps {
        let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(centre + radius * Vec2::angled(angle), Color32::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(mesh);
}

/// Smallest rectangle of `aspect` that covers `area`, centred.
fn cover(area: Rect, aspect: f32) -> Rect {
    let size = if area.width() / area.height() > aspect { vec2(area.width(), area.width() / aspect) } else { vec2(area.height() * aspect, area.height()) };
    Rect::from_center_size(area.center(), size)
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

impl Art {
    /// Seconds since the app started, for slow looping motion.
    pub fn seconds(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn texture(&mut self, ctx: &egui::Context, which: usize) -> Option<TextureHandle> {
        if self.textures[which].is_none() {
            let (name, bytes, options) = match which {
                0 => ("lobby-sky", SKY, smooth()),
                1 => ("lobby-far", FAR, smooth()),
                2 => ("lobby-mid", MID, smooth()),
                3 => ("lobby-near", NEAR, smooth()),
                4 => ("doodle", DOODLE, TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..smooth() }),
                _ => ("tmdb", TMDB, smooth()),
            };
            self.textures[which] = load(ctx, name, bytes, options);
        }
        self.textures[which].clone()
    }

    /// Behind the lobby: the film's own still drifting slowly, or else the canvas's
    /// sunset in layers that move at different speeds. Dark gradients keep the words readable.
    pub fn lobby_backdrop(&mut self, painter: &Painter, rect: Rect, still: Option<&TextureHandle>, reduced: bool) {
        let ctx = painter.ctx().clone();
        let seconds = self.started.elapsed().as_secs_f32();
        // 0 → 1 → 0 over a minute, easing at both ends, like the canvas's 30 s drift back and forth.
        let t = if reduced { 0.3 } else { 0.5 - 0.5 * (seconds * std::f32::consts::TAU / 60.0).cos() };
        let zoom = |r: Rect, scale: f32, dx: f32| {
            let origin = pos2(r.left() + r.width() * 0.7, r.top() + r.height() * 0.6);
            Rect::from_min_max(origin + (r.min - origin) * scale, origin + (r.max - origin) * scale).translate(vec2(dx, 0.0))
        };
        painter.rect_filled(rect, 0.0, Color32::from_rgb(8, 7, 11));
        match still {
            Some(texture) => {
                let size = texture.size_vec2();
                let frame = zoom(cover(rect, size.x / size.y.max(1.0)), 1.04 + 0.08 * t, -20.0 * t);
                painter.image(texture.id(), frame, full_uv(), Color32::WHITE);
            }
            None => {
                let scene = zoom(cover(rect, 16.0 / 9.0), 1.04 + 0.05 * t, 0.0);
                let at = |x: f32, y: f32| pos2(scene.left() + scene.width() * x / 1440.0, scene.top() + scene.height() * y / 810.0);
                if let Some(sky) = self.texture(&ctx, 0) {
                    painter.image(sky.id(), scene, full_uv(), Color32::WHITE);
                }
                // The sun breathes a little, like the canvas's pulse.
                let breath = if reduced { 0.5 } else { 0.5 + 0.5 * (seconds * std::f32::consts::TAU / 7.0).sin() };
                glow(painter, at(900.0, 560.0), scene.height() * (0.36 + 0.02 * breath), Color32::from_rgba_unmultiplied(255, 214, 140, (26.0 + 18.0 * breath) as u8));
                for (i, (x, y, r)) in STARS.iter().enumerate() {
                    let twinkle = if reduced { 0.7 } else { 0.45 + 0.55 * (seconds * (0.7 + 0.13 * i as f32) + i as f32 * 1.7).sin().abs() };
                    painter.circle_filled(at(*x, *y), r * scene.height() / 810.0 * 1.2, Color32::from_white_alpha((200.0 * twinkle) as u8));
                }
                // Nearer hills slide further: a slow parallax.
                for (which, top, shift) in [(1, FAR_TOP, -8.0), (2, MID_TOP, -18.0), (3, NEAR_TOP, -30.0)] {
                    if let Some(layer) = self.texture(&ctx, which) {
                        let size = layer.size_vec2();
                        let height = scene.height() * size.y / 1080.0;
                        let place = Rect::from_min_size(pos2(scene.left(), scene.top() + scene.height() * top), vec2(scene.width(), height));
                        painter.image(layer.id(), place.translate(vec2(shift * t, 0.0)).expand2(vec2(32.0, 0.0)), full_uv(), Color32::WHITE);
                    }
                }
            }
        }
        // The canvas's two shades: from the left, where the words are, and from the bottom.
        let night = |a: f32| Color32::from_rgba_unmultiplied(8, 7, 11, (a * 255.0) as u8);
        gradient(painter, rect, &[(0.0, night(0.92)), (0.42, night(0.55)), (0.7, night(0.0)), (1.0, night(0.0))], true);
        gradient(painter, rect, &[(0.0, night(0.0)), (0.4, night(0.0)), (0.62, night(0.4)), (1.0, night(0.95))], false);
        if !reduced {
            // Slow enough that 20 frames a second looks smooth, and costs little.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// The canvas's doodles (TV, popcorn, ticket, star, heart, play, llama), tilted, faint.
    pub fn doodles(&mut self, painter: &Painter, rect: Rect, alpha: f32) {
        let Some(tile) = self.texture(&painter.ctx().clone(), 4) else { return };
        let (sin, cos) = (12.0_f32).to_radians().sin_cos();
        // The tile is a 4 × 4 grid of doodles, one per cell and none touching; a cell is 54
        // points wide on screen, so there are many small ones.
        let uv = |p: Pos2| pos2((p.x * cos - p.y * sin) / 216.0, (p.x * sin + p.y * cos) / 216.0);
        let tint = Color32::from_white_alpha((20.0 * alpha) as u8);
        let mut mesh = Mesh::with_texture(tile.id());
        for corner in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()] {
            mesh.vertices.push(egui::epaint::Vertex { pos: corner, uv: uv(corner), color: tint });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(mesh);
    }

    /// The doodles in three colours that flow into each other across the screen and drift
    /// slowly: `colours` is the one to the left, the chosen one, and the one to the right.
    /// Soft pools of the same colours glow behind them.
    /// Over the coloured doodles: they fade from full at the top to nothing near the bottom,
    /// and a faint black-and-white map shows through where they have gone.
    pub fn fade_to_map(&mut self, painter: &Painter, rect: Rect, alpha: f32) {
        let ground = crate::ld::tokens::color::NIGHT;
        let mut mesh = egui::Mesh::default();
        let steps = 24;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let y = rect.top() + rect.height() * t;
            // Clear for the top third, then easing to solid night by 90%.
            let k = ((t - 0.3) / 0.6).clamp(0.0, 1.0);
            let a = k * k * (3.0 - 2.0 * k);
            let c = ground.gamma_multiply(a * alpha);
            mesh.colored_vertex(pos2(rect.left(), y), c);
            mesh.colored_vertex(pos2(rect.right(), y), c);
            if i > 0 {
                let n = (i * 2) as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n + 1, n);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        let ctx = painter.ctx();
        let map = self.map.get_or_insert_with(|| {
            let options = TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
            ctx.load_texture("lamma-map", contour_map(512), options)
        });
        // The map rises out of the dark: nothing at the top, faint at the bottom.
        let tile = 620.0;
        let uv = |p: egui::Pos2| pos2((p.x - rect.left()) / tile, (p.y - rect.top()) / tile);
        let mut mesh = egui::Mesh::with_texture(map.id());
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let y = rect.top() + rect.height() * t;
            let k = ((t - 0.25) / 0.75).clamp(0.0, 1.0);
            let c = Color32::from_white_alpha((k * 30.0 * alpha) as u8);
            let (l, r) = (pos2(rect.left(), y), pos2(rect.right(), y));
            mesh.vertices.push(egui::epaint::Vertex { pos: l, uv: uv(l), color: c });
            mesh.vertices.push(egui::epaint::Vertex { pos: r, uv: uv(r), color: c });
            if i > 0 {
                let n = (i * 2) as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n + 1, n);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }

    pub fn doodles_in_colour(&mut self, painter: &Painter, rect: Rect, alpha: f32, colours: [[f32; 3]; 3], drift: f32) {
        let tone = |c: [f32; 3], a: f32| Color32::from_rgba_unmultiplied(c[0] as u8, c[1] as u8, c[2] as u8, (a * alpha).clamp(0.0, 255.0) as u8);
        // The pools: the chosen colour in the middle of the screen, its neighbours towards the corners.
        let wander = |k: f32| Vec2::new((drift * 2.0 + k).cos(), (drift * 2.6 + k * 1.7).sin()) * 0.06;
        for (k, (at, size, c, a)) in [(Vec2::new(0.18, 0.22), 0.62, colours[0], 20.0), (Vec2::new(0.55, 0.52), 0.75, colours[1], 16.0), (Vec2::new(0.86, 0.80), 0.62, colours[2], 20.0)].into_iter().enumerate() {
            let at = at + wander(k as f32 * 2.1);
            glow(painter, rect.min + Vec2::new(at.x * rect.width(), at.y * rect.height()), rect.width() * size, tone(c, a));
        }
        let Some(tile) = self.texture(&painter.ctx().clone(), 4) else { return };
        let (sin, cos) = (12.0_f32).to_radians().sin_cos();
        let uv = |p: Pos2| pos2((p.x * cos - p.y * sin) / 216.0, (p.x * sin + p.y * cos) / 216.0);
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        // A grid fine enough for the colour to change smoothly from doodle to doodle.
        let (cols, rows) = (28_usize, 18_usize);
        let mut mesh = Mesh::with_texture(tile.id());
        for row in 0..=rows {
            for col in 0..=cols {
                let (fx, fy) = (col as f32 / cols as f32, row as f32 / rows as f32);
                let p = pos2(rect.left() + rect.width() * fx, rect.top() + rect.height() * fy);
                // Left colour, chosen colour, right colour along a slanted line that slowly moves.
                let along = ((fx * 0.85 + fy * 0.45 + drift) * std::f32::consts::TAU * 0.5).sin() * 0.5 + 0.5;
                let colour = if along < 0.5 { mix(colours[0], colours[1], along * 2.0) } else { mix(colours[1], colours[2], along * 2.0 - 1.0) };
                // A slow shimmer, so the page is never quite still.
                let shimmer = 0.78 + 0.22 * ((fx * 9.0 - fy * 6.0 + drift * 40.0).sin() * 0.5 + 0.5);
                mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: uv(p), color: tone(colour, 92.0 * shimmer) });
            }
        }
        let stride = (cols + 1) as u32;
        for row in 0..rows as u32 {
            for col in 0..cols as u32 {
                let i = row * stride + col;
                mesh.add_triangle(i, i + 1, i + stride + 1);
                mesh.add_triangle(i, i + stride + 1, i + stride);
            }
        }
        painter.add(mesh);
    }

    /// The TMDB mark with the words TMDB asks for, as a footer line.
    pub fn tmdb_credit(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
            if let Some(texture) = self.texture(ui.ctx(), 5) {
                ui.painter().image(texture.id(), mark, full_uv(), Color32::WHITE);
            }
            ui.label(egui::RichText::new(crate::tmdb::CREDIT).font(theme::body(12.0)).color(color::TEXT_3));
        });
    }
}
