//! Character pictures. Two sets ship inside the binary:
//!
//! * `assets/avatars/art/<character>.webp` — Hussam's own characters, made in Blender: 20
//!   expressions as a 5 × 4 grid of 256 px tiles. Used at 36 pt and up.
//! * `assets/avatars/drawn/<character>.png` — the flat set drawn to match, at 96 px, same
//!   grid. Used below 36 pt (seats, chat lines, the who-pressed face), where the 3D art
//!   would turn to mush.
//!
//! Textures load lazily, the first time a character is painted.
//!
//! Geometry: an avatar of size `s` is a `s × s` box. Tiles cover that box plus 1/16 on every
//! side (the art's antennae, sparkles and tears reach outside the body), so paint with
//! [`AvatarKit::paint`] rather than a plain image.

use crate::identity::{Badge, Character, Expression, Identity};
use crate::tokens::size;
use egui::{
    Color32, ColorImage, Context, Painter, Pos2, Rect, Response, Sense, TextureHandle,
    TextureOptions, Ui, Vec2,
};
use std::collections::HashMap;

const COLS: usize = 5;

macro_rules! per_character {
    ($dir:literal, $ext:literal, $c:expr) => {
        match $c {
            Character::Llama => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/llama.", $ext)).as_slice()
            }
            Character::Popcorn => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/popcorn.", $ext)).as_slice()
            }
            Character::Ticket => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/ticket.", $ext)).as_slice()
            }
            Character::Tv => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/tv.", $ext)).as_slice()
            }
            Character::Ghost => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/ghost.", $ext)).as_slice()
            }
            Character::Cat => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/cat.", $ext)).as_slice()
            }
            Character::Bear => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/bear.", $ext)).as_slice()
            }
            Character::Penguin => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/penguin.", $ext)).as_slice()
            }
            Character::Cloud => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/cloud.", $ext)).as_slice()
            }
            Character::Moon => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/moon.", $ext)).as_slice()
            }
            Character::Cactus => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/cactus.", $ext)).as_slice()
            }
            Character::Shroom => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/shroom.", $ext)).as_slice()
            }
            Character::Soda => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/soda.", $ext)).as_slice()
            }
            Character::Owl => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/owl.", $ext)).as_slice()
            }
            Character::Spark => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/spark.", $ext)).as_slice()
            }
            Character::Bean => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/bean.", $ext)).as_slice()
            }
            Character::Sun => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/sun.", $ext)).as_slice()
            }
            Character::Wolf => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/wolf.", $ext)).as_slice()
            }
            Character::Sheep => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/sheep.", $ext)).as_slice()
            }
            Character::Glove => {
                include_bytes!(concat!("../assets/avatars/", $dir, "/glove.", $ext)).as_slice()
            }
        }
    };
}

fn badge_bytes(b: Badge) -> &'static [u8] {
    match b {
        Badge::Red => include_bytes!("../assets/avatars/badges/red.png"),
        Badge::Orange => include_bytes!("../assets/avatars/badges/orange.png"),
        Badge::Yellow => include_bytes!("../assets/avatars/badges/yellow.png"),
        Badge::Green => include_bytes!("../assets/avatars/badges/green.png"),
        Badge::Blue => include_bytes!("../assets/avatars/badges/blue.png"),
        Badge::Pink => include_bytes!("../assets/avatars/badges/pink.png"),
        Badge::Purple => include_bytes!("../assets/avatars/badges/purple.png"),
        Badge::Cyan => include_bytes!("../assets/avatars/badges/cyan.png"),
        Badge::Lime => include_bytes!("../assets/avatars/badges/lime.png"),
        Badge::Caramel => include_bytes!("../assets/avatars/badges/caramel.png"),
    }
}

/// Which picture set to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// Art at 36 pt and up, drawings below.
    Auto,
    Art,
    Drawn,
}

pub(crate) fn decode(bytes: &[u8]) -> ColorImage {
    let img = image::load_from_memory(bytes)
        .expect("bundled image decodes")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, img.as_raw())
}

pub(crate) fn options() -> TextureOptions {
    TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: Some(egui::TextureFilter::Linear),
    }
}

