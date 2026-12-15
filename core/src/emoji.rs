//! Which emoji and stickers a message holds, and where their pictures are in the pack.
//! Drawing them is the app's job (`src/emoji.rs` on the desktop).

use lamma_design::identity::Reaction;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

static PACK: &[u8] = include_bytes!("../../assets/emoji/noto3d.pack");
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

pub struct Index {
    /// For each emoji: where its 72 px and (for the picker's set) 128 px picture is.
    pub places: HashMap<&'static str, [Option<(usize, usize)>; 2]>,
    pub blob: &'static [u8],
    starts: HashSet<char>,
    longest: usize,
}

pub fn index() -> &'static Index {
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
