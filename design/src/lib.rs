//! # Lamma Faraway design system for the egui player
//!
//! Drop-in pieces that give the player the look and behaviour from the design canvas:
//!
//! | Module | What it gives you |
//! |---|---|
//! | [`tokens`] | every colour, radius, size and timing |
//! | [`theme`] | IBM Plex fonts and the egui style (`theme::install(ctx)`) |
//! | [`glass`] | frosted glass over the film (blurred copy of the mpv texture) |
//! | [`contrast`] | WCAG checks; `cargo test` proves the glass meets the contrast floor |
//! | [`identity`] | characters, colours, faces, reactions, and the one-per-person rule |
//! | [`avatar`] | the art + drawn character sets, badges, lazy textures |
//! | [`widgets`] | glass dock buttons, play button, pills, chips, focus rings |
//! | [`icons`] | vector icons in one stroke weight |
//! | [`reactions`] | the 6 × 2 tray and the faces rising over the film |
//! | [`who_pressed`] | a friend's face on the button they pressed, for 3 s |
//! | [`autohide`] | controls fade after 2.5 s still, with the keep-visible rules |
//! | [`toast`] | info/success toasts that fade, errors that wait for their cause |
//! | [`keymap`] | the keyboard map and shortcut sheet |
//! | [`motion`] | easing, reduced motion, the sparkle → panel morph |
//! | [`logo`] | the Peek TV mark and the window icon |
//! | [`mobile`] | the phone layer: layouts, gestures, back, sheets, bottom bar, big controls |
//!
//! See `HANDOFF.md` for where each piece goes in `main.rs`, and `ANDROID.md` for the phone.

pub mod autohide;
pub mod avatar;
pub mod contrast;
pub mod glass;
pub mod icons;
pub mod identity;
pub mod keymap;
pub mod logo;
pub mod bidi;
pub mod mobile;
pub mod motion;
pub mod reactions;
pub mod theme;
pub mod toast;
pub mod tokens;
pub mod who_pressed;
pub mod widgets;

pub use egui;
pub use glow;
