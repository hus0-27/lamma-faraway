//! "You": the settings, in cards as on the guide. What a room shares first, then yours.

use crate::glide::Glide;
use crate::app::App;
use crate::home::broken;
use crate::room::Over;
use egui::epaint::RectShape;
use egui::{Align2, Color32, Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::lock::SOON;
use lamma_design::mobile::tokens::{EDGE, EDGE_TIGHT, text};
use lamma_design::mobile::widgets;
use lamma_design::{theme, tokens::color, tokens::radius};

/// Seconds a chat line stays over the film; 0 is never.
pub const OVERLAY: [(u64, &str); 4] = [(0, "Off"), (4, "4 s"), (6, "6 s"), (10, "10 s")];

/// Cards of rows, drawn downwards.
struct Cards {
    left: f32,
    right: f32,
    y: f32,
    card: Option<(f32, egui::layers::ShapeIdx)>,
    empty: bool,
}

impl Cards {
    fn card(&mut self, ui: &Ui, title: &str) {
        self.end(ui);
        ui.painter().text(pos2(self.left + 4.0, self.y + 12.0), Align2::LEFT_CENTER, title, theme::semibold(13.0), color::TEXT_3);
        self.y += 28.0;
        self.card = Some((self.y, ui.painter().add(Shape::Noop)));
        self.empty = true;
    }

    fn end(&mut self, ui: &Ui) {
        if let Some((top, ground)) = self.card.take() {
            let rect = Rect::from_min_max(pos2(self.left, top), pos2(self.right, self.y));
            ui.painter().set(ground, RectShape::new(rect, radius::XL, color::NIGHT_2, Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.7)), StrokeKind::Inside));
            self.y += 14.0;
        }
    }

    /// A row with its words on the left, and what goes on the right laid out from the edge in.
    fn row(&mut self, ui: &mut Ui, title: &str, note: &str, right: f32) -> (Rect, Ui) {
        let p = ui.painter().clone();
        let notes = if note.is_empty() { Vec::new() } else { broken(&p, note, &theme::body(12.5), self.right - self.left - 34.0 - right, 3.max(2 * note.lines().count())) };
        let height = if notes.is_empty() { 73.0 } else { 46.0 + 17.0 * notes.len() as f32 };
        let rect = Rect::from_min_max(pos2(self.left, self.y), pos2(self.right, self.y + height));
        if !std::mem::take(&mut self.empty) {
            p.hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.7)));
        }
        let first = if notes.is_empty() { rect.center().y } else { rect.top() + 23.0 };
        p.text(pos2(rect.left() + 17.0, first), Align2::LEFT_CENTER, title, theme::body(15.0), color::WOOL);
        for (i, words) in notes.iter().enumerate() {
            p.text(pos2(rect.left() + 17.0, first + 20.0 + 17.0 * i as f32), Align2::LEFT_CENTER, words, theme::body(12.5), color::TEXT_3);
        }
        self.y = rect.bottom();
        let inside = rect.with_max_x(rect.right() - 15.0);
        let own = ui.new_child(UiBuilder::new().id_salt(title).max_rect(inside).layout(egui::Layout::right_to_left(egui::Align::Center)));
        (rect, own)
    }

    fn switch(&mut self, ui: &mut Ui, title: &str, note: &str, mut on: bool) -> Option<bool> {
        let (_, mut own) = self.row(ui, title, note, 64.0);
        widgets::switch(&mut own, title, &mut on).changed().then_some(on)
    }

    /// A switch that is locked for now (`lamma_core::lock`). True when it was pressed.
    fn locked(&mut self, ui: &mut Ui, title: &str) -> bool {
        let (_, mut own) = self.row(ui, title, SOON, 64.0);
        widgets::locked_switch(&mut own, title, SOON).clicked()
    }

    fn choice(&mut self, ui: &mut Ui, title: &str, options: &[&str], mut at: usize) -> Option<usize> {
        let (_, mut own) = self.row(ui, title, "", 0.0);
        widgets::segmented(&mut own, options, &mut at).changed().then_some(at)
    }

    /// A row that opens something, with how it stands now.
    fn opens(&mut self, ui: &mut Ui, title: &str, note: &str, now: &str) -> Response {
        let (rect, _) = self.row(ui, title, note, 110.0);
        let resp = ui.interact(rect, ui.id().with(("opens", title)), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{title}: {now}")));
        if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect.shrink(1.0), 8, Color32::from_white_alpha(6));
        }
        ui.painter().text(pos2(rect.right() - 36.0, rect.center().y), Align2::RIGHT_CENTER, now, theme::body(text::SMALL), color::TEXT_3);
        let c = pos2(rect.right() - 21.0, rect.center().y);
        ui.painter().line(vec![c + vec2(-2.5, -4.5), c + vec2(2.5, 0.0), c + vec2(-2.5, 4.5)], Stroke::new(1.6_f32, color::TEXT_3));
        resp
    }
}

