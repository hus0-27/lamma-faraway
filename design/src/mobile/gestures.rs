//! Touch gestures on the film.
//!
//! | Gesture | Means |
//! |---|---|
//! | tap | show or hide the controls |
//! | double-tap the left or right third | back or ahead 10 s; each extra quick tap adds 10 s |
//! | hold | open the reactions; slide to one and let go to send it |
//! | swipe up | open the chat |
//! | swipe right | close the chat (on the chat) |
//! | pinch | fill the screen or fit the picture |
//!
//! [`Recognizer`] is pure (feed it touches with times, get gestures back), so it is tested
//! without a device. [`GestureReader`] feeds it from egui's input each frame.

use super::tokens::gesture as g;
use egui::{Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// Show or hide controls.
    Tap(Pos2),
    /// A double-tap run is going on: draw the ripple with this total ("−20 s").
    SeekStep {
        side: Side,
        total: f64,
    },
    /// The run ended: seek the room by `by` seconds (negative = back). One message, not one per tap.
    SeekCommit {
        by: f64,
    },
    /// Finger held still: open the reaction tray around `at`.
    HoldStart(Pos2),
    /// While holding: highlight the reaction under the finger.
    HoldMove(Pos2),
    /// Let go: send the reaction under the finger, if any, and close the tray.
    HoldEnd(Pos2),
    SwipeUp,
    SwipeDown,
    SwipeLeft,
    SwipeRight,
    /// Pinch out = true (fill the screen), pinch in = false (fit the picture).
    Pinch {
        fill: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(Pos2, f64),
    Move(Pos2, f64),
    Up(Pos2, f64),
    /// Two-finger zoom factor this frame (1.0 = none).
    Zoom(f32),
}

#[derive(Default, Debug)]
pub struct Recognizer {
    /// Where and when the finger went down.
    down: Option<(Pos2, f64)>,
    moved: bool,
    holding: bool,
    /// A single tap waiting to see if a second one comes.
    pending_tap: Option<(Pos2, f64)>,
    /// A double-tap run: side, total seconds, time of last tap.
    run: Option<(Side, f64, f64)>,
    zoom: f32,
}

impl Recognizer {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            ..Default::default()
        }
    }

    fn side(film: Rect, p: Pos2) -> Option<Side> {
        let zone = film.width() * g::SIDE_ZONE;
        if p.x < film.left() + zone {
            Some(Side::Left)
        } else if p.x > film.right() - zone {
            Some(Side::Right)
        } else {
            None
        }
    }

    /// Feed one touch event. `film` is the film's rect (for the side zones).
    pub fn feed(&mut self, film: Rect, t: Touch, out: &mut Vec<Gesture>) {
        match t {
            Touch::Down(p, now) => {
                self.down = Some((p, now));
                self.moved = false;
                self.holding = false;
            }
            Touch::Move(p, _) => {
                if let Some((start, _)) = self.down {
                    if (p - start).length() > g::SLOP {
                        self.moved = true;
                    }
                    if self.holding {
                        out.push(Gesture::HoldMove(p));
                    }
                }
            }
            Touch::Up(p, now) => {
                let Some((start, _)) = self.down.take() else {
                    return;
                };
                if self.holding {
                    self.holding = false;
                    out.push(Gesture::HoldEnd(p));
                    return;
                }
                let d = p - start;
                if self.moved {
                    if d.length() >= g::SWIPE {
                        out.push(if d.x.abs() > d.y.abs() {
                            if d.x > 0.0 {
                                Gesture::SwipeRight
                            } else {
                                Gesture::SwipeLeft
                            }
                        } else if d.y < 0.0 {
                            Gesture::SwipeUp
                        } else {
                            Gesture::SwipeDown
                        });
                    }
                    return;
                }
                self.tap(film, p, now, out);
            }
            Touch::Zoom(z) => {
                self.zoom *= z;
                if self.zoom > 1.15 {
                    out.push(Gesture::Pinch { fill: true });
                    self.zoom = 1.0;
                } else if self.zoom < 0.87 {
                    out.push(Gesture::Pinch { fill: false });
                    self.zoom = 1.0;
                }
            }
        }
    }

    fn tap(&mut self, film: Rect, p: Pos2, now: f64, out: &mut Vec<Gesture>) {
        let side = Self::side(film, p);
        let window = g::DOUBLE_TAP.as_secs_f64();
        // Continue a run: any quick tap on the same side adds another step.
        if let (Some((rs, total, last)), Some(s)) = (self.run, side)
            && rs == s
            && now - last <= window * 2.0
        {
            let total = total + step(s);
            self.run = Some((s, total, now));
            out.push(Gesture::SeekStep { side: s, total });
            return;
        }
        if let Some(s) = side {
            if let Some((q, at)) = self.pending_tap
                && now - at <= window
                && Self::side(film, q) == Some(s)
            {
                self.pending_tap = None;
                let total = step(s);
                self.run = Some((s, total, now));
                out.push(Gesture::SeekStep { side: s, total });
                return;
            }
            // Might become a double tap: wait.
            self.pending_tap = Some((p, now));
        } else {
            self.pending_tap = None;
            out.push(Gesture::Tap(p));
        }
    }

    /// Call every frame with the current time: resolves waiting taps, holds and runs.
    pub fn poll(&mut self, now: f64, out: &mut Vec<Gesture>) {
        let window = g::DOUBLE_TAP.as_secs_f64();
        if let Some((p, at)) = self.pending_tap
            && now - at > window
        {
            self.pending_tap = None;
            out.push(Gesture::Tap(p));
        }
        if let Some((_, total, last)) = self.run
            && now - last > window * 2.0
        {
            self.run = None;
            out.push(Gesture::SeekCommit { by: total });
        }
        if let Some((p, at)) = self.down
            && !self.moved
            && !self.holding
            && now - at >= g::HOLD.as_secs_f64()
        {
            self.holding = true;
            self.pending_tap = None;
            out.push(Gesture::HoldStart(p));
        }
    }

    /// True while something is waiting on time (ask egui to repaint soon).
    pub fn busy(&self) -> bool {
        self.pending_tap.is_some() || self.run.is_some() || (self.down.is_some() && !self.moved)
    }
}

