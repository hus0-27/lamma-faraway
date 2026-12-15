//! Right-to-left text (Arabic, Persian, Urdu, Hebrew) for egui, which draws glyphs one after
//! another from left to right and knows nothing of letters that join.
//!
//! Two steps turn a string as typed into one egui can draw as is:
//!
//! 1. **Shaping**: each Arabic letter becomes its joined form (start, middle, end or alone),
//!    with the lam-alef ligatures, using the presentation forms IBM Plex Sans Arabic carries.
//! 2. **Ordering**: the Unicode bidirectional algorithm puts the characters of each line in
//!    the order they are seen, so Arabic reads right to left while numbers, names in Latin
//!    letters and emoji inside it stay the right way round.
//!
//! Text with no right-to-left letters is returned untouched and costs one scan.

use std::borrow::Cow;

use ar_reshaper::{ArabicReshaper, ReshaperConfig};
use unicode_bidi::{BidiInfo, Level};

/// True when `text` has a letter that is written right to left.
pub fn has_rtl(text: &str) -> bool {
    text.chars().any(is_rtl)
}

fn is_rtl(c: char) -> bool {
    matches!(c as u32,
        0x0590..=0x08FF      // Hebrew, Arabic, Syriac, Thaana, NKo, Samaritan, Arabic Extended
        | 0xFB1D..=0xFDFF   // Hebrew and Arabic presentation forms A
        | 0xFE70..=0xFEFF   // Arabic presentation forms B
        | 0x10800..=0x10FFF // other historic right-to-left scripts
        | 0x1EE00..=0x1EEFF)
}

fn reshaper(keep_length: bool) -> ArabicReshaper {
    let mut config = ReshaperConfig::default();
    // Marks above and below letters have nowhere to sit in egui's layout; they are dropped
    // for display only (the text sent and saved keeps them).
    config.delete_harakat = !keep_length;
    if keep_length {
        // In a text box every character must stay one character, so the cursor lands right.
        config.support_ligatures = false;
    }
    ArabicReshaper::new(config)
}

/// The paragraph's own direction: from its first letter that has one.
pub fn starts_rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(is_rtl)
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        c => c,
    }
}

/// One line, shaped and put in seeing order. `units` gives the byte ranges that must never be
/// split or turned round (emoji made of several characters, for example); their characters
/// keep their order wherever the unit ends up.
fn visual_line(line: &str, units: &[(usize, usize)]) -> String {
    let info = BidiInfo::new(line, None);
    let Some(para) = info.paragraphs.first() else { return line.to_owned() };
    let (levels, runs) = info.visual_runs(para, para.range.clone());
    let mut out = String::with_capacity(line.len());
    for run in runs {
        let rtl = levels[run.start].is_rtl();
        if !rtl {
            out.push_str(&line[run]);
            continue;
        }
        // Cut the run into pieces: a whole unit, or a single character. Then lay them out
        // from the end of the run to its start.
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        let mut at = run.start;
        while at < run.end {
            if let Some(&(s, e)) = units.iter().find(|(s, e)| *s == at && *e > *s && line.is_char_boundary(*e.min(&run.end))) {
                let e = e.min(run.end);
                pieces.push((s, e));
                at = e;
            } else {
                let len = line[at..].chars().next().map_or(1, char::len_utf8);
                pieces.push((at, at + len));
                at += len;
            }
        }
        for (s, e) in pieces.into_iter().rev() {
            let piece = &line[s..e];
            let mut chars = piece.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => out.push(mirror(c)),
                _ => out.push_str(piece),
            }
        }
    }
    out
}

/// A single line of text as it should be drawn: shaped, and in seeing order. Use it for
/// names, titles, notices: anything drawn without wrapping.
pub fn visual(text: &str) -> Cow<'_, str> {
    if !has_rtl(text) {
        return Cow::Borrowed(text);
    }
    let shaped = reshaper(false).reshape(text);
    Cow::Owned(shaped.lines().map(|line| visual_line(line, &[])).collect::<Vec<_>>().join("\n"))
}

/// Shaping only, with every character kept one character (no ligatures, no marks dropped),
/// in seeing order. For text that is being typed, where the cursor counts characters.
pub fn visual_same_length(text: &str) -> Cow<'_, str> {
    if !has_rtl(text) {
        return Cow::Borrowed(text);
    }
    let shaped = reshaper(true).reshape(text);
    // Keep the result exactly as many characters as what was typed.
    if shaped.chars().count() != text.chars().count() {
        return Cow::Borrowed(text);
    }
    Cow::Owned(shaped.lines().map(|line| visual_line(line, &[])).collect::<Vec<_>>().join("\n"))
}

/// Shape `text` (logical order kept), for callers that wrap it themselves and then order each
/// line with [`order_line`].
pub fn shape(text: &str) -> Cow<'_, str> {
    if !has_rtl(text) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(reshaper(false).reshape(text))
}

/// Put one already-shaped, already-wrapped line in seeing order, keeping `units` whole.
pub fn order_line(line: &str, units: &[(usize, usize)]) -> String {
    if !has_rtl(line) {
        return line.to_owned();
    }
    visual_line(line, units)
}

/// Whether a level is right to left. Re-exported so callers need not depend on unicode-bidi.
pub fn level_is_rtl(level: Level) -> bool {
    level.is_rtl()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_text_is_left_alone() {
        assert!(matches!(visual("Hello there (again)"), Cow::Borrowed(_)));
    }

    #[test]
    fn arabic_is_joined_and_reversed() {
        // مرحبا: meem, reh, hah, beh, alef. Reh never joins the letter after it, so hah starts
        // a new group. Seen from the left: alef (end), beh (middle), hah (start), reh (end),
        // meem (start).
        let seen = visual("مرحبا");
        let codes: Vec<u32> = seen.chars().map(|c| c as u32).collect();
        assert_eq!(codes, vec![0xFE8E, 0xFE92, 0xFEA3, 0xFEAE, 0xFEE3]);
    }

    #[test]
    fn numbers_and_latin_keep_their_order_inside_arabic() {
        let seen = visual("سلام 123 Lamma");
        assert!(seen.contains("123"));
        assert!(seen.contains("Lamma"));
        // The Arabic word ends up on the right, after the Latin, since the line starts in Arabic.
        assert!(seen.ends_with(|c: char| is_rtl(c)));
    }

    #[test]
    fn units_stay_whole_and_unreversed() {
        let line = shape("سلام 👍🏽 يا").into_owned();
        let start = line.find('👍').unwrap();
        let end = start + "👍🏽".len();
        let seen = order_line(&line, &[(start, end)]);
        // The emoji with its skin tone is still in its own order.
        assert!(seen.contains("👍🏽"));
    }

    #[test]
    fn typing_keeps_every_character() {
        let typed = "لا بأس";
        assert_eq!(visual_same_length(typed).chars().count(), typed.chars().count());
    }
}
