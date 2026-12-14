//! Timing, easing and the reduced-motion switch.
//!
//! When the system asks for reduced motion (or the user turns it on in Settings), movement
//! is replaced by short cross-fades: the chat panel fades instead of morphing from the
//! sparkle, reactions fade in place instead of rising, the countdown stops pulsing.

use crate::tokens::{motion as t, radius};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub reduced: bool,
}

impl Motion {
    /// Reads the system setting (macOS: Reduce motion; Windows: Animation effects off;
    /// GNOME: animations off). Call once at startup.
    pub fn detect() -> Self {
        Self {
            reduced: system_prefers_reduced_motion().unwrap_or(false),
        }
    }

    /// `Some(true/false)` from the user's own setting wins over the system.
    pub fn with_override(self, user: Option<bool>) -> Self {
        Self {
            reduced: user.unwrap_or(self.reduced),
        }
    }

    /// Duration of a movement. Zero when reduced.
    pub fn moving(&self, d: Duration) -> Duration {
        if self.reduced { Duration::ZERO } else { d }
    }

    /// Duration of a fade. Kept short (not zero) when reduced, so changes stay readable.
    pub fn fading(&self, d: Duration) -> Duration {
        if self.reduced { d.min(t::FAST) } else { d }
    }

    /// Animated 0→1 / 1→0 with ease-out, e.g. for panels. `fade_only` keeps it a fade.
    pub fn toggle(&self, ctx: &egui::Context, id: egui::Id, on: bool, d: Duration) -> f32 {
        let secs = self.fading(d).as_secs_f32();
        ctx.animate_bool_with_time_and_easing(id, on, secs, ease_out_cubic)
    }
}

pub fn ease_out_cubic(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

pub fn ease_out_expo(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x >= 1.0 {
        1.0
    } else {
        1.0 - 2f32.powf(-10.0 * x)
    }
}

pub fn ease_in_out_cubic(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// A little overshoot for things that pop in (reactions, the who-pressed face).
pub fn ease_out_back(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// One frame of the chat panel opening from the chat button (sparkle → rounded panel).
#[derive(Clone, Copy, Debug)]
pub struct Reveal {
    pub rect: Rect,
    pub corner: CornerRadius,
    /// Opacity for the panel surface and its contents.
    pub opacity: f32,
    /// The sparkle at the start of the morph: centre, outer radius, opacity.
    pub sparkle: Option<(Pos2, f32, f32)>,
    /// True once the panel is fully open (lay out contents normally).
    pub done: bool,
}

/// `t` runs 0→1 over `tokens::motion::MORPH` (closing: run it backwards).
pub fn chat_reveal(motion: &Motion, t: f32, button: Rect, panel: Rect) -> Reveal {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        return Reveal {
            rect: panel,
            corner: radius::PANEL,
            opacity: 1.0,
            sparkle: None,
            done: true,
        };
    }
    if motion.reduced {
        return Reveal {
            rect: panel,
            corner: radius::PANEL,
            opacity: t,
            sparkle: None,
            done: t >= 1.0,
        };
    }
    // 0.00–0.30 the sparkle grows and spins on the button; 0.18–1.00 the panel grows out of it.
    let sp = (t / 0.30).clamp(0.0, 1.0);
    let sparkle_alpha = if t < 0.30 {
        1.0
    } else {
        (1.0 - (t - 0.30) / 0.15).clamp(0.0, 1.0)
    };
    let sparkle = (sparkle_alpha > 0.0).then(|| {
        (
            button.center(),
            lerp(4.0, button.width() * 0.62, ease_out_back(sp)),
            sparkle_alpha,
        )
    });
    let g = ease_out_expo(((t - 0.18) / 0.82).clamp(0.0, 1.0));
    let start = Rect::from_center_size(button.center(), Vec2::splat(button.width() * 0.6));
    let rect = Rect::from_min_max(
        Pos2::new(
            lerp(start.min.x, panel.min.x, g),
            lerp(start.min.y, panel.min.y, g),
        ),
        Pos2::new(
            lerp(start.max.x, panel.max.x, g),
            lerp(start.max.y, panel.max.y, g),
        ),
    );
    let r = lerp(
        rect.width().min(rect.height()) / 2.0,
        radius::PANEL.nw as f32,
        g,
    )
    .clamp(0.0, 255.0) as u8;
    Reveal {
        rect,
        corner: CornerRadius::same(r),
        opacity: (g * 1.4).min(1.0),
        sparkle,
        done: t >= 1.0,
    }
}

/// A four-point sparkle, drawn as two crossing diamonds (each convex, so egui fills them cleanly).
pub fn paint_sparkle(painter: &Painter, center: Pos2, r: f32, angle: f32, color: Color32) {
    let waist = r * 0.28;
    let rot = |v: Vec2| {
        let (s, c) = angle.sin_cos();
        center + Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
    };
    let a = vec![
        rot(Vec2::new(0.0, -r)),
        rot(Vec2::new(waist, 0.0)),
        rot(Vec2::new(0.0, r)),
        rot(Vec2::new(-waist, 0.0)),
    ];
    let b = vec![
        rot(Vec2::new(-r, 0.0)),
        rot(Vec2::new(0.0, -waist)),
        rot(Vec2::new(r, 0.0)),
        rot(Vec2::new(0.0, waist)),
    ];
    painter.add(Shape::convex_polygon(a, color, Stroke::NONE));
    painter.add(Shape::convex_polygon(b, color, Stroke::NONE));
}

/// Reads the platform's reduced-motion setting. `None` when it cannot be read.
pub fn system_prefers_reduced_motion() -> Option<bool> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("defaults")
            .args(["read", "com.apple.universalaccess", "reduceMotion"])
            .output()
            .ok()?;
        return Some(String::from_utf8_lossy(&out.stdout).trim() == "1");
    }
    #[cfg(target_os = "windows")]
    {
        // "Animation effects" off in Settings → Accessibility → Visual effects sets MinAnimate to 0.
        use std::os::windows::process::CommandExt;
        let out = Command::new("reg")
            // CREATE_NO_WINDOW: no console flashing up behind the app.
            .creation_flags(0x0800_0000)
            .args([
                "query",
                r"HKCU\Control Panel\Desktop\WindowMetrics",
                "/v",
                "MinAnimate",
            ])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout);
        return Some(s.split_whitespace().last().is_some_and(|v| v == "0"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .ok()?;
        return Some(String::from_utf8_lossy(&out.stdout).trim() == "false");
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_ends_on_the_panel() {
        let button = Rect::from_min_size(Pos2::new(900.0, 700.0), Vec2::splat(44.0));
        let panel = Rect::from_min_size(Pos2::new(600.0, 100.0), Vec2::new(360.0, 560.0));
        for reduced in [false, true] {
            let r = chat_reveal(&Motion { reduced }, 1.0, button, panel);
            assert_eq!(r.rect, panel);
            assert!(r.done && r.opacity >= 1.0);
            assert!(r.sparkle.is_none());
        }
        let early = chat_reveal(&Motion { reduced: false }, 0.1, button, panel);
        assert!(early.sparkle.is_some());
    }

    #[test]
    fn reduced_motion_removes_movement_not_fades() {
        let m = Motion { reduced: true };
        assert_eq!(m.moving(t::FLOAT), Duration::ZERO);
        assert!(m.fading(t::PANEL) > Duration::ZERO);
    }
}
