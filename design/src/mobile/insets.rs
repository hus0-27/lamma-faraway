//! Safe areas: where the status bar, the gesture bar and the camera cut-out are.
//!
//! On Android, read them from `WindowInsets` (`systemBars() | displayCutout()`), in pixels,
//! and divide by `pixels_per_point`. Until the app reads them, [`Insets::phone_default`] is a
//! safe guess for a modern phone.

use egui::{Rect, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Insets {
    /// Status bar 34, gesture bar 24, no cut-out at the sides (upright).
    pub fn phone_default() -> Self {
        Self {
            top: 34.0,
            bottom: 24.0,
            left: 0.0,
            right: 0.0,
        }
    }

    /// The same phone turned sideways: the bars move to the short edges, the cut-out to a
    /// long one. Use when the system has not reported real values yet.
    pub fn sideways_default() -> Self {
        Self {
            top: 0.0,
            bottom: 16.0,
            left: 34.0,
            right: 0.0,
        }
    }

    /// From window insets in physical pixels.
    pub fn from_pixels(
        top: f32,
        bottom: f32,
        left: f32,
        right: f32,
        pixels_per_point: f32,
    ) -> Self {
        let p = pixels_per_point.max(0.1);
        Self {
            top: top / p,
            bottom: bottom / p,
            left: left / p,
            right: right / p,
        }
    }

    /// `screen` minus the insets.
    pub fn shrink(&self, screen: Rect) -> Rect {
        Rect::from_min_max(
            screen.min + vec2(self.left, self.top),
            screen.max - vec2(self.right, self.bottom),
        )
    }
}
