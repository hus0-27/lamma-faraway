//! Lamma Faraway on Android. Rooms, syncing, history and the film player come from
//! `lamma_core`, looks from `lamma_design`; this crate holds the phone's screens and the
//! thin layer between them and Android.
//!
//! * `shell`: Android calls in (a frame, a touch, a typed letter) and we call back.
//! * `app`: everything the phone app keeps between frames, and which screen shows.
//! * `glide`: a flicked list goes on by itself, like Android's own.
//! * `home`: the home screen.
//! * `invite`: a friend asking us over, on the whole screen.
//! * `join`: the sheet a friend's code goes into.
//! * `lists`: the watch lists with friends, and what other apps share with Lamma.
//! * `lobby`: the room before the film.
//! * `me`: your name, character, colour and face.
//! * `relay`: a relay of one's own.
//! * `room`: what opens over a room: leaving, settings, getting the film, chat.
//! * `watch`: the film, its room and its chat. `controls`: the buttons over it and the timeline.
//!   `react`: reactions. `behind`: the room while Lamma isn't on the screen.
//! * `skips`: the scenes a room skips.
//! * `updates`: new versions of Lamma, on Home and in the settings.
//! * `veil`: the blurred screen behind a sheet.
//! * `field`: a text box. Android does the typing, so every keyboard works.
//! * `friends`: the friends on Home, the sheet about one, and asking them over.
//! * `you`: the settings.

// Only Android calls in, so on a computer most of this looks unused. Until the screens that
// type and open films are built, so do those parts in a build without the check page.
#![cfg_attr(not(all(target_os = "android", feature = "check")), allow(dead_code))]

// Emoji in chat are drawn by the desktop's own file, which looks for these two names.
extern crate self as eframe;
pub use egui;
use lamma_design as ld;
#[path = "../../../src/emoji.rs"]
#[allow(dead_code)]
mod emoji;
mod evening;

mod app;
mod behind;
#[cfg(feature = "check")]
mod check;
mod controls;
mod curtain;
mod field;
mod friends;
mod glide;
mod home;
mod invite;
mod join;
mod lists;
mod lobby;
mod me;
mod offer;
mod past;
mod react;
mod relay;
mod room;
#[cfg(test)]
mod shots;
mod skips;
mod watch;
#[cfg(target_os = "android")]
mod shell;
mod updates;
mod veil;
mod you;
