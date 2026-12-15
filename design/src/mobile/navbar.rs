//! The bottom bar: Home, Library, History, You. Hidden while watching.

use super::tokens::{NAVBAR_H, text};
use crate::icons::{self, Icon};
use crate::theme;
use crate::tokens::color;
use egui::{Rect, Sense, Ui, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Library,
    History,
    You,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Home, Tab::Library, Tab::History, Tab::You];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Library => "Library",
            Tab::History => "History",
            Tab::You => "You",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Tab::Home => Icon::Home,
            Tab::Library => Icon::Library,
            Tab::History => Icon::History,
            Tab::You => Icon::Person,
        }
    }
}

/// Paints the bar along the bottom of `screen` (above `bottom_inset`). Returns a tab if tapped.
pub fn navbar(ui: &mut Ui, screen: Rect, bottom_inset: f32, active: Tab) -> Option<Tab> {
    let bar = Rect::from_min_max(
        pos2(screen.left(), screen.bottom() - bottom_inset - NAVBAR_H),
        screen.right_bottom(),
    );
    let p = ui.painter();
    // Halfway between the ground and the cards, as on the guides.
    p.rect_filled(bar, 0.0, color::NIGHT.lerp_to_gamma(color::NIGHT_2, 0.6));
    p.hline(
        bar.x_range(),
        bar.top(),
        egui::Stroke::new(1.0_f32, color::SMOKE),
    );
    let w = bar.width() / 4.0;
    let mut picked = None;
    for (i, tab) in Tab::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(bar.left() + w * i as f32, bar.top()),
            vec2(w, NAVBAR_H),
        );
        let resp = ui.interact(cell, ui.id().with(("nav", i)), Sense::click());
        let on = *tab == active;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, tab.label())
        });
        let pill =
            Rect::from_center_size(pos2(cell.center().x, cell.top() + 27.0), vec2(60.0, 32.0));
        let p = ui.painter();
        if on {
            p.rect_filled(pill, 16.0, crate::tokens::rgba(0xFF, 0xB5, 0x47, 46));
        }
        icons::paint(
            p,
            Rect::from_center_size(pill.center(), Vec2::splat(22.0)),
            tab.icon(),
            if on { color::AMBER } else { color::TEXT_2 },
        );
        let font = if on {
            theme::semibold(text::CAPTION)
        } else {
            theme::medium(text::CAPTION)
        };
        p.text(
            pos2(cell.center().x, pill.bottom() + 12.0),
            egui::Align2::CENTER_CENTER,
            tab.label(),
            font,
            if on { color::WOOL } else { color::TEXT_3 },
        );
        theme::focus_ring(p, pill, crate::tokens::radius::PILL, &resp);
        if resp.clicked() && !on {
            picked = Some(*tab);
        }
    }
    picked
}
