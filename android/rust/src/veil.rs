//! The blurred picture of the screen behind a sheet. Taken once, as the sheet opens: what is
//! behind it holds still.

use egui::{Color32, ColorImage};

/// One blurred pixel covers this many of the screen's, each way.
pub const SMALLER: i32 = 4;

/// Softens `pixels` (RGBA, bottom row first, as OpenGL reads them) by about `reach` pixels.
pub fn soften(pixels: &[u8], size: [usize; 2], reach: usize) -> ColorImage {
    let [w, h] = size;
    let mut now: Vec<[u8; 3]> = (0..h).rev().flat_map(|y| (0..w).map(move |x| (y * w + x) * 4)).map(|i| [pixels[i], pixels[i + 1], pixels[i + 2]]).collect();
    let mut next = now.clone();
    // Three plain averages in a row look like a proper blur.
    for _ in 0..3 {
        for y in 0..h {
            average(&now, &mut next, y * w, 1, w, reach);
        }
        for x in 0..w {
            average(&next, &mut now, x, w, h, reach);
        }
    }
    ColorImage { size, pixels: now.into_iter().map(|[r, g, b]| Color32::from_rgb(r, g, b)).collect() }
}

/// One line of `n` pixels, `step` apart: each becomes the average of those within `reach`.
fn average(from: &[[u8; 3]], to: &mut [[u8; 3]], start: usize, step: usize, n: usize, reach: usize) {
    let at = |i: isize| from[start + i.clamp(0, n as isize - 1) as usize * step];
    let r = reach as isize;
    let mut sum = [0u32; 3];
    for i in -r..=r {
        (0..3).for_each(|c| sum[c] += u32::from(at(i)[c]));
    }
    let count = 2 * reach as u32 + 1;
    for i in 0..n as isize {
        to[start + i as usize * step] = sum.map(|s| ((s + count / 2) / count) as u8);
        (0..3).for_each(|c| sum[c] = sum[c] + u32::from(at(i + r + 1)[c]) - u32::from(at(i - r)[c]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_colour_stays_and_the_picture_is_turned_the_right_way_up() {
        let flat = soften(&[40u8, 80, 120, 255].repeat(12), [4, 3], 2);
        assert!(flat.pixels.iter().all(|p| *p == Color32::from_rgb(40, 80, 120)));
        // Bottom row white, as OpenGL gives it first.
        let mut pixels = vec![255u8; 4 * 4];
        pixels.extend(vec![0u8; 4 * 4 * 9]);
        let image = soften(&pixels, [4, 10], 1);
        assert_eq!(image.pixels[0], Color32::BLACK);
        assert!(image.pixels[4 * 9].r() > 100);
    }
}
