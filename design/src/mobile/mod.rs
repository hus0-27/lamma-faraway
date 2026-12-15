//! The phone (Android) layer of the design system.
//!
//! Everything in the rest of the crate (tokens, theme, glass, avatars, identity, reactions,
//! toasts, motion) is shared with the desktop. This module adds what a phone needs on top:
//!
//! | Module | What it gives you |
//! |---|---|
//! | [`tokens`] | touch sizes, the phone type scale, edge margins, sheet and bar sizes |
//! | [`insets`] | safe areas (status bar, gesture bar, camera cut-out) |
//! | [`layout`] | the upright and sideways watching layouts, as rects |
//! | [`gestures`] | tap, double-tap a side, hold, swipe up, swipe right, pinch |
//! | [`back`] | what the Android back gesture closes, in order |
//! | [`sheet`] | bottom sheets with a drag handle and a scrim |
//! | [`shelf`] | a row of cards that scrolls sideways inside a page that scrolls up and down |
//! | [`scene`] | the little landscapes that stand in for a film with no picture yet |
//! | [`navbar`] | the bottom bar: Home, Library, History, You |
//! | [`widgets`] | big buttons, filter chips, 3-way switches, toggles, list rows, seats, the crown |
//!
//! The screens these build are on the design canvas's four Android boards and in
//! `guides/` (one picture per screen). `ANDROID.md` says where each piece goes.

pub mod back;
pub mod gestures;
pub mod insets;
pub mod layout;
pub mod navbar;
pub mod scene;
pub mod sheet;
pub mod shelf;
pub mod tokens;
pub mod widgets;
