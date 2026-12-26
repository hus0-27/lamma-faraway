//! The app's icons, drawn as vectors in one stroke weight (no text glyphs or emoji as icons).
//! Drawn on a 24-unit grid and scaled to the rect, so they stay sharp at any size.

use egui::{
    Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, epaint::PathShape, epaint::PathStroke,
};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Pause,
    Back10,
    Forward10,
    Volume,
    Mute,
    Subtitles,
    Sync,
    React,
    Chat,
    Fullscreen,
    ExitFullscreen,
    Settings,
    History,
    Close,
    Send,
    Plus,
    Film,
    Leave,
    Check,
    Copy,
    Lobby,
    Keyboard,
    Home,
    Next,
    Library,
    Person,
    Search,
    Share,
    Lock,
    SkipIntro,
    Paste,
    PictureInPicture,
    Fit,
    More,
    /// A screen switched off: the room owner covers the picture.
    Cover,
    /// Tonight.
    Moon,
    Download,
}

impl Icon {
    /// Accessible name for icon-only buttons.
    pub fn label(self) -> &'static str {
        match self {
            Icon::Play => "Play",
            Icon::Pause => "Pause",
            Icon::Back10 => "Back 10 seconds",
            Icon::Forward10 => "Ahead 10 seconds",
            Icon::Volume => "Mute",
            Icon::Mute => "Unmute",
            Icon::Subtitles => "Subtitles",
            Icon::Sync => "Sync everyone now",
            Icon::React => "Reactions",
            Icon::Chat => "Chat",
            Icon::Fullscreen => "Full screen",
            Icon::ExitFullscreen => "Leave full screen",
            Icon::Settings => "Settings",
            Icon::History => "History",
            Icon::Close => "Close",
            Icon::Send => "Send",
            Icon::Plus => "Add",
            Icon::Film => "Open a film",
            Icon::Leave => "Leave room",
            Icon::Check => "Done",
            Icon::Copy => "Copy",
            Icon::Lobby => "Back to the lobby",
            Icon::Keyboard => "Keyboard shortcuts",
            Icon::Home => "Home",
            Icon::Next => "Next",
            Icon::Library => "Library",
            Icon::Person => "You",
            Icon::Search => "Search",
            Icon::Share => "Share invite",
            Icon::Lock => "Lock the controls",
            Icon::SkipIntro => "Skip intro",
            Icon::Paste => "Paste",
            Icon::PictureInPicture => "Small window",
            Icon::Fit => "Fit to screen",
            Icon::More => "More",
            Icon::Cover => "Cover the picture",
            Icon::Moon => "Tonight",
            Icon::Download => "Get it",
        }
    }
}

struct G<'a> {
    p: &'a Painter,
    r: Rect,
    c: Color32,
    w: f32,
}

impl G<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + Vec2::new(x, y) * (self.r.width() / 24.0)
    }
    fn s(&self, v: f32) -> f32 {
        v * self.r.width() / 24.0
    }
    fn line(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(Shape::Path(PathShape::line(
            pts,
            PathStroke::new(self.w, self.c),
        )));
    }
    fn fill(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(Shape::convex_polygon(pts, self.c, Stroke::NONE));
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
        let n = 24;
        (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / n as f32;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), self.s(r), self.c);
    }
    fn ring(&self, x: f32, y: f32, r: f32) {
        self.p
            .circle_stroke(self.at(x, y), self.s(r), Stroke::new(self.w, self.c));
    }
    fn round_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
        let rect = Rect::from_min_max(self.at(x0, y0), self.at(x1, y1));
        self.p.rect_stroke(
            rect,
            self.s(r),
            Stroke::new(self.w, self.c),
            egui::StrokeKind::Middle,
        );
    }
    /// An arc with a filled arrowhead at its end, pointing the way it travels.
    fn arc_arrow(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let pts = self.arc(cx, cy, r, a0, a1);
        self.line(&pts);
        let dir = if a1 > a0 { 1.0 } else { -1.0 };
        let (tx, ty) = (-a1.sin() * dir, a1.cos() * dir);
        let (ex, ey) = (cx + r * a1.cos(), cy + r * a1.sin());
        let (px, py) = (-ty, tx);
        self.fill(&[
            (ex + tx * 3.2, ey + ty * 3.2),
            (ex - tx * 0.4 + px * 3.0, ey - ty * 0.4 + py * 3.0),
            (ex - tx * 0.4 - px * 3.0, ey - ty * 0.4 - py * 3.0),
        ]);
    }
    fn caps(&self, pts: &[(f32, f32)]) {
        for &(x, y) in pts {
            self.p.circle_filled(self.at(x, y), self.w / 2.0, self.c);
        }
    }
}

