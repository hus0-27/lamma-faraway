//! WCAG contrast maths, so the glass tints and text colours can be checked in `cargo test`.
//!
//! egui blends in gamma (sRGB) space, so `over` blends the 8-bit values directly; luminance
//! is then measured the WCAG way.

use egui::Color32;

fn channel(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance of an opaque colour.
pub fn luminance(c: Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// Contrast ratio between two opaque colours (1.0 to 21.0).
pub fn ratio(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// `top` (premultiplied, possibly translucent) composited over opaque `bottom`.
pub fn over(top: Color32, bottom: Color32) -> Color32 {
    let a = top.a() as f64 / 255.0;
    let mix = |t: u8, b: u8| (t as f64 + b as f64 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(
        mix(top.r(), bottom.r()),
        mix(top.g(), bottom.g()),
        mix(top.b(), bottom.b()),
    )
}

/// Contrast of `fg` on a glass `tint` lying over the worst possible film frame (pure white).
pub fn on_glass_worst_case(fg: Color32, tint: Color32) -> f64 {
    ratio(fg, over(tint, Color32::WHITE))
}

/// Smallest alpha (0–255) for a tint of colour `rgb` that gives `fg` at least `target`
/// contrast over a white frame. `None` if even an opaque tint cannot.
pub fn min_tint_alpha(fg: Color32, rgb: [u8; 3], target: f64) -> Option<u8> {
    (0..=255u16).map(|a| a as u8).find(|&a| {
        on_glass_worst_case(fg, crate::tokens::rgba(rgb[0], rgb[1], rgb[2], a)) >= target
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{color::*, glass};

    #[test]
    fn text_on_solid_surfaces() {
        for (fg, bg, min, what) in [
            (WOOL, NIGHT, 7.0, "wool on night"),
            (TEXT_2, NIGHT, 7.0, "text 2 on night"),
            (TEXT_3, NIGHT, 4.5, "text 3 on night"),
            (WOOL, SMOKE, 7.0, "wool on smoke"),
            (TEXT_2, SMOKE, 4.5, "text 2 on smoke"),
            (TEXT_3, SMOKE, 4.5, "text 3 on smoke"),
            (TEXT_3, NIGHT_2, 4.5, "text 3 on night 2"),
            (INK, AMBER, 4.5, "ink on amber"),
            (INK, TEAL, 4.5, "ink on teal"),
            (INK, ROSE, 4.5, "ink on rose"),
            (INK, WOOL, 4.5, "ink on wool"),
        ] {
            let r = ratio(fg, bg);
            assert!(r >= min, "{what}: {r:.2} < {min}");
        }
    }

    #[test]
    fn glass_contrast_floor_over_white_frame() {
        let text = on_glass_worst_case(WOOL, glass::TEXT);
        assert!(text >= 4.5, "text glass {text:.2}");
        let icons = on_glass_worst_case(WOOL, glass::CONTROL);
        assert!(icons >= 3.0, "control glass {icons:.2}");
        let fallback = on_glass_worst_case(TEXT_3, glass::FALLBACK);
        assert!(fallback >= 4.5, "fallback {fallback:.2}");
    }

    #[test]
    fn report_minimums() {
        // Prints the exact floors so a future tint change can be checked quickly.
        println!(
            "min text alpha {:?}",
            min_tint_alpha(WOOL, [14, 13, 18], 4.5)
        );
        println!(
            "min icon alpha {:?}",
            min_tint_alpha(WOOL, [14, 13, 18], 3.0)
        );
    }
}
