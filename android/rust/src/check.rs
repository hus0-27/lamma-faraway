//! Only in a build made with `./build.sh check`: a page under "You" that tries the base on
//! a phone. Typing, the film player with its subtitles, and joining a room.

use crate::app::{App, Ask};
use egui::{Align2, Color32, Rect, Ui, UiBuilder, pos2, vec2};
use lamma_core::session::{Link, Session};
use lamma_design::mobile::tokens::EDGE;
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color};

#[derive(Default)]
pub struct Check {
    words: String,
    typed: Vec<String>,
}

impl Check {
    pub fn take_in(&mut self, session: &mut Session, pasted: Option<String>, film: Option<i32>) {
        if let Some(code) = pasted {
            session.join_code = code;
            session.join_room();
        }
        if let (Some(file), Some(player)) = (film, &session.player) {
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
        let half = (row.width() - 12.0) / 2.0;
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        buttons.spacing_mut().item_spacing.x = 12.0;
        if widgets::button(&mut buttons, "Open a film", None, Kind::Secondary, Some(half), true).clicked() {
            self.asks.push(Ask::PickFilm { folder: "Movies/Lamma-test".into() });
        }
        if widgets::button(&mut buttons, "Paste and join", None, Kind::Secondary, Some(half), true).clicked() {
            self.asks.push(Ask::Paste);
        }

        let mut y = row.bottom() + 12.0;
        let link = match &self.session.link {
            Link::Solo => self.session.net_error.clone().unwrap_or("Not in a room".into()),
            Link::Connecting => "Joining…".into(),
            Link::InRoom { .. } => {
                let who: Vec<String> = self.session.members.values().map(|m| format!("{} {}", m.name, m.rtt.map_or("…".into(), |ms| format!("{ms:.0} ms")))).collect();
                format!("In the room with: {}", who.join(", "))
            }
        };
        p.text(pos2(left, y), Align2::LEFT_TOP, link, theme::body(14.0), color::TEAL);
        for line in self.check.typed.iter().cloned().chain(self.session.messages.iter().map(|m| format!("{}: {}", m.who, m.text))).rev().take(4) {
            y += 24.0;
            p.text(pos2(left, y), Align2::LEFT_TOP, bidi::visual(&line), theme::body(16.0), color::WOOL);
        }

        let bottom = (page.bottom() - 12.0).min(above_keyboard - 12.0);
        let field = Rect::from_min_max(pos2(left, bottom - 48.0), pos2(page.right() - EDGE, bottom));
        if self.typing.field(ui, &mut self.asks, field, "check", &mut self.check.words, "Message the room") {
            let words = std::mem::take(&mut self.check.words);
            if self.session.in_room() {
                self.session.draft = words;
                self.session.send_message();
            } else if words.len() > 40 && !words.contains(' ') {
                // A room's code, typed in.
                self.session.join_code = words;
                self.session.join_room();
            } else {
                self.check.typed.push(words);
            }
        }
    }
}