impl App {
    pub fn settings_screen(&mut self, ui: &mut Ui, page: Rect) {
        let mut inside = ui.new_child(UiBuilder::new().max_rect(page));
        inside.set_clip_rect(Rect::from_min_max(pos2(page.left(), ui.max_rect().top()), page.max));
        ScrollArea::vertical().id_salt("you").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).glide(&mut inside, |ui| {
            let start = ui.cursor().min;
            widgets::heading(ui.painter(), pos2(page.left() + EDGE, start.y + 20.0), "Settings", text::SCREEN, color::WOOL);
            let mut cards = Cards { left: page.left() + EDGE_TIGHT, right: page.right() - EDGE_TIGHT, y: start.y + 68.0, card: None, empty: true };
            self.settings_cards(ui, &mut cards);
            cards.end(ui);
            ui.allocate_rect(Rect::from_min_max(start, pos2(page.right(), cards.y + 10.0)), Sense::hover());
        });
    }

    fn settings_cards(&mut self, ui: &mut Ui, cards: &mut Cards) {
        cards.card(ui, "You");
        let me = self.session.my_identity();
        let name = if self.session.prefs.name.is_empty() { "What's your name?".to_string() } else { broken(ui.painter(), &self.session.name, &theme::body(15.0), 190.0, 1).join("") };
        let row = cards.opens(ui, &name, &me.describe(), "");
        self.avatars.paint_identity(ui.painter(), Rect::from_center_size(pos2(row.rect.right() - 60.0, row.rect.center().y), vec2(44.0, 44.0)), &me);
        if row.clicked() {
            self.open_me();
        }

        cards.card(ui, "Room");
        if let Some(i) = cards.choice(ui, "Allowed drift", &["1 s", "2 s", "3 s"], usize::from(self.session.room.margin.clamp(1, 3)) - 1) {
            self.session.change_room(|r| r.margin = i as u8 + 1);
        }
        let counts = [3u8, 5, 0];
        if let Some(i) = cards.choice(ui, "Countdown", &["3 s", "5 s", "Off"], counts.iter().position(|c| *c == self.session.room.countdown).unwrap_or(usize::MAX)) {
            self.session.change_room(|r| r.countdown = counts[i]);
        }
        if let Some(on) = cards.switch(ui, "One character each", "", self.session.room.one_character) {
            self.session.change_room(|r| r.one_character = on);
        }
        if let Some(on) = cards.switch(ui, "Save chat with the film", "", self.session.room.save_chat) {
            self.session.change_room(|r| r.save_chat = on);
        }

        cards.card(ui, "Watching");
        let now = OVERLAY.iter().find(|o| o.0 == self.session.prefs.overlay_seconds).map_or("", |o| o.1);
        if cards.opens(ui, "Chat over the film", "", now).clicked() {
            self.open_over(Over::Overlay);
        }
        if let Some(i) = cards.choice(ui, "Quick emoji", &["Your faces", "Noto"], usize::from(self.session.prefs.emoji_noto)) {
            self.session.prefs.emoji_noto = i == 1;
            self.session.save_prefs();
        }

        cards.card(ui, "Friends");
        if let Some(on) = cards.switch(ui, "Friends see when I'm online", "Only people you've watched with: that Lamma is open, the film in your room, and a way to ask you over. Off: you don't see them either.", self.session.prefs.show_online) {
            self.session.prefs.show_online = on;
            self.session.save_prefs();
            self.session.knock_now();
        }
        if !self.session.films_open() {
            if cards.locked(ui, "Friends can get the film from me") {
                self.session.say_locked();
            }
        } else if let Some(on) = cards.switch(ui, "Friends can get the film from me", "Only people in your room, and only the film you have open.", self.session.prefs.share_file) {
            self.session.prefs.share_file = on;
            self.session.net.share.set_allowed(self.session.gives_films());
            self.session.save_prefs();
            self.session.send_presence();
        }

        cards.card(ui, "Connection");
        let now = if self.session.prefs.relay.is_empty() { "Automatic".to_string() } else { broken(ui.painter(), crate::relay::shown(&self.session.prefs.relay), &theme::body(text::SMALL), 170.0, 1).join("") };
        if cards.opens(ui, "Relay", "", &now).clicked() {
            self.open_relay();
        }

        cards.card(ui, "Updates");
        let (note, button) = self.update_note();
        let (row, mut own) = cards.row(ui, &format!("Lamma {}", crate::updates::version()), &note, 116.0);
        if let Some((label, press)) = button {
            if widgets::button(&mut own, label, None, widgets::Kind::Secondary, Some(108.0), true).clicked() {
                self.press_update(&ui.ctx().clone(), press);
            }
        }
        self.update_bar(ui.painter(), Rect::from_center_size(pos2(row.right() - 65.0, row.center().y), vec2(100.0, 6.0)));
        if let Some(on) = cards.switch(ui, "Tell me about new versions", "Lamma asks its website a few times a day. Nothing is installed until you press Update.", self.session.prefs.look_for_updates) {
            self.session.prefs.look_for_updates = on;
            self.session.save_prefs();
        }

        cards.card(ui, "This phone");
        let now = [None, Some(true), Some(false)].iter().position(|m| *m == self.session.prefs.reduce_motion).unwrap_or(0);
        if let Some(i) = cards.choice(ui, "Reduce motion", &["System", "On", "Off"], now) {
            self.session.prefs.reduce_motion = [None, Some(true), Some(false)][i];
            self.session.save_prefs();
        }
    }
}
