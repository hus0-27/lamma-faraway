//! Fonts and egui style. Call [`install`] once in `App::new`.

use crate::tokens::{color::*, radius, shadow_float, shadow_soft, space, text};
use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, Style, TextStyle,
    Theme, Vec2, vec2,
};
use std::sync::Arc;

const PLEX_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf");
const PLEX_MEDIUM: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf");
const PLEX_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf");
const PLEX_MONO: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
// Arabic letters, including the joined forms that `bidi` shapes text into.
const PLEX_ARABIC: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-Regular.ttf");
const PLEX_ARABIC_MEDIUM: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-Medium.ttf");
const PLEX_ARABIC_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-SemiBold.ttf");
const PLEX_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf");

/// Family names for weights (egui picks faces by family, not by weight).
pub const MEDIUM: &str = "plex-medium";
pub const SEMIBOLD: &str = "plex-semibold";
pub const MONO_MEDIUM: &str = "plex-mono-medium";

/// Regular body text.
pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
/// Buttons, names, labels that need a little weight.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}
/// Titles and headlines.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}
/// Data only: timecodes, ping, drift, file sizes. Never as decoration.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}
pub fn mono_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO_MEDIUM.into()))
}

/// Puts IBM Plex in front of whatever fonts egui already has (the default emoji fonts stay
/// as fallbacks for characters Plex lacks).
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("plex", PLEX_REGULAR);
    add(MEDIUM, PLEX_MEDIUM);
    add(SEMIBOLD, PLEX_SEMIBOLD);
    add("plex-mono", PLEX_MONO);
    add(MONO_MEDIUM, PLEX_MONO_MEDIUM);
    add("plex-arabic", PLEX_ARABIC);
    add("plex-arabic-medium", PLEX_ARABIC_MEDIUM);
    add("plex-arabic-semibold", PLEX_ARABIC_SEMIBOLD);

    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallbacks = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    // Each family: its Plex face, then the Arabic Plex of the same weight, then egui's own.
    let with = |first: &str, arabic: &str, rest: &[String]| {
        let mut v = vec![first.to_owned(), arabic.to_owned()];
        v.extend(rest.iter().filter(|n| !n.starts_with("plex")).cloned());
        v
    };
    fonts
        .families
        .insert(FontFamily::Proportional, with("plex", "plex-arabic", &fallbacks));
    fonts
        .families
        .insert(FontFamily::Monospace, with("plex-mono", "plex-arabic", &mono_fallbacks));
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), with(MEDIUM, "plex-arabic-medium", &fallbacks));
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        with(SEMIBOLD, "plex-arabic-semibold", &fallbacks),
    );
    fonts.families.insert(
        FontFamily::Name(MONO_MEDIUM.into()),
        with(MONO_MEDIUM, "plex-arabic-medium", &mono_fallbacks),
    );
    ctx.set_fonts(fonts);
}