/// Paints `icon` filling `rect` (square) in `color`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let g = G {
        p: painter,
        r,
        c: color,
        w: (side / 24.0 * 2.0).max(1.25),
    };
    match icon {
        Icon::Play => {
            // Slightly right of centre so it looks centred.
            g.fill(&[(8.0, 5.0), (19.5, 12.0), (8.0, 19.0)]);
        }
        Icon::Pause => {
            let a = Rect::from_min_max(g.at(6.5, 5.0), g.at(10.0, 19.0));
            let b = Rect::from_min_max(g.at(14.0, 5.0), g.at(17.5, 19.0));
            painter.rect_filled(a, g.s(1.2), color);
            painter.rect_filled(b, g.s(1.2), color);
        }
        Icon::Back10 | Icon::Forward10 => {
            // Nearly a circle, ending in an open corner outside it. Drawn for "back", and
            // mirrored for "ahead"; the number stands clear of the corner.
            let side = |x: f32| if icon == Icon::Back10 { x } else { 24.0 - x };
            let mut turn = g.arc(12.0, 12.5, 8.5, PI * 0.95, -PI * 0.76);
            turn.push((3.5, 8.7));
            let turn: Vec<_> = turn.into_iter().map(|(x, y)| (side(x), y)).collect();
            let corner = [(side(3.5), 3.4), (side(3.5), 8.7), (side(8.8), 8.7)];
            g.line(&turn);
            g.line(&corner);
            g.caps(&corner);
            g.caps(&turn[..1]);
            let font = egui::FontId::new(
                g.s(7.2),
                egui::FontFamily::Name(crate::theme::SEMIBOLD.into()),
            );
            painter.text(
                g.at(side(12.6), 13.3),
                egui::Align2::CENTER_CENTER,
                "10",
                font,
                color,
            );
        }
        Icon::Volume | Icon::Mute => {
            g.fill(&[
                (3.5, 9.0),
                (7.5, 9.0),
                (12.5, 4.5),
                (12.5, 19.5),
                (7.5, 15.0),
                (3.5, 15.0),
            ]);
            if icon == Icon::Volume {
                g.line(&g.arc(12.5, 12.0, 4.5, -0.9, 0.9));
                g.line(&g.arc(12.5, 12.0, 8.0, -0.85, 0.85));
            } else {
                g.line(&[(16.0, 9.0), (21.0, 15.0)]);
                g.line(&[(21.0, 9.0), (16.0, 15.0)]);
            }
        }
        Icon::Moon => {
            let mut edge = g.arc(11.9, 12.1, 8.0, -1.889, -5.965);
            edge.extend(g.arc(17.0, 7.0, 8.0, 1.253, 3.459));
            g.line(&edge);
            g.caps(&[(9.4, 4.5), (19.5, 14.6)]);
        }
        Icon::Download => {
            g.line(&[(12.0, 4.5), (12.0, 15.5)]);
            g.line(&[(7.0, 11.0), (12.0, 16.0), (17.0, 11.0)]);
            g.line(&[(5.0, 19.5), (19.0, 19.5)]);
            g.caps(&[(12.0, 4.5), (7.0, 11.0), (17.0, 11.0), (5.0, 19.5), (19.0, 19.5)]);
        }
        Icon::Cover => {
            g.round_rect(3.0, 4.5, 21.0, 16.5, 3.0);
            g.line(&[(9.0, 20.0), (15.0, 20.0)]);
            g.caps(&[(9.0, 20.0), (15.0, 20.0)]);
            g.line(&[(4.5, 3.5), (19.5, 18.5)]);
            g.caps(&[(4.5, 3.5), (19.5, 18.5)]);
        }
        Icon::Subtitles => {
            g.round_rect(3.0, 5.5, 21.0, 18.5, 3.5);
            g.line(&[(7.0, 11.0), (12.0, 11.0)]);
            g.line(&[(14.0, 11.0), (17.0, 11.0)]);
            g.line(&[(7.0, 14.5), (9.5, 14.5)]);
            g.line(&[(11.5, 14.5), (17.0, 14.5)]);
        }
        Icon::Sync => {
            g.arc_arrow(12.0, 12.0, 7.5, PI * 1.08, PI * 1.82);
            g.arc_arrow(12.0, 12.0, 7.5, PI * 0.08, PI * 0.82);
        }
        Icon::React => {
            g.ring(12.0, 12.0, 8.5);
            g.dot(9.0, 10.0, 1.3);
            g.dot(15.0, 10.0, 1.3);
            g.line(&g.arc(12.0, 12.5, 4.0, 0.35, PI - 0.35));
        }
        Icon::Chat => {
            // A speech bubble, as on the canvas: rounded box with a tail at the bottom left.
            let r = 3.2;
            let mut pts = Vec::new();
            pts.extend(g.arc(21.0 - r, 4.5 + r, r, -std::f32::consts::FRAC_PI_2, 0.0));
            pts.extend(g.arc(21.0 - r, 16.5 - r, r, 0.0, std::f32::consts::FRAC_PI_2));
            pts.extend([(11.0, 16.5), (6.6, 20.4), (7.4, 16.5)]);
            pts.extend(g.arc(
                3.0 + r,
                16.5 - r,
                r,
                std::f32::consts::FRAC_PI_2,
                std::f32::consts::PI,
            ));
            pts.extend(g.arc(
                3.0 + r,
                4.5 + r,
                r,
                std::f32::consts::PI,
                1.5 * std::f32::consts::PI,
            ));
            let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| g.at(x, y)).collect();
            g.p.add(Shape::Path(PathShape::closed_line(
                pts,
                PathStroke::new(g.w, g.c),
            )));
        }
        Icon::Fullscreen => {
            for (a, b, c) in [
                ((4.0, 9.0), (4.0, 4.0), (9.0, 4.0)),
                ((15.0, 4.0), (20.0, 4.0), (20.0, 9.0)),
                ((20.0, 15.0), (20.0, 20.0), (15.0, 20.0)),
                ((9.0, 20.0), (4.0, 20.0), (4.0, 15.0)),
            ] {
                g.line(&[a, b, c]);
            }
        }
        Icon::ExitFullscreen => {
            for (a, b, c) in [
                ((4.0, 9.0), (9.0, 9.0), (9.0, 4.0)),
                ((15.0, 4.0), (15.0, 9.0), (20.0, 9.0)),
                ((20.0, 15.0), (15.0, 15.0), (15.0, 20.0)),
                ((9.0, 20.0), (9.0, 15.0), (4.0, 15.0)),
            ] {
                g.line(&[a, b, c]);
            }
        }
        Icon::Settings => {
            // Three sliders: clearer than a gear at 20 px.
            for (y, x) in [(6.5, 15.0), (12.0, 8.5), (17.5, 13.0)] {
                g.line(&[(3.5, y), (20.5, y)]);
                painter.circle_filled(g.at(x, y), g.s(2.6), color);
            }
        }
        Icon::History => {
            g.arc_arrow(12.0, 12.0, 8.5, PI * 0.95, -PI * 0.78);
            g.line(&[(12.0, 7.5), (12.0, 12.0), (15.5, 14.0)]);
        }
        Icon::Close => {
            g.line(&[(6.0, 6.0), (18.0, 18.0)]);
            g.line(&[(18.0, 6.0), (6.0, 18.0)]);
            g.caps(&[(6.0, 6.0), (18.0, 18.0), (18.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Send => {
            // From the tip, which sees every other corner: egui fills a shape as a fan from its
            // first point, and from anywhere else it would fill the notch too.
            g.fill(&[(20.5, 12.0), (4.0, 19.5), (6.8, 12.0), (4.0, 4.5)]);
        }
        Icon::Plus => {
            g.line(&[(12.0, 5.0), (12.0, 19.0)]);
            g.line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Film => {
            g.round_rect(4.0, 4.0, 20.0, 20.0, 3.0);
            g.line(&[(8.5, 4.0), (8.5, 20.0)]);
            g.line(&[(15.5, 4.0), (15.5, 20.0)]);
            g.line(&[(4.0, 12.0), (8.5, 12.0)]);
            g.line(&[(15.5, 12.0), (20.0, 12.0)]);
        }
        Icon::Leave => {
            g.line(&[(14.0, 4.5), (19.0, 4.5), (19.0, 19.5), (14.0, 19.5)]);
            g.line(&[(14.5, 12.0), (4.0, 12.0)]);
            g.line(&[(8.0, 8.0), (4.0, 12.0), (8.0, 16.0)]);
        }
        Icon::Check => {
            g.line(&[(5.0, 12.5), (10.0, 17.5), (19.5, 7.0)]);
        }
        Icon::Copy => {
            g.round_rect(9.0, 9.0, 20.0, 20.0, 2.5);
            g.round_rect(4.0, 4.0, 15.0, 15.0, 2.5);
        }
        Icon::Lobby => {
            // A sofa: the lobby is where everyone sits before the film.
            g.round_rect(6.0, 6.0, 18.0, 12.5, 2.5);
            g.line(&[(4.0, 10.5), (4.0, 17.0), (20.0, 17.0), (20.0, 10.5)]);
            g.line(&[(4.0, 13.5), (20.0, 13.5)]);
            g.line(&[(6.5, 17.0), (6.5, 19.5)]);
            g.line(&[(17.5, 17.0), (17.5, 19.5)]);
        }
        Icon::Keyboard => {
            g.round_rect(3.0, 6.0, 21.0, 18.0, 2.5);
            for (x, y) in [(7.0, 10.0), (10.3, 10.0), (13.7, 10.0), (17.0, 10.0)] {
                painter.circle_filled(g.at(x, y), g.s(1.15), color);
            }
            g.line(&[(8.0, 14.5), (16.0, 14.5)]);
        }
        Icon::Next => {
            g.fill(&[(5.0, 5.5), (15.5, 12.0), (5.0, 18.5)]);
            painter.rect_filled(
                Rect::from_min_max(g.at(16.8, 5.5), g.at(19.6, 18.5)),
                g.s(1.2),
                color,
            );
        }
        Icon::Library => {
            g.round_rect(4.0, 4.5, 8.2, 19.5, 1.2);
            g.round_rect(10.0, 4.5, 14.2, 19.5, 1.2);
            g.line(&[
                (15.2, 6.2),
                (18.8, 5.2),
                (21.6, 18.8),
                (18.0, 19.8),
                (15.2, 6.2),
            ]);
        }
        Icon::Person => {
            g.ring(12.0, 8.6, 3.8);
            let pts = g.arc(
                12.0,
                21.0,
                7.4,
                std::f32::consts::PI * 1.08,
                std::f32::consts::PI * 1.92,
            );
            g.line(&pts);
        }
        Icon::Search => {
            g.ring(10.6, 10.6, 6.0);
            g.line(&[(15.2, 15.2), (19.8, 19.8)]);
        }
        Icon::Share => {
            g.ring(17.5, 5.8, 2.4);
            g.ring(6.5, 12.0, 2.4);
            g.ring(17.5, 18.2, 2.4);
            g.line(&[(8.6, 10.8), (15.4, 7.0)]);
            g.line(&[(8.6, 13.2), (15.4, 17.0)]);
        }
        Icon::Lock => {
            g.round_rect(5.0, 10.5, 19.0, 20.0, 2.4);
            let pts = g.arc(12.0, 8.0, 3.8, std::f32::consts::PI, std::f32::consts::TAU);
            let mut pts = pts;
            pts.insert(0, (8.2, 10.5));
            pts.push((15.8, 10.5));
            g.line(&pts);
        }
        Icon::SkipIntro => {
            g.fill(&[(4.5, 6.0), (11.5, 12.0), (4.5, 18.0)]);
            g.fill(&[(12.0, 6.0), (19.0, 12.0), (12.0, 18.0)]);
        }
        Icon::Paste => {
            g.round_rect(5.5, 5.0, 18.5, 20.5, 2.4);
            g.round_rect(9.0, 3.2, 15.0, 6.8, 1.2);
        }
        Icon::PictureInPicture => {
            g.round_rect(3.5, 5.0, 20.5, 19.0, 2.6);
            g.round_rect(11.5, 11.5, 18.0, 16.5, 1.2);
        }
        Icon::Fit => {
            for (a, b, c) in [
                ((9.0, 4.0), (9.0, 9.0), (4.0, 9.0)),
                ((20.0, 9.0), (15.0, 9.0), (15.0, 4.0)),
                ((15.0, 20.0), (15.0, 15.0), (20.0, 15.0)),
                ((4.0, 15.0), (9.0, 15.0), (9.0, 20.0)),
            ] {
                g.line(&[a, b, c]);
            }
        }
        Icon::More => {
            for y in [5.5, 12.0, 18.5] {
                g.dot(12.0, y, 1.7);
            }
        }
        Icon::Home => {
            g.line(&[(3.5, 11.5), (12.0, 4.5), (20.5, 11.5)]);
            g.line(&[(6.0, 9.5), (6.0, 19.5), (18.0, 19.5), (18.0, 9.5)]);
            g.line(&[(10.0, 19.5), (10.0, 14.5), (14.0, 14.5), (14.0, 19.5)]);
        }
    }
}

/// A small "bad network" sign: signal bars with only the first lit and a red slash, on a
/// dark disc. Pinned to a face when that person has connection trouble.
pub fn bad_network(painter: &Painter, centre: Pos2, radius: f32, alpha: f32) {
    use crate::tokens::color;
    painter.circle_filled(centre, radius + 1.5, Color32::from_rgba_unmultiplied(14, 13, 18, 235).gamma_multiply(alpha));
    let unit = radius / 5.0;
    let base = centre.y + 2.6 * unit;
    for i in 0..3 {
        let x = centre.x - 2.6 * unit + 2.1 * unit * i as f32;
        let h = (1.6 + 1.5 * i as f32) * unit;
        let bar = Rect::from_min_max(Pos2::new(x, base - h), Pos2::new(x + 1.3 * unit, base));
        let tint = if i == 0 { color::WARN } else { color::WHITE_16 };
        painter.rect_filled(bar, 0.5 * unit, tint.gamma_multiply(alpha));
    }
    painter.line_segment(
        [centre + Vec2::new(-3.0, 3.0) * unit, centre + Vec2::new(3.0, -3.0) * unit],
        Stroke::new((1.1 * unit).max(1.2), color::BAD.gamma_multiply(alpha)),
    );
}
