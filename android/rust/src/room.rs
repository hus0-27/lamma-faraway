//! Inside a room. For now it says who is here and lets you leave; the lobby comes next.

use crate::app::App;
use egui::{Align2, Color32, Context, Rect, Ui, UiBuilder, Vec2, pos2, vec2};
use lamma_design::avatar::Source;
use lamma_design::mobile::sheet::{Floor, Sheet, SheetEvent};
use lamma_design::mobile::tokens::{BUTTON_H_2, EDGE, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, icons, theme, tokens::color};

/// "Leave the party?", asked before leaving a room on purpose.
pub struct Leaving {
    pub open: bool,
    sheet: Sheet,
}

impl Default for Leaving {
    fn default() -> Self {
        Self { open: false, sheet: Sheet::new("leave") }
    }
}

impl App {
    pub fn room_screen(&mut self, ui: &mut Ui, page: Rect) {
        let p = ui.painter().clone();
        let left = page.left() + EDGE;
        let title = widgets::heading(&p, pos2(left, page.top() + 24.0), "You're in the room", text::SCREEN, color::WOOL);
        p.text(title.left_bottom() + vec2(0.0, 8.0), Align2::LEFT_TOP, "The lobby is the next screen to build.", theme::body(text::BODY), color::TEXT_3);
        let mut y = title.bottom() + 56.0;
        let people: Vec<_> = self.session.members.iter().map(|(id, m)| (self.session.identity_of(id), m.name.clone(), m.fresh())).collect();
        if people.is_empty() {
            p.text(pos2(left, y), Align2::LEFT_TOP, "Waiting for your friends to come in…", theme::body(text::BODY), color::TEXT_2);
        }
        for (identity, name, here) in people {
            let face = Rect::from_min_size(pos2(left, y), Vec2::splat(46.0));
            // Someone we stopped hearing from has not left: greyed, with the bad-network sign.
            let tint = if here { Color32::WHITE } else { Color32::from_gray(120) };
            self.avatars.paint(&p, face, identity.character, identity.face, Some(identity.badge), Source::Auto, tint);
            if !here {
                icons::bad_network(&p, face.right_bottom() - Vec2::splat(5.0), 7.0, 1.0);
            }
            p.text(pos2(face.right() + 14.0, face.center().y - 9.0), Align2::LEFT_CENTER, bidi::visual(&name), theme::medium(text::BODY), color::WOOL);
            let note = if here { "Here" } else { "Connection trouble" };
            p.text(pos2(face.right() + 14.0, face.center().y + 11.0), Align2::LEFT_CENTER, note, theme::body(13.0), if here { color::TEAL } else { color::TEXT_3 });
            y += 62.0;
        }
        let button = Rect::from_min_max(pos2(left, page.bottom() - 16.0 - BUTTON_H_2), pos2(page.right() - EDGE, page.bottom() - 16.0));
        let mut row = ui.new_child(UiBuilder::new().max_rect(button));
        if widgets::button(&mut row, "Leave", None, Kind::Danger, None, true).clicked() {
            self.ask_to_leave();
        }
    }

    pub fn ask_to_leave(&mut self) {
        self.leaving.open = true;
        self.veil_wanted = true;
    }

    pub fn leave_sheet(&mut self, ctx: &Context, floor: &Floor, open: bool) {
        self.leaving.open &= self.session.in_room();
        let motion = self.motion;
        let mut sheet = std::mem::replace(&mut self.leaving.sheet, Sheet::new("leave"));
        let event = sheet.show(ctx, floor, open && self.leaving.open, &motion, |ui| self.leave_inside(ui));
        self.leaving.sheet = sheet;
        if event == SheetEvent::Dismissed {
            self.leaving.open = false;
        }
    }

    fn leave_inside(&mut self, ui: &mut Ui) {
        let page = ui.max_rect();
        let p = ui.painter().clone();
        widgets::heading(&p, page.min + vec2(0.0, 35.0), "Leave the party?", text::HEADLINE, color::WOOL);
        let note = if self.session.members.is_empty() { "The room closes when you leave." } else { "Your place in the film stays here for everyone." };
        p.text(page.min + vec2(0.0, 70.0), Align2::LEFT_TOP, note, theme::body(text::SMALL), color::TEXT_3);
        let row = Rect::from_min_size(page.min + vec2(0.0, 112.0), vec2(page.width(), BUTTON_H_2));
        let half = (row.width() - 12.0) / 2.0;
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        buttons.spacing_mut().item_spacing.x = 12.0;
        if widgets::button(&mut buttons, "Stay", None, Kind::Secondary, Some(half), true).clicked() {
            self.leaving.open = false;
        }
        if widgets::button(&mut buttons, "Leave", None, Kind::Danger, Some(half), true).clicked() && self.leaving.open {
            self.leaving.open = false;
            // Says goodbye, and keeps our place in the film for everyone.
            self.session.leave_room();
        }
        ui.allocate_rect(Rect::from_min_max(page.min, row.max), egui::Sense::hover());
    }
}
