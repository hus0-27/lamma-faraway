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
use crate::ld::identity::{Identity, Reaction};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, TextureHandle, Ui, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

static PACK: &[u8] = include_bytes!("../assets/emoji/noto3d.pack");
/// Stickers travel as private-use characters: this one plus the reaction's place in the tray.
const STICKER_BASE: u32 = 0xE000;
const VARIATION: char = '\u{fe0f}';

pub fn sticker_char(reaction: Reaction) -> char {
    char::from_u32(STICKER_BASE + reaction.index() as u32).unwrap_or(' ')
}

pub fn is_sticker(c: char) -> bool {
    sticker_of(c).is_some()
}

fn sticker_of(c: char) -> Option<Reaction> {
    Reaction::ALL.get((c as u32).checked_sub(STICKER_BASE)? as usize).copied()
}

/// An emoji as the pack files it: without variation selectors.
pub fn key_of(emoji: &str) -> String {
    emoji.chars().filter(|c| *c != VARIATION).collect()
}

struct Index {
    /// For each emoji: where its 72 px and (for the picker's set) 128 px picture is.
    places: HashMap<&'static str, [Option<(usize, usize)>; 2]>,
    blob: &'static [u8],
    starts: HashSet<char>,
    longest: usize,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = Index { places: HashMap::new(), blob: &[], starts: HashSet::new(), longest: 1 };
        let number = |at: usize, len: usize| PACK.get(at..at + len).map(|b| b.iter().rev().fold(0usize, |n, byte| n << 8 | usize::from(*byte)));
        let (Some(b"LEMO1"), Some(count)) = (PACK.get(..5), number(5, 4)) else { return index };
        let mut at = 9;
        for _ in 0..count {
            let Some(len) = number(at, 2) else { break };
            let Some(key) = PACK.get(at + 2..at + 2 + len).and_then(|b| std::str::from_utf8(b).ok()) else { break };
            at += 2 + len;
            let (Some(class), Some(offset), Some(size)) = (number(at, 1), number(at + 1, 4), number(at + 5, 4)) else { break };
            at += 9;
            index.places.entry(key).or_default()[class.min(1)] = Some((offset, size));
            index.starts.extend(key.chars().next());
            index.longest = index.longest.max(key.chars().count());
        }
        index.blob = &PACK[at.min(PACK.len())..];
        index
    })
}

/// Whether the pack has a picture for this emoji (given without variation selectors).
pub fn known(key: &str) -> bool {
    index().places.contains_key(key)
}

#[derive(Clone, PartialEq)]
pub enum Item {
    Emoji(String),
    Sticker(Reaction),
}

/// Every emoji and sticker in `text`: (first character, how many characters, what).
pub fn find(text: &str) -> Vec<(usize, usize, Item)> {
    let index = index();
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(reaction) = sticker_of(c) {
            found.push((i, 1, Item::Sticker(reaction)));
            i += 1;
            continue;
        }
        let mut step = 1;
        if index.starts.contains(&c) {
            // The longest run that is one emoji wins: a family is one picture, not three.
            for len in (1..=(index.longest + 4).min(chars.len() - i)).rev() {
                let key: String = chars[i..i + len].iter().filter(|c| **c != VARIATION).collect();
                if chars[i + len - 1] != VARIATION && index.places.contains_key(key.as_str()) {
                    step = len + usize::from(chars.get(i + len) == Some(&VARIATION));
                    found.push((i, step, Item::Emoji(key)));
                    break;
                }
            }
        }
        i += step;
    }
    found
}

/// One to three emoji and nothing else: such a message is shown large.
pub fn only_emoji(text: &str) -> bool {
    let found = find(text);
    let covered: usize = found.iter().map(|f| f.1).sum();
    (1..=3).contains(&found.len()) && covered == text.chars().filter(|c| !c.is_whitespace()).count()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack_holds_every_emoji_the_picker_offers() {
        use crate::emoji_sets::*;
        assert!(index().places.len() > 3000);
        for emoji in FACES.iter().chain(HEARTS).chain(HANDS).chain(FILM).chain(TRAY) {
            let places = index().places.get(key_of(emoji).as_str()).unwrap_or_else(|| panic!("{emoji} is missing"));
            assert!(places[0].is_some() && places[1].is_some(), "{emoji} needs both sizes");
        }
    }

    #[test]
    fn emoji_and_stickers_are_found_in_text() {
        let text = format!("no way 😂 he opened it ❤\u{fe0f}‍🔥{} ok 12", sticker_char(Reaction::Hype));
        let found = find(&text);
        assert_eq!(found.len(), 3);
        assert!(matches!(&found[0].2, Item::Emoji(k) if k == "😂"));
        // Heart, joiner and fire are one emoji, counted with the variation selector it was typed with.
        assert_eq!((found[1].1, found[1].2.clone() == Item::Emoji("❤\u{200d}🔥".into())), (4, true));
        assert!(found[2].2 == Item::Sticker(Reaction::Hype));
        // Plain words, digits and other scripts are left alone.
        assert!(find("room 12 # مرحبا 你好").is_empty());
        assert!(only_emoji("😂 😂") && !only_emoji("ha 😂") && !only_emoji("😂😂😂😂"));
    }
}
