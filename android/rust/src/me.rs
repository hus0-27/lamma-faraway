//! Who you are to your friends: name, character, colour and face, over your own colours.

use crate::app::App;
use crate::field::Writing;
use crate::home::line;
use egui::epaint::Vertex;
use egui::{Align2, Color32, ColorImage, Mesh, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_design::avatar::Source;
use lamma_design::identity::{Badge, Character, Face, Identity};
use lamma_design::mobile::tokens::{EDGE, text};
use lamma_design::{theme, tokens::color, tokens::radius};
use std::time::{Duration, Instant};

static DOODLE: &[u8] = include_bytes!("../../../assets/art/doodle.png");
const CELL: f32 = 52.0;
const ROW: f32 = 60.0;

type Rgb = [f32; 3];

pub struct Me {
    pub open: bool,
    /// The name while it is being typed.
    name: Option<String>,
    /// The three colours of the doodles, on their way to the chosen ones.
    tint: Option<[Rgb; 3]>,
    doodle: Option<TextureHandle>,
    grain: Option<([usize; 2], TextureHandle)>,
    since: Instant,
}

impl Default for Me {
    fn default() -> Self {
        Self { open: false, name: None, tint: None, doodle: None, grain: None, since: Instant::now() }
    }
}

impl Me {
    /// The pictures went with the drawing surface.
    pub fn pictures_lost(&mut self) {
        (self.doodle, self.grain) = (None, None);
    }
}

/// How dark one grain is. `t` runs down the page, `n` is that grain's own luck: each goes dark
/// at its own height, so the colour thins out into specks. The desktop's rule (`src/art.rs`).
fn dark(t: f32, n: f32) -> f32 {
    // Clear for the top fifth, solid night by 95%.
    let k = ((t - 0.2) / 0.75).clamp(0.0, 1.0);
    let level = k * k * (3.0 - 2.0 * k) * 1.3 - 0.15;
    ((level - n) / 0.22 + 0.5).clamp(0.0, 1.0)
}

/// One grain for each point of the page.
fn grain(w: usize, h: usize) -> ColorImage {
    let mut seed: u32 = 0x9E37_79B9;
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for _ in 0..w {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            pixels.push(color::NIGHT.gamma_multiply(dark(y as f32 / h.max(1) as f32, seed as f32 / u32::MAX as f32)));
        }
    }
    ColorImage { size: [w, h], pixels }
}

/// The chosen colour between its two neighbours in the row of colours.
fn trio(badge: Badge) -> [Rgb; 3] {
    let all = Badge::ALL;
    let at = all.iter().position(|b| *b == badge).unwrap_or(0);
    [at + all.len() - 1, at, at + 1].map(|i| {
        let c = all[i % all.len()].color();
        [c.r(), c.g(), c.b()].map(f32::from)
    })
}

