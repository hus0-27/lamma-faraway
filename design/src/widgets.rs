//! Controls in the Lamma style: glass dock buttons, the play button, pills.
//! All have hover, press, focus and disabled states, an accessible name and a tooltip.

use crate::avatar::{AvatarKit, Source};
use crate::glass::{self, Backdrop, GlassKind};
use crate::icons::{self, Icon};
use crate::identity::Identity;
use crate::motion::ease_out_back;
use crate::theme;
use crate::tokens::{color, radius, size, text};
use egui::{Color32, CornerRadius, Id, Rect, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType};

/// What colour a dock button lights up in when it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    None,
    Amber,
    Teal,
    Rose,
    Wool,
    /// A person's colour: the player wears the colour of whoever pressed last.
    Colour(Color32),
}

impl Accent {
    fn color(self) -> Option<Color32> {
        match self {
            Accent::None => None,
            Accent::Amber => Some(color::AMBER),
            Accent::Teal => Some(color::TEAL),
            Accent::Rose => Some(color::ROSE),
            Accent::Wool => Some(color::WOOL),
            Accent::Colour(c) => Some(c),
        }
    }
}

/// A friend's face shown on a button for 3 s after they pressed it.
pub struct Presser<'a> {
    pub identity: &'a Identity,
    pub name: &'a str,
    /// Fade (1 → 0 over the last 300 ms), from `WhoPressed::showing`.
    pub alpha: f32,
    /// How long it has been showing, for the pop-in.
    pub age_secs: f32,
}

pub struct DockButton<'a> {
    pub icon: Icon,
    pub tooltip: &'a str,
    pub accent: Accent,
    /// On/selected (e.g. chat open, tray open, muted).
    pub on: bool,
    pub enabled: bool,
    pub side: f32,
    pub backdrop: Backdrop,
    /// Whole-dock opacity from auto-hide.
    pub alpha: f32,
    pub presser: Option<Presser<'a>>,
}

impl<'a> DockButton<'a> {
    pub fn new(icon: Icon, tooltip: &'a str, backdrop: Backdrop) -> Self {
        Self {
            icon,
            tooltip,
            accent: Accent::None,
            on: false,
            enabled: true,
            side: size::CONTROL,
            backdrop,
            alpha: 1.0,
            presser: None,
        }
    }
    pub fn accent(mut self, a: Accent, on: bool) -> Self {
        self.accent = a;
        self.on = on;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn side(mut self, s: f32) -> Self {
        self.side = s;
        self
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.alpha = a;
        self
    }
    pub fn presser(mut self, p: Option<Presser<'a>>) -> Self {
        self.presser = p;
        self
    }

    pub fn show(self, ui: &mut Ui, avatars: &mut AvatarKit) -> Response {
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.side), sense);
        let label = self.icon.label();
        response
            .widget_info(|| WidgetInfo::selected(WidgetType::Button, self.enabled, self.on, label));
        let corner = if self.side >= size::PLAY {
            radius::L
        } else {
            radius::M
        };
        if !ui.is_rect_visible(rect) || self.alpha <= 0.0 {
            return response;
        }
        let ctx = ui.ctx().clone();
        let hover = ctx.animate_bool_with_time(
            response.id.with("h"),
            response.hovered() && self.enabled,
            0.12,
        );
        let press = ctx.animate_bool_with_time(
            response.id.with("p"),
            response.is_pointer_button_down_on(),
            0.08,
        );
        let painter = ui.painter();
        let a = self.alpha * if self.enabled { 1.0 } else { 0.45 };
        let draw = rect.shrink(press * 1.5);

        let accent = self.accent.color();
        match (accent, self.on) {
            (Some(c), true) => {
                painter.rect_filled(draw, corner, c.gamma_multiply(a));
            }
            _ => {
                glass::paint_with_alpha(painter, draw, corner, GlassKind::Control, self.backdrop, a)
            }
        }
        if hover > 0.0 {
            painter.rect_filled(draw, corner, color::WHITE_08.gamma_multiply(hover * a));
        }
        let fg = if accent.is_some() && self.on {
            color::INK
        } else {
            color::WOOL
        };