/// How many times an art sheet was unpacked since the app started. There are twenty sheets,
/// so a number that keeps growing means a kit is being thrown away and started over.
pub fn sheets_unpacked() -> u32 {
    UNPACKED.load(std::sync::atomic::Ordering::Relaxed)
}

static UNPACKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Holds the character textures. Keep one in your `App`.
#[derive(Default)]
pub struct AvatarKit {
    art: HashMap<Character, TextureHandle>,
    drawn: HashMap<Character, TextureHandle>,
    badges: HashMap<Badge, TextureHandle>,
    /// Art sheets being decoded on another thread.
    loading: HashMap<Character, std::sync::mpsc::Receiver<ColorImage>>,
}

impl AvatarKit {
    pub fn new() -> Self {
        Self::default()
    }

    /// True once the art sheet of `c` is a texture. The first call starts decoding it on
    /// another thread (a sheet is 1280 × 1024 and would stall a frame); until it arrives
    /// the drawn set stands in, so nothing ever waits.
    fn art_ready(&mut self, ctx: &Context, c: Character) -> bool {
        if self.art.contains_key(&c) {
            return true;
        }
        match self.loading.get(&c) {
            Some(arriving) => {
                if let Ok(image) = arriving.try_recv() {
                    self.loading.remove(&c);
                    self.art.insert(
                        c,
                        ctx.load_texture(format!("lamma-art-{}", c.key()), image, options()),
                    );
                    return true;
                }
            }
            None => {
                let (send, arriving) = std::sync::mpsc::channel();
                let wake = ctx.clone();
                UNPACKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                std::thread::spawn(move || {
                    let _ = send.send(decode(per_character!("art", "webp", c)));
                    wake.request_repaint();
                });
                self.loading.insert(c, arriving);
            }
        }
        false
    }

    fn sheet(&mut self, ctx: &Context, c: Character, art: bool) -> &TextureHandle {
        let art = art && self.art_ready(ctx, c);
        let map = if art { &mut self.art } else { &mut self.drawn };
        map.entry(c).or_insert_with(|| {
            let bytes = if art {
                per_character!("art", "webp", c)
            } else {
                per_character!("drawn", "png", c)
            };
            ctx.load_texture(
                format!("lamma-{}-{}", if art { "art" } else { "drawn" }, c.key()),
                decode(bytes),
                options(),
            )
        })
    }

    fn badge(&mut self, ctx: &Context, b: Badge) -> &TextureHandle {
        self.badges.entry(b).or_insert_with(|| {
            ctx.load_texture(
                format!("lamma-badge-{}", b.key()),
                decode(badge_bytes(b)),
                options(),
            )
        })
    }

    /// Loads every sheet now (e.g. behind the lobby) so the first reaction never hitches.
    pub fn preload(&mut self, ctx: &Context) {
        for c in Character::ALL {
            self.sheet(ctx, *c, true);
            self.sheet(ctx, *c, false);
        }
        for b in Badge::ALL {
            self.badge(ctx, *b);
        }
    }

    /// Paints a character in the `rect` box (square). `badge` adds the colour disc behind it.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        painter: &Painter,
        rect: Rect,
        character: Character,
        expression: impl Into<Expression>,
        badge: Option<Badge>,
        source: Source,
        tint: Color32,
    ) {
        let ctx = painter.ctx().clone();
        let expression = expression.into();
        let side = rect.width().min(rect.height());
        let rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
        let mut body = rect;
        if let Some(b) = badge {
            let tex = self.badge(&ctx, b).id();
            painter.image(tex, rect, full_uv(), tint);
            // Same placement as the canvas: translate(7, 7.5) scale(0.78) in a 64 box.
            let s = side / 64.0;
            body = Rect::from_min_size(
                rect.min + Vec2::new(7.0 * s, 7.5 * s),
                Vec2::splat(64.0 * 0.78 * s),
            );
        }
        let use_art = match source {
            Source::Art => true,
            Source::Drawn => false,
            Source::Auto => body.width() >= size::ART_MIN,
        };
        let tex = self.sheet(&ctx, character, use_art).id();
        let tile = body.expand(body.width() / 16.0);
        // Each character is drawn a little off the middle of its cell; put it back.
        let (dx, dy) = off_centre(character, use_art);
        let tile = tile.translate(-Vec2::new(dx, dy) * tile.size());
        painter.image(tex, tile, slot_uv(expression.slot()), tint);
    }

    /// Paints an identity (character + badge + profile face).
    pub fn paint_identity(&mut self, painter: &Painter, rect: Rect, id: &Identity) {
        self.paint(
            painter,
            rect,
            id.character,
            id.face,
            Some(id.badge),
            Source::Auto,
            Color32::WHITE,
        );
    }

    /// A non-interactive avatar widget with an accessible label.
    pub fn show(&mut self, ui: &mut Ui, side: f32, id: &Identity) -> Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        self.paint_identity(ui.painter(), rect, id);
        let label = id.describe();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &label));
        response
    }
}

