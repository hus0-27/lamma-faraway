//! The Peek TV mark and the window icon.

use crate::avatar::{decode, options};
use egui::{Color32, Context, Painter, Pos2, Rect, TextureHandle};

const MARK_256: &[u8] = include_bytes!("../assets/logo/mark_256.png");
const MARK_64: &[u8] = include_bytes!("../assets/logo/mark_64.png");
/// Solid llama (no scan lines): reads better below 24 pt.
const MARK_SMALL_64: &[u8] = include_bytes!("../assets/logo/mark-small_64.png");
const ICON_256: &[u8] = include_bytes!("../assets/icon/icon_256.png");

#[derive(Default)]
pub struct Logo {
    big: Option<TextureHandle>,
    mid: Option<TextureHandle>,
    small: Option<TextureHandle>,
}

impl Logo {
    /// Paints the wool mark in `rect` (square). Picks the right file for the size.
    pub fn paint(&mut self, ctx: &Context, painter: &Painter, rect: Rect) {
        let side = rect.width().min(rect.height());
        let (slot, bytes, name) = if side < 24.0 {
            (&mut self.small, MARK_SMALL_64, "lamma-mark-small")
        } else if side <= 48.0 {
            (&mut self.mid, MARK_64, "lamma-mark-64")
        } else {
            (&mut self.big, MARK_256, "lamma-mark-256")
        };
        let tex = slot.get_or_insert_with(|| ctx.load_texture(name, decode(bytes), options()));
        let r = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
        painter.image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// For `eframe::NativeOptions { viewport: ViewportBuilder::default().with_icon(window_icon()) }`.
pub fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(ICON_256)
        .expect("bundled icon")
        .to_rgba8();
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}