        // The presser's face replaces the icon for a moment.
        let icon_rect = Rect::from_center_size(
            draw.center(),
            Vec2::splat(if self.side >= size::PLAY {
                size::ICON_L
            } else {
                size::ICON
            }),
        );
        let face = self.presser.as_ref().map(|p| (p, p.alpha.min(1.0)));
        let icon_alpha = face.map_or(1.0, |(_, f)| 1.0 - f);
        if icon_alpha > 0.0 {
            icons::paint(
                painter,
                icon_rect,
                self.icon,
                fg.gamma_multiply(a * icon_alpha),
            );
        }
        if let Some((p, f)) = face {
            let pop = ease_out_back((p.age_secs / 0.22).min(1.0));
            let side = (self.side - 10.0) * (0.6 + 0.4 * pop);
            let r = Rect::from_center_size(draw.center(), Vec2::splat(side));
            avatars.paint(
                painter,
                r,
                p.identity.character,
                p.identity.face,
                Some(p.identity.badge),
                Source::Auto,
                Color32::WHITE.gamma_multiply(a * f),
            );
        }
        theme::focus_ring(painter, draw, corner, &response);

        let tip = match &self.presser {
            Some(p) => format!("{} — {} pressed this", self.tooltip, p.name),
            None => self.tooltip.to_owned(),
        };
        response.on_hover_text(tip)
    }
}

/// The play/pause button (52 pt) in a person's colour.
pub fn play_button_in(
    ui: &mut Ui,
    avatars: &mut AvatarKit,
    paused: bool,
    backdrop: Backdrop,
    alpha: f32,
    presser: Option<Presser<'_>>,
    colour: Color32,
) -> Response {
    let icon = if paused { Icon::Play } else { Icon::Pause };
    DockButton::new(icon, "Play or pause (Space)", backdrop)
        .accent(Accent::Colour(colour), true)
        .side(size::PLAY)
        .alpha(alpha)
        .presser(presser)
        .show(ui, avatars)
}

/// The amber play/pause button (52 pt).
pub fn play_button(
    ui: &mut Ui,
    avatars: &mut AvatarKit,
    paused: bool,
    backdrop: Backdrop,
    alpha: f32,
    presser: Option<Presser<'_>>,
) -> Response {
    let icon = if paused { Icon::Play } else { Icon::Pause };
    DockButton::new(icon, "Play or pause (Space)", backdrop)
        .accent(Accent::Amber, true)
        .side(size::PLAY)
        .alpha(alpha)
        .presser(presser)
        .show(ui, avatars)
}

/// A text pill button (lobby "I'm ready", "Leave room"…). `primary` fills it amber.
pub fn pill_button(ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> Response {
    let font = theme::medium(text::BUTTON);
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font, color::WOOL));
    let size = Vec2::new(galley.size().x + 40.0, 48.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let painter = ui.painter();
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("h"), response.hovered() && enabled, 0.12);
    let (fill, fg) = if primary {
        (color::AMBER, color::INK)
    } else {
        (color::SMOKE, color::WOOL)
    };
    let a = if enabled { 1.0 } else { 0.45 };
    painter.rect_filled(rect, radius::PILL, fill.gamma_multiply(a));
    if hover > 0.0 {
        let lift = if primary {
            Color32::from_white_alpha(28)
        } else {
            color::WHITE_08
        };
        painter.rect_filled(rect, radius::PILL, lift.gamma_multiply(hover));
    }
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        fg.gamma_multiply(a),
    );
    theme::focus_ring(painter, rect, radius::PILL, &response);
    response
}

/// A small status chip: coloured dot + text (ping, drift, "Same file").
pub fn status_chip(ui: &mut Ui, dot: Color32, label: &str, mono: bool) -> Response {
    let font = if mono {
        theme::mono(text::CAPTION)
    } else {
        theme::body(text::CAPTION)
    };
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font, color::TEXT_2));
    let size = Vec2::new(galley.size().x + 28.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius::PILL, color::SMOKE);
    painter.circle_filled(rect.left_center() + Vec2::new(12.0, 0.0), 3.5, dot);
    painter.galley(
        rect.left_center() + Vec2::new(20.0, -galley.size().y / 2.0),
        galley,
        color::TEXT_2,
    );
    response
}

/// Corner radius one step bigger, for focus rings around rounded shapes.
pub fn grow(c: CornerRadius, by: u8) -> CornerRadius {
    CornerRadius {
        nw: c.nw.saturating_add(by),
        ne: c.ne.saturating_add(by),
        sw: c.sw.saturating_add(by),
        se: c.se.saturating_add(by),
    }
}

/// Unique id helper for widgets painted in loops.
pub fn id(parts: impl std::hash::Hash) -> Id {
    Id::new(("lamma", parts))
}
