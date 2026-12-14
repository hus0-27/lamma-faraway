//! Controls fade out after 2.5 s of stillness, and come back on any movement or key.
//!
//! They never hide while the film is paused, while the pointer is over them, while one of
//! them has keyboard focus, while a menu or the reaction tray is open, or while you type.

use crate::motion::Motion;
use crate::tokens::motion as t;
use egui::{Context, CursorIcon, Id};
use std::time::{Duration, Instant};

/// Reasons to keep the controls up this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keep {
    pub paused: bool,
    pub pointer_over_controls: bool,
    pub focus_in_controls: bool,
    pub menu_open: bool,
    pub tray_open: bool,
    pub typing: bool,
    pub in_lobby: bool,
}

impl Keep {
    fn any(&self) -> bool {
        self.paused
            || self.pointer_over_controls
            || self.focus_in_controls
            || self.menu_open
            || self.tray_open
            || self.typing
            || self.in_lobby
    }
}

pub struct AutoHide {
    /// Hidden on purpose (Esc): only moving the pointer brings them back, not keys.
    held_down: bool,
    last_activity: Instant,
    idle: Duration,
    id: Id,
}

impl Default for AutoHide {
    fn default() -> Self {
        Self {
            held_down: false,
            last_activity: Instant::now(),
            idle: t::AUTOHIDE,
            id: Id::new("lamma-autohide"),
        }
    }
}

impl AutoHide {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call once per frame before painting controls. Returns their opacity (0–1).
    /// `pointer_over_film`: hide the cursor too while the controls are hidden.
    pub fn update(
        &mut self,
        ctx: &Context,
        motion: &Motion,
        keep: Keep,
        pointer_over_film: bool,
    ) -> f32 {
        let moved = ctx.input(|i| {
            i.pointer.is_moving() || i.pointer.any_down() || i.raw_scroll_delta != egui::Vec2::ZERO
        });
        let typed = ctx.input(|i| {
            !i.keys_down.is_empty()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
                    )
                })
        });
        if moved || (typed && !self.held_down) {
            self.held_down = false;
            self.last_activity = Instant::now();
        }
        let idle_for = self.last_activity.elapsed();
        let visible = keep.any() || idle_for < self.idle;
        let alpha =
            ctx.animate_bool_with_time(self.id, visible, motion.fading(t::BASE).as_secs_f32());
        if visible && !keep.any() {
            ctx.request_repaint_after(
                self.idle.saturating_sub(idle_for) + Duration::from_millis(16),
            );
        }
        if !visible && alpha <= 0.0 && pointer_over_film {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        alpha
    }

    /// Force the controls up (e.g. a friend pressed something and the who-pressed face shows).
    pub fn wake(&mut self) {
        self.held_down = false;
        self.last_activity = Instant::now();
    }

    /// Hide the controls now (e.g. Esc), as if the pointer had been still for a while.
    pub fn hide_now(&mut self) {
        if let Some(long_ago) = Instant::now().checked_sub(self.idle + Duration::from_millis(50)) {
            self.last_activity = long_ago;
            self.held_down = true;
        }
    }

    pub fn visible_now(&self) -> bool {
        self.last_activity.elapsed() < self.idle
    }
}