fn tone(c: Rgb, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0] as u8, c[1] as u8, c[2] as u8, a.clamp(0.0, 255.0) as u8)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A soft round light, gone at `radius`.
fn glow(p: &Painter, centre: Pos2, radius: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    for i in 0..=48u32 {
        mesh.colored_vertex(centre + radius * Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU), Color32::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(mesh);
}

/// The doodles in three colours that flow into each other and drift, as on the desktop.
fn doodles(p: &Painter, rect: Rect, tile: &TextureHandle, colours: [Rgb; 3], drift: f32, alpha: f32) {
    let pools = [(vec2(0.18, 0.22), 0.62, colours[0], 20.0), (vec2(0.55, 0.52), 0.75, colours[1], 16.0), (vec2(0.86, 0.80), 0.62, colours[2], 20.0)];
    for (k, (at, size, c, a)) in pools.into_iter().enumerate() {
        let k = k as f32 * 2.1;
        let at = at + vec2((drift * 2.0 + k).cos(), (drift * 2.6 + k * 1.7).sin()) * 0.06;
        glow(p, rect.min + at * rect.size(), rect.width() * size, tone(c, a * alpha));
    }
    let (sin, cos) = 12.0_f32.to_radians().sin_cos();
    let (cols, rows) = (18u32, 28u32);
    let mut mesh = Mesh::with_texture(tile.id());
    for row in 0..=rows {
        for col in 0..=cols {
            let (fx, fy) = (col as f32 / cols as f32, row as f32 / rows as f32);
            let pos = rect.min + vec2(fx, fy) * rect.size();
            let along = ((fx * 0.85 + fy * 0.45 + drift) * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let colour = if along < 0.5 { mix(colours[0], colours[1], along * 2.0) } else { mix(colours[1], colours[2], along * 2.0 - 1.0) };
            let shimmer = 0.78 + 0.22 * ((fx * 9.0 - fy * 6.0 + drift * 40.0).sin() * 0.5 + 0.5);
            let uv = pos2((pos.x * cos - pos.y * sin) / 216.0, (pos.x * sin + pos.y * cos) / 216.0);
            mesh.vertices.push(Vertex { pos, uv, color: tone(colour, 92.0 * shimmer * alpha) });
            if row < rows && col < cols {
                let (i, below) = (row * (cols + 1) + col, (row + 1) * (cols + 1) + col);
                mesh.add_triangle(i, i + 1, below + 1);
                mesh.add_triangle(i, below + 1, below);
            }
        }
    }
    p.add(mesh);
}

impl App {
    pub fn open_me(&mut self) {
        self.typing.close(&mut self.asks);
        self.me.open = true;
        self.me.since = Instant::now();
    }

    pub fn close_me(&mut self) {
        self.typing.close(&mut self.asks);
        self.keep_my_name();
        self.me.open = false;
    }

    fn keep_my_name(&mut self) {
        if let Some(name) = self.me.name.take() {
            self.rename(&name);
        }
    }

    /// Friends see the new name at once; an empty one changes nothing.
    pub fn rename(&mut self, name: &str) {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() || name == self.session.prefs.name {
            return;
        }
        self.session.name = name.clone();
        self.session.prefs.name = name;
        self.session.save_prefs();
        if self.session.in_room() {
            self.session.send_presence();
        }
    }

    fn my_ground(&mut self, ui: &Ui, screen: Rect) {
        let (ctx, p) = (ui.ctx(), ui.painter());
        let still = self.motion.reduced;
        let age = self.me.since.elapsed().as_secs_f32();
        let alpha = if still { 1.0 } else { (age / 0.25).min(1.0) };
        let want = trio(self.session.my_identity().badge);
        let step = if still { 1.0 } else { 1.0 - (-ctx.input(|i| i.stable_dt).min(0.1) * 5.0).exp() };
        let now = self.me.tint.unwrap_or(want);
        let now: [Rgb; 3] = std::array::from_fn(|i| mix(now[i], want[i], step));
        self.me.tint = Some(now);
        let tile = self.me.doodle.get_or_insert_with(|| {
            let picture = image::load_from_memory(DOODLE).map(|i| i.to_rgba8()).unwrap_or_default();
            let options = TextureOptions { wrap_mode: TextureWrapMode::Repeat, mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
            ctx.load_texture("doodle", ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture), options)
        });
        doodles(p, screen, tile, now, if still { 0.0 } else { age * 0.012 }, alpha);
        let size = [screen.width().round().max(1.0) as usize, screen.height().round().max(1.0) as usize];
        if self.me.grain.as_ref().is_none_or(|(s, _)| *s != size) {
            self.me.grain = Some((size, ctx.load_texture("grain", grain(size[0], size[1]), TextureOptions::NEAREST)));
        }
        if let Some((_, specks)) = &self.me.grain {
            p.image(specks.id(), screen, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        let moving = alpha < 1.0 || now.iter().flatten().zip(want.iter().flatten()).any(|(a, b)| (a - b).abs() > 0.5);
        if moving {
            ctx.request_repaint();
        } else if !still {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    pub fn me_screen(&mut self, ui: &mut Ui, screen: Rect, safe: Rect) {
        self.my_ground(ui, screen);
        // Sideways the column stays as wide as a phone held upright.
        let width = safe.width().min(400.0);
        let page = Rect::from_min_max(pos2(safe.center().x - width / 2.0, safe.top()), pos2(safe.center().x + width / 2.0, screen.bottom()));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(page));
        inside.set_clip_rect(screen);
        ScrollArea::vertical().id_salt("me").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut inside, |ui| {
            let start = ui.cursor().min;
            let end = self.me_rows(ui, Rect::from_min_max(pos2(page.left() + EDGE, start.y), pos2(page.right() - EDGE, start.y)));
            ui.allocate_rect(Rect::from_min_max(start, pos2(page.right(), end + 24.0 + screen.bottom() - safe.bottom())), Sense::hover());
        });
    }

    fn me_rows(&mut self, ui: &mut Ui, at: Rect) -> f32 {
        let p = ui.painter().clone();
        let (left, right, top) = (at.left(), at.right(), at.top());
        let wish = self.session.prefs.identity;
        let shown = self.session.my_identity();
        let mut pick = wish;
        let me = self.session.my_key();
        let others: Vec<(Identity, String)> = self.session.members.iter().filter(|(id, m)| m.fresh() && **id != me).map(|(id, m)| (self.session.identity_of(id), m.name.clone())).collect();

        p.text(pos2(left, top + 21.0), Align2::LEFT_CENTER, "You", theme::semibold(text::HEADLINE), color::WOOL);
        let done = Rect::from_min_max(pos2(right - 66.0, top + 1.0), pos2(right, top + 41.0));
        let resp = ui.interact(done.expand(4.0), ui.id().with("me-done"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Done"));
        p.rect_filled(done.shrink(if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 }), radius::PILL, color::AMBER);
        p.text(done.center(), Align2::CENTER_CENTER, "Done", theme::semibold(text::SMALL), color::INK);
        if resp.clicked() {
            self.close_me();
        }

        // --- As friends see you ---
        let middle = at.center().x;
        self.avatars.paint_identity(&p, Rect::from_center_size(pos2(middle, top + 97.0), Vec2::splat(85.0)), &shown);
        let box_ = Rect::from_center_size(pos2(middle, top + 166.0), vec2(220.0, 44.0));
        if let Some(mut name) = self.me.name.take() {
            let (sent, open) = self.typing.boxed(ui, &mut self.asks, box_, "my-name", &mut name, "Your name", Writing::Name);
            self.me.name = Some(name);
            if sent || !open {
                self.typing.close(&mut self.asks);
                self.keep_my_name();
            }
        } else {
            let resp = ui.interact(box_, ui.id().with("rename"), Sense::click());
            let named = !self.session.prefs.name.is_empty();
            let words = if named { self.session.name.clone() } else { "What's your name?".into() };
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{words}. Change your name")));
            let words = line(&p, &words, theme::semibold(20.0), if named { color::WOOL } else { color::AMBER }, right - left - 60.0);
            p.galley(pos2(middle - words.size().x / 2.0, top + 165.0 - words.size().y / 2.0), words.clone(), color::WOOL);
            if named {
                // Underlined with dots: it can be changed.
                let y = top + 166.0 + words.size().y / 2.0;
                p.add(egui::Shape::dotted_line(&[pos2(middle - words.size().x / 2.0, y), pos2(middle + words.size().x / 2.0, y)], color::TEXT_3, 4.0, 0.8));
            }
            if resp.clicked() {
                self.me.name = Some(self.session.prefs.name.clone());
                self.typing.open("my-name");
            }
        }
        p.text(pos2(middle, top + 190.0), Align2::CENTER_CENTER, shown.describe(), theme::body(13.0), color::TEXT_3);

        // --- Character ---
        let strict = self.session.room.one_character;
        p.text(pos2(left, top + 221.0), Align2::LEFT_CENTER, "Character", theme::semibold(15.0), color::WOOL);
        let adjusted = shown != wish;
        let holder = |found: &dyn Fn(&Identity) -> bool| others.iter().find(|(i, _)| found(i)).map(|(_, n)| n.clone());
        let (words, tint) = if adjusted && shown.character != wish.character {
            (format!("{} is taken here, so you are {} in this room.", wish.character.label(), shown.character.label()), color::WARN)
        } else if adjusted {
            (format!("{} is taken here, so you are {} in this room.", wish.badge.label(), shown.badge.label().to_lowercase()), color::WARN)
        } else if !self.session.in_room() {
            ("Friends see this in every room you join.".into(), color::TEXT_3)
        } else if strict {
            ("One per person in this room. Dimmed ones are taken.".into(), color::TEXT_3)
        } else {
            ("Friends in this room see it change at once.".into(), color::TEXT_3)
        };
        let words = line(&p, &words, theme::body(12.5), tint, right - left);
        p.galley(pos2(left, top + 242.0 - words.size().y / 2.0), words, tint);
        let y = top + 259.0;
        let step = (right - left - CELL) / 4.0;
        for (i, character) in Character::ALL.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(left + step * (i % 5) as f32, y + ROW * (i / 5) as f32), Vec2::splat(CELL));
            let taker = holder(&|o| o.character == *character);
            let free = !strict || taker.is_none();
            let on = wish.character == *character;
            if tile(ui, cell, on, free, character.label(), taker.as_deref()) {
                pick.character = *character;
            }
            let dim = if free { 1.0 } else { 0.3 };
            self.avatars.paint(&p, cell.shrink(5.0), *character, Face::Happy, None, Source::Auto, Color32::WHITE.gamma_multiply(dim));
            if let Some(name) = taker {
                let name = line(&p, &name, theme::body(10.5), color::TEXT_2, CELL - 12.0);
                let tag = Rect::from_min_max(cell.right_bottom() - name.size() - vec2(12.0, 5.0), cell.right_bottom());
                p.rect_filled(tag, radius::PILL, color::NIGHT);
                p.rect_stroke(tag, radius::PILL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
                p.galley(tag.center() - name.size() / 2.0, name, color::TEXT_2);
            }
        }

        // --- Colour: each belongs to one person while there are enough to go round ---
        let y = y + ROW * Character::ALL.len().div_ceil(5) as f32;
        p.text(pos2(left, y + 15.0), Align2::LEFT_CENTER, "Colour", theme::semibold(15.0), color::WOOL);
        let enough = others.len() < Badge::ALL.len();
        let y = y + 34.0;
        for (i, badge) in Badge::ALL.iter().enumerate() {
            let centre = pos2(left + step * (i % 5) as f32 + CELL / 2.0, y + 26.0 + 56.0 * (i / 5) as f32);
            let taker = others.iter().find(|(o, _)| o.badge == *badge);
            let free = !enough || taker.is_none();
            let on = wish.badge == *badge;
            let resp = ui.interact(Rect::from_center_size(centre, Vec2::splat(CELL)), ui.id().with(("colour", i)), if free { Sense::click() } else { Sense::hover() });
            resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, free, on, badge.label()));
            p.circle_filled(centre, 20.0, badge.color().gamma_multiply(if free { 1.0 } else { 0.3 }));
            if on {
                p.circle_stroke(centre, 24.0, Stroke::new(2.0_f32, color::WOOL));
            }
            if let Some((identity, _)) = taker {
                self.avatars.paint_identity(&p, Rect::from_center_size(centre + Vec2::splat(13.0), Vec2::splat(22.0)), identity);
            }
            if resp.clicked() {
                pick.badge = *badge;
            }
        }

        // --- Face ---
        let y = y + 56.0 * Badge::ALL.len().div_ceil(5) as f32;
        p.text(pos2(left, y + 15.0), Align2::LEFT_CENTER, "Face", theme::semibold(15.0), color::WOOL);
        let y = y + 34.0;
        let step = (right - left - CELL) / 3.0;
        for (i, face) in Face::ALL.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(left + step * (i % 4) as f32, y + ROW * (i / 4) as f32), Vec2::splat(CELL));
            if tile(ui, cell, wish.face == *face, true, face.label(), None) {
                pick.face = *face;
            }
            self.avatars.paint(&p, cell.shrink(5.0), wish.character, *face, None, Source::Auto, Color32::WHITE);
        }
        if pick != wish {
            self.session.set_identity(pick);
        }
        y + ROW * Face::ALL.len().div_ceil(4) as f32
    }
}

