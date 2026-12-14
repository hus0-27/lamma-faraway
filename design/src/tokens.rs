//! Design tokens. Every colour, radius, size and timing in the app comes from here.
//! Values match the Lamma Faraway design canvas (Player, Lobby, Settings, Identity boards).

use egui::{Color32, CornerRadius, Shadow};
use std::time::Duration;

/// Premultiplies at compile time so translucent tokens can be `const`.
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(premul(r, a), premul(g, a), premul(b, a), a)
}

const fn premul(c: u8, a: u8) -> u8 {
    ((c as u16 * a as u16 + 127) / 255) as u8
}

pub mod color {
    use super::rgba;
    use egui::Color32;

    // Surfaces, darkest to lightest.
    /// App background, lobby and settings ground.
    pub const NIGHT: Color32 = Color32::from_rgb(0x0E, 0x0D, 0x12);
    /// Raised surfaces: lobby cards, settings sections, windows.
    pub const NIGHT_2: Color32 = Color32::from_rgb(0x16, 0x13, 0x1C);
    /// Panels, inputs, chips. Also the "beside the film" chat panel.
    pub const SMOKE: Color32 = Color32::from_rgb(0x24, 0x21, 0x2B);
    /// Hovered chips and inputs.
    pub const SMOKE_2: Color32 = Color32::from_rgb(0x2E, 0x2A, 0x36);
    /// Borders and dividers on solid surfaces.
    pub const LINE: Color32 = Color32::from_rgb(0x34, 0x30, 0x3C);

    // Text and icons.
    /// Primary text and icons. 16.3:1 on NIGHT.
    pub const WOOL: Color32 = Color32::from_rgb(0xF2, 0xEB, 0xDD);
    /// Secondary text. 11.9:1 on NIGHT, 9.7:1 on SMOKE.
    pub const TEXT_2: Color32 = Color32::from_rgb(0xCF, 0xC8, 0xD8);
    /// Tertiary text: timestamps, hints. 6.8:1 on NIGHT, 5.5:1 on SMOKE.
    pub const TEXT_3: Color32 = Color32::from_rgb(0x9C, 0x96, 0xAB);
    /// Text on the accent fills (play button, ready button).
    pub const INK: Color32 = Color32::from_rgb(0x16, 0x13, 0x1C);

    // Accents. Each has one job; never use them as decoration.
    /// Play, primary action, focus ring, selection.
    pub const AMBER: Color32 = Color32::from_rgb(0xFF, 0xB5, 0x47);
    /// Sync now, in-sync state.
    pub const TEAL: Color32 = Color32::from_rgb(0x2E, 0xE6, 0xC5);
    /// Reactions tray and reaction button.
    pub const ROSE: Color32 = Color32::from_rgb(0xFF, 0x5C, 0x8A);

    // Status.
    pub const GOOD: Color32 = Color32::from_rgb(0x2F, 0xD0, 0x8A);
    pub const WARN: Color32 = Color32::from_rgb(0xFF, 0xD0, 0x8A);
    pub const BAD: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);

    // Translucent helpers.
    pub const WHITE_08: Color32 = rgba(255, 255, 255, 20);
    pub const WHITE_16: Color32 = rgba(255, 255, 255, 41);
    pub const AMBER_SOFT: Color32 = rgba(0xFF, 0xB5, 0x47, 56);
    pub const SCRIM: Color32 = rgba(0, 0, 0, 150);
}

/// Frosted glass over the film. Tint alphas are the contrast floor (see `contrast.rs` tests):
/// measured over a pure white frame, the worst case.
pub mod glass {
    use super::rgba;
    use egui::Color32;

    /// Icon-only controls (dock buttons, room pill). Wool icons reach 3.06:1 over a white frame (floor: alpha 126).
    pub const CONTROL: Color32 = rgba(14, 13, 18, 128);
    /// Anything with text on it (chat panel, toasts, lobby cards). Wool text reaches 4.74:1 over a white frame (floor: alpha 157).
    pub const TEXT: Color32 = rgba(14, 13, 18, 160);
    /// Used when no blurred backdrop is available (no GL, controls over a non-video area).
    pub const FALLBACK: Color32 = rgba(18, 16, 24, 222);
    /// Hairline border and the top highlight.
    pub const STROKE: Color32 = rgba(255, 255, 255, 41);
    pub const HIGHLIGHT: Color32 = rgba(255, 255, 255, 41);
    /// Blur strength: number of dual-Kawase down/up levels (3 ≈ CSS blur(22px) at 1080p).
    pub const BLUR_LEVELS: usize = 3;
    /// Kawase sample offset in texels.
    pub const BLUR_OFFSET: f32 = 1.6;
    /// Colour boost after blur, like CSS saturate(170%).
    pub const SATURATION: f32 = 1.7;
}

