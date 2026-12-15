//! Emoji in chat. Two kinds can sit inside a message:
//!
//! * real emoji, drawn with the Noto Emoji 3D pictures so they look the same
//!   for everyone (all of them at 72 px, the picker's set also at 128 px);
//! * "stickers": one of the twelve character reactions, sent as a private-use
//!   character and drawn as the *sender's* character.
//!
//! Text is laid out by egui with an invisible, fixed-width gap where each
//! picture goes, and the pictures are painted into the gaps.

use crate::ld::bidi;
use crate::ld::avatar::{AvatarKit, Source};
use crate::ld::identity::Identity;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, TextureHandle, Ui, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

pub use lamma_core::emoji::*;

/// Text laid out with a gap for each picture. `items` are relative to the galley's corner.
pub struct Laid {
    pub galley: Arc<egui::Galley>,
    pub items: Vec<(Rect, Item)>,
}

/// Lay out `text` at `font`, leaving a `side`-wide gap for every emoji and sticker.
/// Arabic and other right-to-left text is joined and put in seeing order, line by line.
pub fn layout(ui: &Ui, text: &str, font: FontId, tint: Color32, wrap: f32, side: f32) -> Laid {
    if !bidi::has_rtl(text) {
        return layout_plain(ui, text, font, tint, wrap, side);
    }
    // Wrap the joined letters in reading order first, so each line holds the words it should,
    // then turn every line round on its own and lay the result out as it is seen.
    let shaped = bidi::shape(text);
    let wrapped = layout_plain(ui, &shaped, font.clone(), tint, wrap, side);
    let chars: Vec<(usize, char)> = shaped.char_indices().collect();
    let byte = |i: usize| chars.get(i).map_or(shaped.len(), |c| c.0);
    let mut lines = Vec::new();
    let mut at = 0;
    for row in &wrapped.galley.rows {
        let count = row.glyphs.len();
        let line = &shaped[byte(at)..byte(at + count)];
        let units: Vec<(usize, usize)> = find(line).into_iter().map(|(s, len, _)| {
            let starts: Vec<usize> = line.char_indices().map(|c| c.0).chain(std::iter::once(line.len())).collect();
            (starts[s], starts[(s + len).min(starts.len() - 1)])
        }).collect();
        lines.push(bidi::order_line(line, &units).trim().to_owned());
        at += count + usize::from(row.ends_with_newline);
    }
    layout_plain(ui, &lines.join("\n"), font, tint, f32::INFINITY, side)
}

/// The text a box shows while it is being typed in: joined and in seeing order, with exactly
/// as many characters as were typed, so the cursor still counts right.
pub fn layout_typing(ui: &Ui, text: &str, font: FontId, tint: Color32, side: f32) -> Laid {
    layout_plain(ui, &bidi::visual_same_length(text), font, tint, f32::INFINITY, side)
}

