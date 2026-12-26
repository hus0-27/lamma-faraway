//! Friends on Home: the people you have watched with, whether their Lamma is open, the room
//! they are in, and the films you have watched together.

use crate::ld::avatar::Source;
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common::{self as common, Look};
use crate::App;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// "today", "yesterday", "on Friday", "on 3 Dec".
pub fn when(unix_seconds: i64) -> String {
    let Some(then) = chrono::DateTime::from_timestamp(unix_seconds, 0).map(|t| t.with_timezone(&chrono::Local)) else { return String::new() };
    let days = (chrono::Local::now().date_naive() - then.date_naive()).num_days();
    match days {
        ..=0 => "today".into(),
        1 => "yesterday".into(),
        2..=6 => format!("on {}", then.format("%A")),
        _ => format!("on {}", then.format("%-d %b")),
    }
}

/// A small "online" dot on a face.
pub fn online_dot(painter: &egui::Painter, face: Rect, ring: Color32) {
    let at = face.right_bottom() - Vec2::splat(face.width() * 0.14);
    let r = (face.width() * 0.11).max(4.0);
    painter.circle_filled(at, r + 2.0, ring);
    painter.circle_filled(at, r, color::TEAL);
}

enum Want {
    Join(String),
    Forget(String),
}

impl App {
    /// Friends, between the room cards and the library. Nothing shows until you have
    /// watched with someone.
    pub(crate) fn friends_section(&mut self, ui: &mut Ui) {
        if self.friends.list.is_empty() {
            return;
        }
        let visible = self.prefs.show_online;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            common::label(ui, "Friends", theme::semibold(text::TITLE), color::WOOL);
            let online = self.friends.iter().filter(|f| self.friend_now(&f.id).is_some()).count();
            if visible && online > 0 {
                common::label(ui, format!("{online} online"), theme::mono(text::SMALL), color::TEAL);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let note = if visible { "People you've watched with. They show as online while their Lamma is open." } else { "You're hidden from friends, so you don't see them either. Settings → Sharing." };
                common::label(ui, note, theme::body(text::SMALL), color::TEXT_2);
            });
        });
        ui.add_space(12.0);
        let mut want = None;
        let mut avatars = std::mem::take(&mut self.avatars);
        egui::ScrollArea::horizontal().id_salt("friends").auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let friends: Vec<lamma_core::friends::Friend> = self.friends.list.clone();
                for friend in &friends {
                    let now = self.friend_now(&friend.id).cloned();
                    let invited = self.invitations.get(&friend.id).cloned();
                    let in_room_with_me = self.members.get(&friend.id).is_some_and(|m| m.fresh());
                    let (rect, response) = ui.allocate_exact_size(vec2(268.0, 104.0), Sense::click());
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                    let painter = ui.painter();
                    painter.rect_filled(rect, radius::PANEL, color::NIGHT_2);
                    painter.rect_filled(rect, radius::PANEL, color::WHITE_08.gamma_multiply(hover * 0.6));
                    let edge = if invited.is_some() { color::AMBER.gamma_multiply(0.8) } else if now.as_ref().is_some_and(|s| s.room.is_some()) { color::TEAL.gamma_multiply(0.6) } else { color::LINE };
                    painter.rect_stroke(rect, radius::PANEL, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
                    let face = Rect::from_min_size(rect.min + vec2(16.0, 16.0), Vec2::splat(52.0));
                    let seen = now.is_some() || in_room_with_me;
                    avatars.paint(painter, face, friend.identity.character, friend.identity.face, Some(friend.identity.badge), Source::Auto, if seen || !visible { Color32::WHITE } else { Color32::from_gray(185) });
                    if seen {
                        online_dot(painter, face, color::NIGHT_2);
                    }
                    let x = face.right() + 14.0;
                    // Their room: one press to go in.
                    let room_code = (invited.is_some() || now.as_ref().is_some_and(|s| s.room.is_some())) && !in_room_with_me;
                    let width = rect.right() - x - 14.0;
                    let narrow = if room_code { width - 80.0 } else { width };
                    let name = common::elided(painter, &friend.name, theme::semibold(16.0), color::WOOL, narrow);
                    painter.galley(pos2(x, rect.top() + 16.0), name, color::WOOL);
                    let films = friend.films.len();
                    let (line, tint) = match (&invited, &now, in_room_with_me) {
                        (Some((film, _)), _, _) if !film.is_empty() => (format!("Asks you over · {film}"), color::AMBER),
                        (Some(_), _, _) => ("Asks you over".to_string(), color::AMBER),
                        (_, _, true) => ("Here with you".to_string(), color::TEAL),
                        (_, Some(status), _) => match &status.room {
                            Some(room) if room.film.is_empty() => ("In a room".to_string(), color::TEAL),
                            Some(room) => (format!("Watching {}", room.film), color::TEAL),
                            None if self.gets_a_film(&friend.id) => (lamma_core::tonight::words::GETTING.to_string(), color::TEXT_2),
                            None => ("Online".to_string(), color::TEAL),
                        },
                        _ => (format!("Together {}", when(friend.last)), color::TEXT_2),
                    };
                    let line = common::elided(painter, &line, theme::medium(text::SMALL), tint, narrow);
                    painter.galley(pos2(x, rect.top() + 40.0), line, tint);
                    let count = format!("{films} film{} · {} evening{}", if films == 1 { "" } else { "s" }, friend.evenings(), if friend.evenings() == 1 { "" } else { "s" });
                    let count = common::elided(painter, &count, theme::mono(11.5), color::TEXT_3, narrow);
                    painter.galley(pos2(x, rect.top() + 62.0), count, color::TEXT_3);
                    if room_code {
                        let spot = Rect::from_min_size(pos2(rect.right() - 82.0, rect.center().y - 22.0), vec2(70.0, 44.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(spot));
                        if common::button(&mut child, "Join", None, Look::Amber, true).clicked() {
                            want = Some(Want::Join(friend.id.clone()));
                        }
                    }
                    // Hover: the films you watched together.
                    let mut tip = format!("{}\n", friend.name);
                    if let Some(status) = now.as_ref().and_then(|s| s.room.as_ref()) {
                        tip += &format!("In a room with {}\n", status.people.join(", "));
                    }
                    tip += &format!("Watching together since {}\n", when(friend.first).trim_start_matches("on "));
                    for film in friend.films.iter().take(8) {
                        tip += &format!("\n{} · {}", film.title, when(film.last));
                    }
                    let response = response.on_hover_text(tip);
                    response.context_menu(|ui| {
                        if ui.button(format!("Forget {}", friend.name)).on_hover_text("They come back if you watch together again").clicked() {
                            want = Some(Want::Forget(friend.id.clone()));
                            ui.close_menu();
                        }
                    });
                }
            });
        });
        self.avatars = avatars;
        match want {
            Some(Want::Join(id)) => self.join_friend(&id),
            Some(Want::Forget(id)) => self.forget_friend(&id),
            None => {}
        }
        ui.add_space(30.0);
    }
}
