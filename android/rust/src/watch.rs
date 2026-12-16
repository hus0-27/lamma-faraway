//! Watching. A stand-in until its own screen is built: the film, play, Sync and Leave, so the
//! lobby has somewhere to go.

use crate::app::App;
use crate::lobby::everyone;
use crate::room::Over;
use egui::{Align2, Color32, Id, Pos2, Rect, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::session::{Act, Stage, clock};
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::tokens::{BUTTON_H_2, EDGE, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color};
use std::time::Instant;

impl App {
    pub fn watch_screen(&mut self, ui: &mut Ui, screen: Rect, safe: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(screen, 0.0, color::NIGHT);
        let sideways = screen.width() > screen.height();
        let film = if sideways { screen } else { Rect::from_min_size(pos2(screen.left(), safe.top()), vec2(screen.width(), (screen.width() * 9.0 / 16.0).round())) };
        p.rect_filled(film, 0.0, Color32::BLACK);
        self.film(ui, film);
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
            y += 36.0;
            if self.session.is_owner() {
                let at = Rect::from_min_size(pos2(EDGE, y), Vec2::splat(TOUCH));
                self.cover_button(&mut ui.new_child(UiBuilder::new().max_rect(at)));
            }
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
    }
    /// The film in `at`. Black at once while the room's owner covers it or a scene is being
    /// skipped (nothing slips through), and back with a short fade.
    fn film(&mut self, ui: &Ui, at: Rect) {
        let ctx = ui.ctx();
        let ppp = ctx.pixels_per_point();
        let hidden = self.session.picture_hidden();
        let p = ui.painter_at(at);
        p.rect_filled(at, 0.0, Color32::BLACK);
        if let Some(mpv) = &mut self.session.player {
            mpv.render([(at.width() * ppp) as i32, (at.height() * ppp) as i32]);
            p.image(mpv.texture_id, at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        let shade = ctx.animate_bool_with_time(Id::new("picture-hidden"), hidden.is_some(), 0.25);
        let Some(words) = hidden else {
            if shade > 0.0 {
                p.rect_filled(at, 0.0, Color32::BLACK.gamma_multiply(shade));
            }
            return;
        };
        // The blurred picture behind a sheet was taken before: it goes too.
        self.veil = None;
        p.rect_filled(at, 0.0, Color32::BLACK);
        icons::paint(&p, Rect::from_center_size(at.center() - vec2(0.0, 22.0), Vec2::splat(30.0)), Icon::Cover, color::TEXT_3);
        p.text(at.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, bidi::visual(&words), theme::medium(text::BODY), color::TEXT_2);
        if self.session.covered.is_some() && self.session.is_owner() {
            p.text(at.center() + vec2(0.0, 38.0), Align2::CENTER_CENTER, "Tap the cover button to show the film again", theme::body(13.0), color::TEXT_3);
        }
    }

    /// Covers the picture for everyone, or shows it again. Only the room's owner gets it.
    fn cover_button(&mut self, ui: &mut Ui) {
        let on = self.session.covered.is_some();
        let resp = widgets::icon_button(ui, Icon::Cover, Some(if on { color::ROSE } else { color::SMOKE }), None);
        resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, if on { "Show the film again" } else { "Cover the picture for everyone" }));
        if resp.clicked() {
            self.session.set_cover(!on);
        }
    }
}
