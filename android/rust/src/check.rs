//! Only in a build made with `./build.sh check`: a page under "You" that tries the base on
//! a phone: typing, and the film player with its subtitles.

use crate::app::{App, Ask};
use egui::{Align2, Color32, Rect, Ui, UiBuilder, pos2, vec2};
use lamma_core::session::Session;
use lamma_design::mobile::tokens::EDGE;
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color};

#[derive(Default)]
pub struct Check {
    words: String,
    typed: Vec<String>,
}

impl Check {
    pub fn take_in(&mut self, session: &mut Session, film: Option<i32>) {
        if let (Some(file), Some(player)) = (film, &session.player) {
            // Silent: whoever holds the phone may be on a call.
            let _ = player.mpv.set_property("mute", true);
            player.load(&format!("fdclose://{file}"), true);
        }
    }
}

impl App {
    pub fn check_tab(&mut self, ui: &mut Ui, page: Rect, above_keyboard: f32) {
        let film = Rect::from_min_size(page.min, vec2(page.width(), (page.width() * 9.0 / 16.0).round()));
        let ppp = ui.ctx().pixels_per_point();
        let p = ui.painter().clone();
        p.rect_filled(film, 0.0, Color32::BLACK);
        let mut player = "No player".to_string();
        if let Some(mpv) = &mut self.session.player {
            mpv.render([(film.width() * ppp) as i32, (film.height() * ppp) as i32]);
            p.image(mpv.texture_id, film, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let get = |name: &str| mpv.get_string(name).unwrap_or("-".into());
            player = format!("{} {}x{} {} {} fps\n{} s  late {}  skipped {}", get("video-format"), get("video-params/w"), get("video-params/h"), get("hwdec-current"), get("container-fps"), get("time-pos"), get("frame-drop-count"), get("decoder-frame-drop-count"));
        }
        let left = page.left() + EDGE;
        p.text(pos2(left, film.bottom() + 8.0), Align2::LEFT_TOP, player, theme::mono(12.0), color::TEXT_2);

        let row = Rect::from_min_size(pos2(left, film.bottom() + 48.0), vec2(page.width() - 2.0 * EDGE, 56.0));
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if widgets::button(&mut buttons, "Open a film", None, Kind::Secondary, None, true).clicked() {
            self.asks.push(Ask::PickFilm { folder: "Movies/Lamma-test".into() });
        }

        let mut y = row.bottom() - 4.0;
        for line in self.check.typed.iter().rev().take(4) {
            y += 24.0;
            p.text(pos2(left, y), Align2::LEFT_TOP, bidi::visual(line), theme::body(16.0), color::WOOL);
        }

        let bottom = (page.bottom() - 12.0).min(above_keyboard - 12.0);
        let field = Rect::from_min_max(pos2(left, bottom - 48.0), pos2(page.right() - EDGE, bottom));
        if self.typing.field(ui, &mut self.asks, field, "check", &mut self.check.words, "Type here") {
            self.check.typed.push(std::mem::take(&mut self.check.words));
        }
    }
}