/// A square to choose, with amber round the chosen one. True when tapped.
fn tile(ui: &Ui, cell: Rect, on: bool, free: bool, label: &str, taker: Option<&str>) -> bool {
    let resp = ui.interact(cell.expand(3.0), ui.id().with(("tile", label)), if free { Sense::click() } else { Sense::hover() });
    let words = taker.map_or(label.to_string(), |name| format!("{label}, {name} has it"));
    resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, free, on, &words));
    let p = ui.painter();
    p.rect_filled(cell, radius::L, color::NIGHT_2.gamma_multiply(if free { 1.0 } else { 0.5 }));
    if on {
        p.rect_filled(cell, radius::L, color::AMBER.gamma_multiply(0.2));
        p.rect_stroke(cell, radius::L, Stroke::new(2.0_f32, color::AMBER), StrokeKind::Inside);
    } else if resp.is_pointer_button_down_on() {
        p.rect_filled(cell, radius::L, color::SMOKE);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_thins_out_into_single_grains() {
        let (w, h) = (360, 780);
        let image = grain(w, h);
        let row = |t: f32| { let y = (t * h as f32) as usize; &image.pixels[y * w..(y + 1) * w] };
        assert!(row(0.1).iter().all(|c| c.a() < 110), "the top stays clear");
        assert!(row(0.97).iter().all(|c| c.a() == 255), "the bottom is night");
        // In the middle neighbours differ: grain, not a wash or patches.
        let middle = row(0.55);
        let jumps = middle.windows(2).filter(|p| p[0].a().abs_diff(p[1].a()) > 60).count();
        assert!(jumps > w / 4, "{jumps} jumps");
    }

    #[test]
    fn the_doodles_wear_your_colour_between_its_neighbours() {
        let c = |b: Badge| { let c = b.color(); [c.r(), c.g(), c.b()].map(f32::from) };
        assert_eq!(trio(Badge::Orange), [c(Badge::Red), c(Badge::Orange), c(Badge::Yellow)]);
        assert_eq!(trio(Badge::Red)[0], c(*Badge::ALL.last().unwrap()));
    }
}