fn layout_plain(ui: &Ui, text: &str, font: FontId, tint: Color32, wrap: f32, side: f32) -> Laid {
    let found = find(text);
    let plain = egui::TextFormat::simple(font.clone(), tint);
    if found.is_empty() {
        let job = egui::text::LayoutJob::single_section(text.to_owned(), plain);
        let mut job = job;
        job.wrap.max_width = wrap;
        return Laid { galley: ui.fonts(|f| f.layout_job(job)), items: Vec::new() };
    }
    // Byte position of every character, to cut the text at emoji edges.
    let mut bytes: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    bytes.push(text.len());
    let holder = FontId::new((side * 0.4).max(4.0), font.family.clone());
    let hidden = egui::TextFormat { font_id: FontId::new(1.0, font.family.clone()), color: Color32::TRANSPARENT, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let mut done = 0;
    for (start, len, _) in &found {
        job.append(&text[bytes[done]..bytes[*start]], 0.0, plain.clone());
        let first = &text[bytes[*start]..bytes[start + 1]];
        // The first character holds the gap open; the rest of a long emoji takes no room.
        let width = ui.fonts(|f| f.glyph_width(&holder, first.chars().next().unwrap_or(' ')));
        let gap = egui::TextFormat { font_id: holder.clone(), color: Color32::TRANSPARENT, line_height: Some(side * 1.14), valign: egui::Align::Center, ..Default::default() };
        // Space in front of the invisible character makes the gap exactly one picture wide.
        job.append(first, (side + 2.0 - width).max(0.0), gap);
        job.append(&text[bytes[start + 1]..bytes[start + len]], 0.0, hidden.clone());
        done = start + len;
    }
    job.append(&text[bytes[done]..], 0.0, plain);
    let galley = ui.fonts(|f| f.layout_job(job));

    // Walk the laid-out characters to find where each gap ended up.
    let mut items = Vec::new();
    let mut next = found.iter().peekable();
    let mut at = 0;
    for row in &galley.rows {
        for glyph in &row.glyphs {
            if let Some((_, _, item)) = next.next_if(|(start, _, _)| *start == at) {
                let lead = (side + 2.0 - glyph.advance_width).max(0.0);
                let centre = Pos2::new(glyph.pos.x + (glyph.advance_width - lead) / 2.0, row.rect.center().y);
                items.push((Rect::from_center_size(centre, Vec2::splat(side)), item.clone()));
            }
            at += 1;
        }
        at += usize::from(row.ends_with_newline);
    }
    Laid { galley, items }
}

/// Paint text laid out by [`layout`], with its pictures. Stickers are drawn as `who`.
pub fn paint(laid: &Laid, painter: &egui::Painter, at: Pos2, kit: &mut EmojiKit, avatars: &mut AvatarKit, who: &Identity, alpha: f32) {
    painter.galley(at, laid.galley.clone(), Color32::PLACEHOLDER);
    paint_items(laid, painter, at, kit, avatars, who, alpha);
}

/// Paint only the pictures of a laid-out text (the text itself is already on screen).
pub fn paint_items(laid: &Laid, painter: &egui::Painter, at: Pos2, kit: &mut EmojiKit, avatars: &mut AvatarKit, who: &Identity, alpha: f32) {
    for (rect, item) in &laid.items {
        let rect = rect.translate(at.to_vec2());
        match item {
            Item::Emoji(key) => kit.paint(painter, rect, key, alpha),
            Item::Sticker(reaction) => avatars.paint(painter, rect.expand(rect.width() * 0.04), who.character, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(alpha)),
        }
    }
}

/// A wrapping label that shows emoji and stickers as pictures.
#[allow(clippy::too_many_arguments)]
pub fn label(ui: &mut Ui, text: &str, font: FontId, tint: Color32, side: f32, kit: &mut EmojiKit, avatars: &mut AvatarKit, who: &Identity) -> egui::Response {
    let laid = layout(ui, text, font, tint, ui.available_width(), side);
    let (rect, response) = ui.allocate_exact_size(laid.galley.size(), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint(&laid, ui.painter(), rect.min, kit, avatars, who, 1.0);
    }
    response
}

/// The emoji pictures already turned into textures.
#[derive(Default)]
pub struct EmojiKit {
    loaded: HashMap<(String, bool), Option<TextureHandle>>,
}

impl EmojiKit {
    /// Paint one emoji (given without variation selectors) into `rect`.
    pub fn paint(&mut self, painter: &egui::Painter, rect: Rect, key: &str, alpha: f32) {
        let ctx = painter.ctx();
        let Some(places) = index().places.get(key) else { return };
        // The large picture where there is one and the emoji is shown big enough to need it.
        let big = places[1].is_some() && rect.width() * ctx.pixels_per_point() > 84.0;
        let texture = self.loaded.entry((key.to_owned(), big)).or_insert_with(|| {
            let (offset, size) = places[usize::from(big)].or(places[0]).or(places[1])?;
            let picture = image::load_from_memory(index().blob.get(offset..offset + size)?).ok()?.to_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture);
            Some(ctx.load_texture(format!("emoji-{key}-{big}"), pixels, egui::TextureOptions::LINEAR))
        });
        if let Some(texture) = texture {
            painter.image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
        }
    }
}
