//! Scenes the room skips: what a skip file marks, and which of it is skipped, for everyone.

use crate::app::App;
use crate::home::line;
use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::skips::Kind;
use lamma_design::mobile::tokens::{TOUCH, text};
use lamma_design::mobile::widgets;
use lamma_design::{theme, tokens::color};

const CORNER: u8 = 16;

/// "−1.5 s", "0 s", "+2 s".
fn shifted(seconds: f64) -> String {
    let words = if seconds.fract().abs() < 0.05 { format!("{:.0}", seconds.abs()) } else { format!("{:.1}", seconds.abs()) };
    let sign = if words == "0" { "" } else if seconds < 0.0 { "−" } else { "+" };
    format!("{sign}{words} s")
}

impl App {
    /// The room's skip file in a card from `left` to `right`, when there is one. Returns where
    /// the next thing goes.
    pub fn skips_card(&mut self, ui: &mut Ui, left: f32, right: f32, top: f32) -> f32 {
        let Some(list) = &self.session.skips else { return top };
        let (name, counts, skipped) = (list.name.clone(), list.counts(), list.chosen(&self.session.skip_filter).len());
        let filter = self.session.skip_filter;
        let p = ui.painter().clone();
        let ground = p.add(egui::Shape::Noop);
        let (x0, x1) = (left + 15.5, right - 15.5);

        let many = if skipped == 1 { "1 scene".to_string() } else { format!("{skipped} scenes") };
        let many = p.layout_no_wrap(many, theme::medium(12.5), color::TEXT_2);
        p.galley(pos2(x1 - many.size().x, top + 24.0 - many.size().y / 2.0), many.clone(), color::TEXT_2);
        let title = p.text(pos2(x0, top + 24.0), Align2::LEFT_CENTER, "Skipping", theme::medium(text::SMALL), color::WOOL);
        let from = line(&p, &name, theme::body(13.0), color::TEXT_3, x1 - many.size().x - 12.0 - title.right() - 8.0);
        p.galley(pos2(title.right() + 8.0, top + 24.0 - from.size().y / 2.0), from, color::TEXT_3);

        // What kind: side by side while they fit.
        let (mut x, mut y) = (x0, top + 42.0);
        for (i, kind) in Kind::ALL.into_iter().enumerate().filter(|(i, _)| counts[*i] > 0) {
            let on = filter.kinds[i];
            let words = format!("{} · {}", kind.label(), counts[i]);
            let galley = p.layout_no_wrap(words.clone(), theme::medium(13.0), if on { color::AMBER } else { color::TEXT_2 });
            let width = galley.size().x + 26.0;
            if x > x0 && x + width > x1 {
                (x, y) = (x0, y + 42.0);
            }
            let hit = Rect::from_min_size(pos2(x, y), vec2(width, TOUCH - 6.0));
            let resp = ui.interact(hit, ui.id().with(("skip", i)), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, &words));
            let chip = Rect::from_center_size(hit.center(), vec2(width, 34.0));
            p.rect_filled(chip, 17, if on { color::AMBER_SOFT } else { color::SMOKE });
            if on {
                p.rect_stroke(chip, 17, Stroke::new(1.0_f32, color::AMBER.gamma_multiply(0.6)), StrokeKind::Inside);
            }
            p.galley(chip.center() - galley.size() / 2.0, galley, Color32::WHITE);
            if resp.clicked() {
                self.session.change_skip_filter(|f| f.kinds[i] = !on);
            }
            x += width + 8.0;
        }
        y += TOUCH;

        let row = |ui: &mut Ui, y: f32| ui.new_child(UiBuilder::new().id_salt(y as i32).max_rect(Rect::from_min_max(pos2(x0, y), pos2(x1, y + TOUCH))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        p.text(pos2(x0, y + TOUCH / 2.0), Align2::LEFT_CENTER, "How strong", theme::body(13.0), color::TEXT_2);
        let mut level = usize::from(filter.from_level.clamp(1, 3)) - 1;
        if widgets::segmented(&mut row(ui, y), &["All", "Medium+", "Strong"], &mut level).changed() {
            self.session.change_skip_filter(|f| f.from_level = level as u8 + 1);
        }
        y += TOUCH;

        // The file may be timed for another copy of the film.
        let label = p.text(pos2(x0, y + TOUCH / 2.0), Align2::LEFT_CENTER, "Timing", theme::body(13.0), color::TEXT_2);
        if filter.shift != 0.0 {
            let words = p.layout_no_wrap("Reset".into(), theme::medium(13.0), color::AMBER);
            let at = Rect::from_min_size(pos2(label.right() + 14.0, label.center().y - words.size().y / 2.0), words.size());
            if crate::lobby::tap(ui, at, "skip-reset", "Reset the timing") {
                self.session.change_skip_filter(|f| f.shift = 0.0);
            }
            p.galley(at.min, words, color::AMBER);
        }
        for (words, by, x) in [("−1 s", -1.0, x1 - 154.0), ("+1 s", 1.0, x1 - 28.0)] {
            if widgets::pill(ui, Rect::from_center_size(pos2(x, y + TOUCH / 2.0), vec2(56.0, 34.0)), words, None).clicked() {
                self.session.change_skip_filter(|f| f.shift += by);
            }
        }
        p.text(pos2(x1 - 91.0, y + TOUCH / 2.0), Align2::CENTER_CENTER, shifted(filter.shift), theme::mono(13.0), color::WOOL);
        let card = Rect::from_min_max(pos2(left, top), pos2(right, y + TOUCH + 5.0));
        p.set(ground, egui::epaint::RectShape::new(card, CORNER, color::NIGHT_2, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside));
        card.bottom() + 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::shifted;

    #[test]
    fn the_shift_reads_plainly() {
        assert_eq!(shifted(0.0), "0 s");
        assert_eq!(shifted(-1.0), "−1 s");
        assert_eq!(shifted(2.5), "+2.5 s");
    }
}
