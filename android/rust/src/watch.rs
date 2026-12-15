//! Watching. A stand-in until its own screen is built: the film, play, Sync and Leave, so the
//! lobby has somewhere to go.

use crate::app::App;
use crate::lobby::everyone;
use crate::room::Over;
use egui::{Align2, Color32, Pos2, Rect, Ui, UiBuilder, pos2, vec2};
use lamma_core::session::{Act, Stage, clock};
use lamma_design::mobile::tokens::{BUTTON_H_2, EDGE, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color};
use std::time::Instant;

impl App {
    pub fn watch_screen(&mut self, ui: &mut Ui, screen: Rect, safe: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(screen, 0.0, color::NIGHT);
        let sideways = screen.width() > screen.height();
        let film = if sideways { screen } else { Rect::from_min_size(pos2(screen.left(), safe.top()), vec2(screen.width(), (screen.width() * 9.0 / 16.0).round())) };
        p.rect_filled(film, 0.0, Color32::BLACK);
        let ppp = ui.ctx().pixels_per_point();
        if let Some(mpv) = &mut self.session.player {
            mpv.render([(film.width() * ppp) as i32, (film.height() * ppp) as i32]);
            p.image(mpv.texture_id, film, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        if let Stage::Countdown { at } = self.session.stage {
            if self.session.room.countdown > 0 {
                let left = at.saturating_duration_since(Instant::now()).as_secs_f32();
                p.rect_filled(film, 0.0, color::SCRIM);
                p.text(film.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, format!("{}", left.ceil().max(1.0) as u32), theme::semibold(text::COUNTDOWN), color::WOOL);
                p.text(film.center() + vec2(0.0, 66.0), Align2::CENTER_CENTER, "Starting together", theme::medium(text::SMALL), color::TEXT_2);
            }
        }
        let paused = self.session.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let mut y = film.bottom() + 16.0;
        if !sideways {
            let (faces, host) = everyone(self);
            widgets::faces(&p, &mut self.avatars, pos2(EDGE, y), 34.0, &faces, host);
            let time = format!("{} / {}", clock(self.session.my_position().unwrap_or(0.0)), clock(self.session.my_duration()));
            p.text(pos2(screen.right() - EDGE, y + 17.0), Align2::RIGHT_CENTER, time, theme::mono(13.0), color::TEXT_2);
            y += 52.0;
            p.text(pos2(EDGE, y), Align2::LEFT_TOP, "The watching screen is the next one to build.", theme::body(text::SMALL), color::TEXT_3);
        }
        let row = Rect::from_min_max(pos2(safe.left() + EDGE, safe.bottom() - 10.0 - BUTTON_H_2), pos2(safe.right() - EDGE, safe.bottom() - 10.0));
        self.toasts_above = Some(row.top() - 12.0);
        let third = (row.width() - 20.0) / 3.0;
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        buttons.spacing_mut().item_spacing.x = 10.0;
        let on = self.session.stage == Stage::Watching;
        if widgets::button(&mut buttons, if paused { "Play" } else { "Pause" }, None, Kind::Secondary, Some(third), on).clicked() {
            self.session.act(Act::TogglePause);
        }
        if widgets::button(&mut buttons, "Sync", None, Kind::Sync, Some(third), on).clicked() {
            self.session.act(Act::SyncNow);
        }
        if widgets::button(&mut buttons, "Leave", None, Kind::Danger, Some(third), true).clicked() {
            self.open_over(Over::Leave);
        }
        // Pressing the notice about someone who dropped waits for them, like Sync.
        if self.session.toasts.take_pressed().is_some() && on {
            self.session.act(Act::SyncNow);
        }
    }
}