pub mod radius {
    use egui::CornerRadius;
    pub const XS: CornerRadius = CornerRadius::same(8);
    pub const S: CornerRadius = CornerRadius::same(12);
    /// 44 px dock buttons, inputs.
    pub const M: CornerRadius = CornerRadius::same(14);
    /// The 52 px play button.
    pub const L: CornerRadius = CornerRadius::same(18);
    /// The dock and room pill.
    pub const XL: CornerRadius = CornerRadius::same(20);
    /// Chat panel, lobby cards, settings sections.
    pub const PANEL: CornerRadius = CornerRadius::same(26);
    pub const PILL: CornerRadius = CornerRadius::same(255);
}

/// 4 px rhythm.
pub mod space {
    pub const X2S: f32 = 4.0;
    pub const XS: f32 = 8.0;
    pub const S: f32 = 12.0;
    pub const M: f32 = 16.0;
    pub const L: f32 = 24.0;
    pub const XL: f32 = 32.0;
    pub const X2L: f32 = 48.0;
    /// Gap between the dock and the window edge.
    pub const EDGE: f32 = 18.0;
}

pub mod size {
    /// Dock buttons and every icon-only control.
    pub const CONTROL: f32 = 44.0;
    pub const PLAY: f32 = 52.0;
    pub const ICON: f32 = 20.0;
    pub const ICON_L: f32 = 24.0;
    pub const DOCK_H: f32 = 72.0;
    pub const CHAT_W: f32 = 360.0;
    pub const TRAY_CELL: f32 = 48.0;
    pub const AVATAR_XS: f32 = 20.0;
    pub const AVATAR_S: f32 = 28.0;
    pub const AVATAR_M: f32 = 40.0;
    pub const AVATAR_L: f32 = 64.0;
    pub const AVATAR_XL: f32 = 96.0;
    pub const REACTION_FLOAT: f32 = 64.0;
    /// Below this many points an avatar is drawn from the vector set, not the generated art.
    pub const ART_MIN: f32 = 36.0;
}

/// Type scale (points). Faces live in `theme`.
pub mod text {
    pub const CAPTION: f32 = 12.0;
    pub const SMALL: f32 = 13.0;
    pub const BODY: f32 = 15.0;
    pub const BUTTON: f32 = 15.0;
    pub const TITLE: f32 = 20.0;
    pub const HEADLINE: f32 = 28.0;
    pub const DISPLAY: f32 = 44.0;
    pub const COUNTDOWN: f32 = 160.0;
    /// Chat lines drawn over the film.
    pub const OVERLAY: f32 = 17.0;
}

pub mod motion {
    use std::time::Duration;
    /// Hover, press, small state changes.
    pub const FAST: Duration = Duration::from_millis(120);
    /// Fades, toggles.
    pub const BASE: Duration = Duration::from_millis(180);
    /// Panels, tray open/close.
    pub const PANEL: Duration = Duration::from_millis(260);
    /// Sparkle → chat panel morph.
    pub const MORPH: Duration = Duration::from_millis(420);
    /// A reaction rising over the film.
    pub const FLOAT: Duration = Duration::from_millis(1600);
    /// Controls hide after this much stillness.
    pub const AUTOHIDE: Duration = Duration::from_millis(2500);
    /// The presser's face sits on a button this long.
    pub const WHO_PRESSED: Duration = Duration::from_secs(3);
    pub const TOAST_INFO: Duration = Duration::from_secs(4);
    pub const TOAST_SUCCESS: Duration = Duration::from_secs(3);
}

pub fn shadow_float() -> Shadow {
    Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: rgba(0, 0, 0, 72),
    }
}

pub fn shadow_soft() -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: rgba(0, 0, 0, 90),
    }
}

/// Convenience for `Duration` → seconds as `f32`.
pub fn secs(d: Duration) -> f32 {
    d.as_secs_f32()
}

/// Corner radius helper for odd sizes (e.g. a circle of `d` points).
pub fn round(d: f32) -> CornerRadius {
    CornerRadius::same((d / 2.0).round().clamp(0.0, 255.0) as u8)
}
