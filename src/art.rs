//! Pictures behind the screens: the lobby's backdrop, the doodle pattern behind the
//! identity page, and the TMDB mark.

use crate::curtain::{Curtain, llama, smooth};
use crate::ld::theme;
use crate::ld::tokens::color;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};
use std::time::Instant;

static DOODLE: &[u8] = include_bytes!("../assets/art/doodle.png");
static TMDB: &[u8] = include_bytes!("../assets/art/tmdb.png");

pub struct Art {
    textures: [Option<TextureHandle>; 2],
    pub curtain: Curtain,
    started: Instant,
    /// The identity page's grainy fade, for the window size it was made for.
    grain: Option<([usize; 2], TextureHandle)>,
}

impl Default for Art {
    fn default() -> Self {
        Self { textures: Default::default(), curtain: Curtain::default(), started: Instant::now(), grain: None }
    }
}

/// The fade under the colours, as grain: each point of the page goes dark at its own height,
/// so the colour thins out into scattered specks rather than a smooth wash.
fn grain_fade(w: usize, h: usize) -> egui::ColorImage {
    let night = crate::ld::tokens::color::NIGHT;
    let mut pixels = vec![Color32::TRANSPARENT; w * h];
    let mut seed: u32 = 0x9E37_79B9;
    for y in 0..h {
        let t = y as f32 / h.max(1) as f32;
        // Clear for the top fifth, then thinning out until solid night by 95%.
        let k = ((t - 0.2) / 0.75).clamp(0.0, 1.0);
        let level = k * k * (3.0 - 2.0 * k) * 1.3 - 0.15;
        for x in 0..w {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = seed as f32 / u32::MAX as f32;
            let a = ((level - n) / 0.22 + 0.5).clamp(0.0, 1.0);
            if a > 0.0 {
                pixels[y * w + x] = night.gamma_multiply(a);
            }
        }
    }
    egui::ColorImage { size: [w, h], pixels }
}

pub fn unpack(bytes: &[u8]) -> Option<egui::ColorImage> {
    let picture = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture))
}