/// Applies the Lamma look to an egui `Style`.
pub fn apply(style: &mut Style) {
    use TextStyle::*;
    style.text_styles = [
        (Small, body(text::CAPTION)),
        (Body, body(text::BODY)),
        (Button, medium(text::BUTTON)),
        (Heading, semibold(text::TITLE)),
        (Monospace, mono(text::SMALL)),
    ]
    .into();

    let s = &mut style.spacing;
    s.item_spacing = vec2(space::XS, space::XS);
    s.button_padding = vec2(14.0, 8.0);
    s.interact_size = vec2(40.0, 32.0);
    s.window_margin = egui::Margin::same(space::M as i8);
    s.menu_margin = egui::Margin::same(space::XS as i8);
    s.slider_rail_height = 4.0;
    s.icon_width = 18.0;
    s.icon_spacing = 8.0;

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.override_text_color = None;
    v.panel_fill = NIGHT;
    v.window_fill = NIGHT_2;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_corner_radius = radius::L;
    v.window_shadow = shadow_float();
    v.popup_shadow = shadow_soft();
    v.menu_corner_radius = radius::M;
    v.faint_bg_color = NIGHT_2;
    v.extreme_bg_color = SMOKE;
    v.code_bg_color = SMOKE;
    v.hyperlink_color = AMBER;
    v.warn_fg_color = WARN;
    v.error_fg_color = BAD;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xFF, 0xB5, 0x47, 70);
    v.selection.stroke = Stroke::new(2.0_f32, AMBER);
    v.text_cursor.stroke = Stroke::new(2.0_f32, AMBER);
    v.slider_trailing_fill = true;
    v.striped = false;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = NIGHT_2;
    w.noninteractive.weak_bg_fill = NIGHT_2;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_2);
    w.noninteractive.corner_radius = radius::M;

    w.inactive.bg_fill = SMOKE;
    w.inactive.weak_bg_fill = SMOKE;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.5_f32, WOOL);
    w.inactive.corner_radius = radius::M;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = SMOKE_2;
    w.hovered.weak_bg_fill = SMOKE_2;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 40));
    w.hovered.fg_stroke = Stroke::new(1.5_f32, WOOL);
    w.hovered.corner_radius = radius::M;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = LINE;
    w.active.weak_bg_fill = LINE;
    w.active.bg_stroke = Stroke::new(1.0_f32, AMBER);
    w.active.fg_stroke = Stroke::new(1.5_f32, WOOL);
    w.active.corner_radius = radius::M;
    w.active.expansion = 0.0;

    w.open.bg_fill = SMOKE_2;
    w.open.weak_bg_fill = SMOKE_2;
    w.open.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.open.fg_stroke = Stroke::new(1.5_f32, WOOL);
    w.open.corner_radius = radius::M;
}

/// Fonts + style for both themes (the app is dark only; light follows the same tokens).
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(apply);
}

/// Keyboard focus ring: 2 px amber, 2 px outside the control. egui only shows focus on its
/// own widgets; call this for every custom-painted control.
pub fn focus_ring(
    painter: &egui::Painter,
    rect: egui::Rect,
    corner: egui::CornerRadius,
    response: &egui::Response,
) {
    if response.has_focus() {
        let r = corner.at_least(2) + 2u8;
        painter.rect_stroke(
            rect.expand(2.0),
            r,
            Stroke::new(2.0_f32, AMBER),
            egui::StrokeKind::Outside,
        );
    }
}

/// Words that end at the point they are painted at, line under line.
pub fn to_the_right(painter: &egui::Painter, words: String, font: FontId, tone: Color32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(words, font, tone, f32::INFINITY);
    job.halign = egui::Align::RIGHT;
    painter.layout_job(job)
}

/// A ring just inside `rect`, filled clockwise from the top: how much of a film someone has.
pub fn part_ring(painter: &egui::Painter, rect: egui::Rect, part: f32, tone: Color32) {
    let (centre, r) = (rect.center(), rect.width() / 2.0 - 2.0);
    painter.circle_stroke(centre, r, Stroke::new(4.0_f32, crate::tokens::color::LINE));
    let part = part.clamp(0.0, 1.0);
    if part >= 1.0 {
        painter.circle_stroke(centre, r, Stroke::new(4.0_f32, tone));
    } else if part > 0.0 {
        let at = |t: f32| centre + r * Vec2::angled(t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2);
        let steps = (part * 72.0).ceil() as usize;
        let arc = (0..=steps).map(|i| at(part * i as f32 / steps as f32)).collect();
        painter.add(egui::Shape::line(arc, Stroke::new(4.0_f32, tone)));
        painter.circle_filled(at(0.0), 2.0, tone);
        painter.circle_filled(at(part), 2.0, tone);
    }
}

/// Minimum size for anything clickable that has no text.
pub fn control_size() -> Vec2 {
    Vec2::splat(crate::tokens::size::CONTROL)
}