/// How far a character's drawing sits from the middle of its cell, as a part of the cell
/// (measured from the sheets: the middle of what is drawn, across all twenty expressions).
fn off_centre(character: Character, art: bool) -> (f32, f32) {
    match character {
        Character::Bean => if art { (0.00195, 0.0156) } else { (0.026, 0.0104) },
        Character::Bear => if art { (0.00195, 0.0137) } else { (0.0, 0.0104) },
        Character::Cactus => if art { (0.000977, 0.0166) } else { (0.0, 0.0208) },
        Character::Cat => if art { (-0.00586, 0.0156) } else { (0.0, -0.026) },
        Character::Cloud => if art { (0.00195, 0.0234) } else { (0.0, 0.0026) },
        Character::Ghost => if art { (0.000977, 0.0156) } else { (0.0, 0.0) },
        Character::Glove => if art { (0.00195, 0.0156) } else { (0.0625, 0.0156) },
        Character::Llama => if art { (0.0, 0.0166) } else { (0.0625, 0.0) },
        Character::Moon => if art { (0.00781, 0.0186) } else { (0.026, -0.00521) },
        Character::Owl => if art { (-0.0137, 0.0156) } else { (0.0, -0.0104) },
        Character::Penguin => if art { (0.0, 0.0176) } else { (0.0, 0.0) },
        Character::Popcorn => if art { (0.00195, 0.0176) } else { (-0.00521, 0.0156) },
        Character::Sheep => if art { (0.00195, 0.0176) } else { (0.0, 0.0156) },
        Character::Shroom => if art { (0.00195, 0.0176) } else { (0.0, 0.0104) },
        Character::Soda => if art { (-0.00781, 0.0166) } else { (0.0, -0.00521) },
        Character::Spark => if art { (0.00195, 0.0176) } else { (0.0, 0.0) },
        Character::Sun => if art { (0.00195, 0.0166) } else { (0.0, 0.0156) },
        Character::Ticket => if art { (0.00195, 0.0176) } else { (0.0, -0.00521) },
        Character::Tv => if art { (0.00195, 0.0146) } else { (0.0, 0.0104) },
        Character::Wolf => if art { (0.00195, 0.0166) } else { (0.0, -0.026) },
    }
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
}

/// UV of an expression slot in a 5 × 4 sheet.
pub fn slot_uv(slot: usize) -> Rect {
    let (col, row) = ((slot % COLS) as f32, (slot / COLS) as f32);
    Rect::from_min_size(
        Pos2::new(col / 5.0, row / 4.0),
        Vec2::new(1.0 / 5.0, 1.0 / 4.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_sheet_decodes_with_the_right_grid() {
        for c in Character::ALL {
            let art = decode(per_character!("art", "webp", *c));
            assert_eq!(art.size, [1280, 1024], "{c:?} art");
            let drawn = decode(per_character!("drawn", "png", *c));
            assert_eq!(drawn.size, [480, 384], "{c:?} drawn");
        }
        for b in Badge::ALL {
            assert_eq!(decode(badge_bytes(*b)).size, [192, 192]);
        }
    }

    #[test]
    fn every_art_tile_has_a_picture() {
        // A tile with no opaque pixels means a missing expression.
        for c in Character::ALL {
            let art = decode(per_character!("art", "webp", *c));
            for slot in 0..20 {
                let (x0, y0) = ((slot % 5) * 256, (slot / 5) * 256);
                let mut solid = 0;
                for y in (y0..y0 + 256).step_by(4) {
                    for x in (x0..x0 + 256).step_by(4) {
                        if art.pixels[y * 1280 + x].a() > 200 {
                            solid += 1;
                        }
                    }
                }
                assert!(solid > 400, "{c:?} slot {slot} looks empty ({solid})");
            }
        }
    }
}