pub fn mipmapped() -> TextureOptions {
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

/// The ground behind the lobby's pictures, a little darker than Night.
fn night(alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(8, 7, 11, (alpha * 255.0) as u8)
}

fn shade_from_below(painter: &Painter, rect: Rect) {
    gradient(painter, rect, &[(0.0, night(0.0)), (0.4, night(0.0)), (0.62, night(0.4)), (1.0, night(0.95))], false);
}

impl Art {
    /// Seconds since the app started, for slow looping motion.
    pub fn seconds(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn texture(&mut self, ctx: &egui::Context, which: usize) -> Option<TextureHandle> {
        if self.textures[which].is_none() {
            let (name, bytes, options) = match which {
                0 => ("doodle", DOODLE, TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..mipmapped() }),
                _ => ("tmdb", TMDB, mipmapped()),
            };
            self.textures[which] = unpack(bytes).map(|picture| ctx.load_texture(name, picture, options));
        }
        self.textures[which].clone()
    }

    /// Behind a room being found: the curtain closed, the llama looking through its gap until
    /// `hiding` (seconds since it started to slip away) says it is gone.
    pub fn closed_curtain(&mut self, painter: &Painter, rect: Rect, hiding: f32, reduced: bool) {
        self.curtain.load(painter.ctx());
        painter.rect_filled(rect, 0.0, night(1.0));
        let llama = if reduced { Some(Vec2::ZERO) } else { llama(hiding, self.seconds()) };
        self.curtain.paint(painter, rect, None, llama, reduced);
        shade_from_below(painter, rect);
    }

    /// Behind the lobby: the curtain until the film's own still is here, then the still,
    /// drifting slowly. Dark gradients keep the words readable. `covered`: the lobby itself is
    /// not to be seen yet, so a still that is here already needs no opening.
    pub fn lobby_backdrop(&mut self, painter: &Painter, rect: Rect, still: Option<&TextureHandle>, covered: bool, reduced: bool) {
        let ctx = painter.ctx().clone();
        painter.rect_filled(rect, 0.0, night(1.0));
        let opening = self.curtain.opening(still.is_some(), covered, reduced);
        if still.is_none() {
            self.curtain.load(&ctx);
        }
        // With less motion the curtain stays closed and the still fades in over it.
        if still.is_none() || (reduced && opening.is_some()) {
            self.curtain.paint(painter, rect, None, None, reduced);
        }
        if let Some(texture) = still {
            // 0 → 1 → 0 over a minute, easing at both ends, like the canvas's 30 s drift back and forth.
            let t = if reduced { 0.3 } else { 0.5 - 0.5 * (self.seconds() * std::f32::consts::TAU / 60.0).cos() };
            let (shown, veil, settling) = match opening {
                Some(age) if reduced => (smooth(age / 0.3), 0.0, 0.0),
                Some(age) => (smooth(age / 0.6), 0.62 * (1.0 - smooth((age / 1.7 - 0.1) / 0.7)), 0.04 * (1.0 - smooth(age / 3.0))),
                None => (1.0, 0.0, 0.0),
            };
            let size = texture.size_vec2();
            let frame = cover(rect, size.x / size.y.max(1.0));
            let origin = frame.min + frame.size() * vec2(0.7, 0.6);
            let scale = (1.04 + 0.08 * t) * (1.0 + settling);
            let frame = Rect::from_min_max(origin + (frame.min - origin) * scale, origin + (frame.max - origin) * scale).translate(vec2(-20.0 * t, 0.0));
            painter.image(texture.id(), frame, full_uv(), Color32::WHITE.gamma_multiply(shown));
            painter.rect_filled(rect, 0.0, night(veil));
            if opening.is_some() {
                if !reduced {
                    self.curtain.paint(painter, rect, opening, None, reduced);
                }
                ctx.request_repaint();
            } else if !reduced {
                // Slow enough that 20 frames a second looks smooth, and costs little.
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        // The canvas's two shades: from the left, where the words are, and from the bottom.
        gradient(painter, rect, &[(0.0, night(0.92)), (0.42, night(0.55)), (0.7, night(0.0)), (1.0, night(0.0))], true);
        shade_from_below(painter, rect);
    }

    /// The canvas's doodles (TV, popcorn, ticket, star, heart, play, llama), tilted, faint.
    pub fn doodles(&mut self, painter: &Painter, rect: Rect, alpha: f32) {
        let Some(tile) = self.texture(&painter.ctx().clone(), 0) else { return };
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
    /// Over the coloured doodles: the colour breaks up into grain going down the page, and is
    /// gone near the bottom. One grain per point, made again only when the window resizes.
    pub fn fade_in_grain(&mut self, painter: &Painter, rect: Rect, alpha: f32) {
        let size = [rect.width().round().max(1.0) as usize, rect.height().round().max(1.0) as usize];
        if self.grain.as_ref().is_none_or(|(s, _)| *s != size) {
            let texture = painter.ctx().load_texture("lamma-grain-fade", grain_fade(size[0], size[1]), TextureOptions::NEAREST);
            self.grain = Some((size, texture));
        }
        if let Some((_, texture)) = &self.grain {
            painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
        }
    }

    pub fn doodles_in_colour(&mut self, painter: &Painter, rect: Rect, alpha: f32, colours: [[f32; 3]; 3], drift: f32) {
        let tone = |c: [f32; 3], a: f32| Color32::from_rgba_unmultiplied(c[0] as u8, c[1] as u8, c[2] as u8, (a * alpha).clamp(0.0, 255.0) as u8);
        // The pools: the chosen colour in the middle of the screen, its neighbours towards the corners.
        let wander = |k: f32| Vec2::new((drift * 2.0 + k).cos(), (drift * 2.6 + k * 1.7).sin()) * 0.06;
        for (k, (at, size, c, a)) in [(Vec2::new(0.18, 0.22), 0.62, colours[0], 20.0), (Vec2::new(0.55, 0.52), 0.75, colours[1], 16.0), (Vec2::new(0.86, 0.80), 0.62, colours[2], 20.0)].into_iter().enumerate() {
            let at = at + wander(k as f32 * 2.1);
            glow(painter, rect.min + Vec2::new(at.x * rect.width(), at.y * rect.height()), rect.width() * size, tone(c, a));
        }
        let Some(tile) = self.texture(&painter.ctx().clone(), 0) else { return };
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
            if let Some(texture) = self.texture(ui.ctx(), 1) {
                ui.painter().image(texture.id(), mark, full_uv(), Color32::WHITE);
            }
            ui.label(egui::RichText::new(crate::tmdb::CREDIT).font(theme::body(12.0)).color(color::TEXT_3));
        });
    }
}