fn step(s: Side) -> f64 {
    match s {
        Side::Left => -g::SEEK_STEP,
        Side::Right => g::SEEK_STEP,
    }
}

/// Reads touches for the film from egui. Keep one in your app.
#[derive(Default)]
pub struct GestureReader {
    pub recognizer: Recognizer,
}

impl GestureReader {
    pub fn new() -> Self {
        Self {
            recognizer: Recognizer::new(),
        }
    }

    /// Gestures on `film` this frame. Ignores touches that start on a control (`blocked`
    /// is true when egui already used the pointer, e.g. a button was pressed).
    pub fn read(&mut self, ctx: &egui::Context, film: Rect, blocked: bool) -> Vec<Gesture> {
        let mut out = Vec::new();
        let (events, now, zoom) = ctx.input(|i| (i.events.clone(), i.time, i.zoom_delta()));
        for e in events {
            let t = match e {
                egui::Event::PointerButton {
                    pos,
                    pressed: true,
                    button: egui::PointerButton::Primary,
                    ..
                } => {
                    if blocked || !film.contains(pos) {
                        continue;
                    }
                    Touch::Down(pos, now)
                }
                egui::Event::PointerButton {
                    pos,
                    pressed: false,
                    button: egui::PointerButton::Primary,
                    ..
                } => Touch::Up(pos, now),
                egui::Event::PointerMoved(pos) => Touch::Move(pos, now),
                _ => continue,
            };
            self.recognizer.feed(film, t, &mut out);
        }
        if (zoom - 1.0).abs() > 0.001 {
            self.recognizer.feed(film, Touch::Zoom(zoom), &mut out);
        }
        self.recognizer.poll(now, &mut out);
        if self.recognizer.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    fn film() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(780.0, 360.0))
    }
    fn tap(r: &mut Recognizer, p: Pos2, t: f64, out: &mut Vec<Gesture>) {
        r.feed(film(), Touch::Down(p, t), out);
        r.feed(film(), Touch::Up(p, t + 0.05), out);
    }

    #[test]
    fn centre_tap_toggles_at_once() {
        let mut r = Recognizer::new();
        let mut out = vec![];
        tap(&mut r, pos2(390.0, 180.0), 0.0, &mut out);
        assert_eq!(out, vec![Gesture::Tap(pos2(390.0, 180.0))]);
    }

    #[test]
    fn side_tap_waits_then_taps() {
        let mut r = Recognizer::new();
        let mut out = vec![];
        tap(&mut r, pos2(40.0, 180.0), 0.0, &mut out);
        assert!(out.is_empty());
        r.poll(0.5, &mut out);
        assert_eq!(out, vec![Gesture::Tap(pos2(40.0, 180.0))]);
    }

    #[test]
    fn double_tap_runs_and_commits_once() {
        let mut r = Recognizer::new();
        let mut out = vec![];
        tap(&mut r, pos2(700.0, 180.0), 0.0, &mut out);
        tap(&mut r, pos2(705.0, 182.0), 0.2, &mut out);
        tap(&mut r, pos2(700.0, 180.0), 0.5, &mut out);
        assert_eq!(
            out,
            vec![
                Gesture::SeekStep {
                    side: Side::Right,
                    total: 10.0
                },
                Gesture::SeekStep {
                    side: Side::Right,
                    total: 20.0
                }
            ]
        );
        out.clear();
        r.poll(2.0, &mut out);
        assert_eq!(out, vec![Gesture::SeekCommit { by: 20.0 }]);
    }

    #[test]
    fn hold_slide_release() {
        let mut r = Recognizer::new();
        let mut out = vec![];
        r.feed(film(), Touch::Down(pos2(300.0, 200.0), 0.0), &mut out);
        r.poll(0.6, &mut out);
        assert_eq!(out, vec![Gesture::HoldStart(pos2(300.0, 200.0))]);
        r.feed(film(), Touch::Move(pos2(340.0, 150.0), 0.7), &mut out);
        r.feed(film(), Touch::Up(pos2(340.0, 150.0), 0.8), &mut out);
        assert_eq!(
            out[1..],
            [
                Gesture::HoldMove(pos2(340.0, 150.0)),
                Gesture::HoldEnd(pos2(340.0, 150.0))
            ]
        );
    }

    #[test]
    fn swipes_and_pinch() {
        let mut r = Recognizer::new();
        let mut out = vec![];
        r.feed(film(), Touch::Down(pos2(400.0, 300.0), 0.0), &mut out);
        r.feed(film(), Touch::Move(pos2(400.0, 200.0), 0.1), &mut out);
        r.feed(film(), Touch::Up(pos2(400.0, 200.0), 0.15), &mut out);
        assert_eq!(out, vec![Gesture::SwipeUp]);
        out.clear();
        r.feed(film(), Touch::Zoom(1.1), &mut out);
        r.feed(film(), Touch::Zoom(1.1), &mut out);
        assert_eq!(out, vec![Gesture::Pinch { fill: true }]);
    }
}
