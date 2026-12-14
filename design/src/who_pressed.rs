//! When a friend presses a control, that button shows their face for 3 s and a toast says
//! what happened. A newer press on the same button replaces the older one (no stacking).
//! Your own presses show nothing.

use crate::identity::Identity;
use crate::tokens::motion as t;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What was pressed. Play and Pause share a button, so they share a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Play,
    Pause,
    Back10,
    Forward10,
    Seek,
    Mute,
    Unmute,
    Volume,
    Sync,
    Subtitles,
}

/// The button a press shows on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    PlayPause,
    Back10,
    Forward10,
    SeekBar,
    Sound,
    Sync,
    Subtitles,
}

impl Control {
    pub fn slot(self) -> Slot {
        match self {
            Control::Play | Control::Pause => Slot::PlayPause,
            Control::Back10 => Slot::Back10,
            Control::Forward10 => Slot::Forward10,
            Control::Seek => Slot::SeekBar,
            Control::Mute | Control::Unmute | Control::Volume => Slot::Sound,
            Control::Sync => Slot::Sync,
            Control::Subtitles => Slot::Subtitles,
        }
    }

    /// Toast text: "Yacine paused".
    pub fn sentence(self, who: &str) -> String {
        let what = match self {
            Control::Play => "pressed play",
            Control::Pause => "paused",
            Control::Back10 => "went back 10 s",
            Control::Forward10 => "skipped ahead 10 s",
            Control::Seek => "jumped to a new spot",
            Control::Mute => "muted their sound",
            Control::Unmute => "unmuted their sound",
            Control::Volume => "changed their volume",
            Control::Sync => "synced everyone",
            Control::Subtitles => "changed the subtitles",
        };
        format!("{who} {what}")
    }
}

#[derive(Clone, Debug)]
pub struct Press {
    pub who: String,
    pub identity: Option<Identity>,
    pub control: Control,
    pub at: Instant,
}

pub struct WhoPressed {
    presses: HashMap<Slot, Press>,
    hold: Duration,
}

impl Default for WhoPressed {
    fn default() -> Self {
        Self {
            presses: HashMap::new(),
            hold: t::WHO_PRESSED,
        }
    }
}

impl WhoPressed {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a friend's press. Returns the toast sentence.
    pub fn record(&mut self, control: Control, who: &str, identity: Option<Identity>) -> String {
        self.presses.insert(
            control.slot(),
            Press {
                who: who.to_owned(),
                identity,
                control,
                at: Instant::now(),
            },
        );
        control.sentence(who)
    }

    /// The press showing on `slot`, with its opacity (fades over the last 300 ms).
    pub fn showing(&self, slot: Slot) -> Option<(&Press, f32)> {
        let p = self.presses.get(&slot)?;
        let age = p.at.elapsed();
        if age >= self.hold {
            return None;
        }
        let left = (self.hold - age).as_secs_f32();
        Some((p, (left / 0.3).min(1.0)))
    }

    /// Call each frame; asks egui to repaint while a face is up.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.presses.retain(|_, p| p.at.elapsed() < self.hold);
        if !self.presses.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    pub fn any(&self) -> bool {
        !self.presses.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_press_replaces_on_the_same_button() {
        let mut w = WhoPressed::new();
        w.record(Control::Play, "Yacine", None);
        w.record(Control::Pause, "Rania", None);
        let (p, _) = w.showing(Slot::PlayPause).unwrap();
        assert_eq!(p.who, "Rania");
        assert!(w.showing(Slot::Sync).is_none());
        assert_eq!(
            Control::Forward10.sentence("Amine"),
            "Amine skipped ahead 10 s"
        );
    }
}
