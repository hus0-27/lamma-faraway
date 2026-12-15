//! Lamma Faraway on Android. Rooms, syncing, history and the film player come from
//! `lamma_core`, looks from `lamma_design`; this crate holds the phone's screens and the
//! thin layer between them and Android.
//!
//! * `shell`: Android calls in (a frame, a touch, a typed letter) and we call back.
//! * `app`: everything the phone app keeps between frames, and which screen shows.
//! * `home`: the home screen.
//! * `field`: a text box. Android does the typing, so every keyboard works.
//! * `friends`: who this person has watched with, kept on the phone.

// Only Android calls in, so on a computer most of this looks unused. Until the screens that
// type and open films are built, so do those parts in a build without the check page.
#![cfg_attr(not(all(target_os = "android", feature = "check")), allow(dead_code))]

mod app;
#[cfg(feature = "check")]
mod check;
mod field;
mod friends;
mod home;
#[cfg(target_os = "android")]
mod shell;
