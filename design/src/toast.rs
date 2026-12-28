//! Toasts above the dock.
//!
//! * Info (4 s) and success (3 s) fade away by themselves.
//! * Errors stay until their cause is fixed ([`Toasts::resolve`]) or the person dismisses
//!   them. A lost connection or a desync must never vanish on a timer.
//! * At most 3 show at once; errors come first. The same text twice refreshes the old toast.

use crate::avatar::{AvatarKit, Source};
use crate::glass::{self, Backdrop, GlassKind};
use crate::identity::Identity;
use crate::motion::Motion;
use crate::theme;
use crate::tokens::{color, motion as t, radius, space, text};
use egui::{Color32, Context, Id, Order, Pos2, Rect, Sense, Vec2};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    id: u64,
    pub level: Level,
    pub text: String,
    /// Errors: the cause, so `resolve("connection")` clears it.
    pub key: Option<String>,
    /// Who it is about (shows their face).
    pub who: Option<Identity>,
    born: Instant,
    /// When it was last raised: saying the same thing again keeps a notice up longer, without
    /// starting its arrival over.
    raised: Instant,
    dismissed: Option<Instant>,
    /// Pressing it does something (see [`Toasts::take_pressed`]); the face is shown greyed
    /// with a bad-network sign.
    action: bool,
    /// An action notice about someone in trouble: their face greyed, with the sign.
    trouble: bool,
}

impl Toast {
    fn life(&self) -> Option<Duration> {
        match self.level {
            Level::Info => Some(t::TOAST_INFO),
            Level::Success => Some(t::TOAST_SUCCESS),
            Level::Error => None,
        }
    }
    fn expired(&self) -> bool {
        self.life().is_some_and(|l| self.raised.elapsed() >= l)
    }
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next: u64,
    pressed: Option<String>,
}

const MAX_VISIBLE: usize = 3;
/// Three show at a time; this many wait behind them at most. When a crowd of notices comes
/// in at once, the oldest that are not errors make room.
const MAX_KEPT: usize = 24;

impl Toasts {
    pub fn new() -> Self {
        Self::default()
    }

    fn push(&mut self, level: Level, text: String, key: Option<String>, who: Option<Identity>) {
        if let Some(old) = self
            .items
            .iter_mut()
            .find(|x| x.text == text && x.dismissed.is_none())
        {
            old.raised = Instant::now();
            return;
        }
        if let Some(k) = &key {
            self.items.retain(|x| x.key.as_ref() != Some(k));
        }
        if self.items.len() >= MAX_KEPT {
            let oldest = self.items.iter().position(|x| x.level != Level::Error).unwrap_or(0);
            self.items.remove(oldest);
        }
        self.next += 1;
        self.items.push(Toast {
            id: self.next,
            level,
            text,
            key,
            who,
            born: Instant::now(),
            raised: Instant::now(),
            dismissed: None,
            action: false,
            trouble: false,
        });
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(Level::Info, text.into(), None, None);
    }
    /// "Yacine paused", with Yacine's face.
    pub fn about(&mut self, who: Identity, text: impl Into<String>) {
        self.push(Level::Info, text.into(), None, Some(who));
    }
    pub fn success(&mut self, text: impl Into<String>) {
        self.push(Level::Success, text.into(), None, None);
    }
    /// Stays until `resolve(key)` or dismissed. Say what went wrong and what to do.
    pub fn error(&mut self, key: impl Into<String>, text: impl Into<String>) {
        self.push(Level::Error, text.into(), Some(key.into()), None);
    }
    /// Like [`Toasts::error`], about someone whose connection is in trouble; pressing it
    /// is reported once by [`Toasts::take_pressed`] with its key.
    pub fn action(&mut self, key: impl Into<String>, text: impl Into<String>, who: Identity) {
        self.pressable(key.into(), text.into(), who, true);
    }
    /// A notice from someone that can be pressed (a friend asking you over); it stays until
    /// pressed, dismissed or resolved.
    pub fn offer(&mut self, key: impl Into<String>, text: impl Into<String>, who: Identity) {
        self.pressable(key.into(), text.into(), who, false);
    }
    fn pressable(&mut self, key: String, text: String, who: Identity, trouble: bool) {
        self.items.retain(|x| x.key.as_ref() != Some(&key));
        self.push(Level::Error, text, Some(key), Some(who));
        if let Some(last) = self.items.last_mut() {
            last.action = true;
            last.trouble = trouble;
        }
    }
    /// What the notices say, oldest first (for the apps' tests).
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|x| x.text.as_str())
    }
    /// The key of an action notice pressed since the last call.
    pub fn take_pressed(&mut self) -> Option<String> {
        self.pressed.take()
    }
    /// The cause is fixed: clear its error.
    pub fn resolve(&mut self, key: &str) {
        for x in self
            .items
            .iter_mut()
            .filter(|x| x.key.as_deref() == Some(key))
        {
            x.dismissed.get_or_insert_with(Instant::now);
        }
    }

    /// Paints the toasts stacked upward from `bottom_center` (just above the dock).
    pub fn show(
        &mut self,
        ctx: &Context,
        bottom_center: Pos2,
        backdrop: Backdrop,
        motion: &Motion,
        avatars: &mut AvatarKit,
    ) {
        let fade = motion.fading(t::BASE);
        self.items.retain(|x| match x.dismissed {
            Some(d) => d.elapsed() < fade,
            None => true,
        });
        for x in self.items.iter_mut() {
            if x.dismissed.is_none() && x.expired() {
                x.dismissed = Some(Instant::now());
            }
        }
        // Errors first, then newest.
        let mut visible: Vec<usize> = (0..self.items.len()).collect();
        visible.sort_by_key(|&i| {
            (
                self.items[i].level != Level::Error,
                std::cmp::Reverse(self.items[i].id),
            )
        });
        visible.truncate(MAX_VISIBLE);

        let mut y = bottom_center.y;
        let mut dismiss = None;
        let mut pressed_key = None;
        let mut next_wake: Option<Duration> = None;
        for &i in &visible {
            let toast = &self.items[i];
            let appear =
                (toast.born.elapsed().as_secs_f32() / fade.as_secs_f32().max(0.001)).min(1.0);
            let leave = toast.dismissed.map_or(1.0, |d| {
                1.0 - (d.elapsed().as_secs_f32() / fade.as_secs_f32().max(0.001)).min(1.0)
            });
            let alpha = appear.min(leave);
            let rise = if motion.reduced {
                0.0
            } else {
                (1.0 - crate::motion::ease_out_cubic(appear)) * 10.0
            };

            let font = theme::medium(text::SMALL);
            let lead = if toast.who.is_some() {
                28.0 + space::XS
            } else {
                8.0 + space::XS
            };
            let tail = if toast.level == Level::Error {
                28.0
            } else {
                0.0
            };
            let chrome = lead + tail + space::M * 2.0 - 4.0;
            // Too wide for the window (a phone, a narrow window): wrap into lines, so the
            // words and the close button always stay on screen.
            let room = (ctx.screen_rect().width() - 2.0 * space::M - chrome).max(120.0);
            let lines = ctx.fonts(|f| wrap_lines(f, &toast.text, &font, room));
            let shown = lines.iter().map(|l| crate::bidi::visual(l).into_owned()).collect::<Vec<_>>().join("\n");
            let galley = ctx.fonts(|f| f.layout_no_wrap(shown, font, color::WOOL));
            let size = Vec2::new(galley.size().x + chrome, (galley.size().y + 24.0).max(44.0));
            let corner = if lines.len() > 1 { egui::CornerRadius::same(18) } else { radius::PILL };
            let rect =
                Rect::from_center_size(Pos2::new(bottom_center.x, y - size.y / 2.0 + rise), size);
            y -= size.y + space::XS;

            let area = egui::Area::new(Id::new(("lamma-toast", toast.id)))
                .order(Order::Foreground)
                .fixed_pos(rect.min)
                .interactable(toast.level == Level::Error);
            let mut pressed = false;
            let mut lit = 0.0;
            area.show(ctx, |ui| {
                let painter = ui.painter();
                if toast.action {
                    let body = Rect::from_min_max(rect.min, Pos2::new(rect.right() - 40.0, rect.bottom()));
                    let resp = ui.interact(body, Id::new(("lamma-toast-do", toast.id)), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &toast.text));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    pressed = resp.clicked();
                    lit = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
                }
                glass::paint_with_alpha(
                    painter,
                    rect,
                    corner,
                    GlassKind::Text,
                    backdrop,
                    alpha,
                );
                if lit > 0.0 {
                    painter.rect_filled(rect, corner, color::WHITE_08.gamma_multiply(lit * alpha));
                }
                let mut x = rect.left() + space::M - 2.0;
                if let Some(who) = &toast.who {
                    let r = Rect::from_center_size(
                        Pos2::new(x + 14.0, rect.top() + 22.0),
                        Vec2::splat(28.0),
                    );
                    avatars.paint(
                        painter,
                        r,
                        who.character,
                        who.face,
                        Some(who.badge),
                        Source::Auto,
                        if toast.trouble { Color32::from_gray(120) } else { Color32::WHITE }.gamma_multiply(alpha),
                    );
                    if toast.trouble {
                        crate::icons::bad_network(painter, r.right_bottom() - Vec2::splat(3.0), 7.0, alpha);
                    }
                    x += 28.0 + space::XS;
                } else {
                    let dot = match toast.level {
                        Level::Info => color::TEXT_2,
                        Level::Success => color::GOOD,
                        Level::Error => color::BAD,
                    };
                    painter.circle_filled(
                        Pos2::new(x + 4.0, rect.top() + 22.0),
                        4.0,
                        dot.gamma_multiply(alpha),
                    );
                    x += 8.0 + space::XS;
                }
                painter.galley(
                    Pos2::new(x, rect.center().y - galley.size().y / 2.0),
                    galley.clone(),
                    color::WOOL.gamma_multiply(alpha),
                );
                if toast.level == Level::Error {
                    let b = Rect::from_center_size(
                        Pos2::new(rect.right() - 22.0, rect.top() + 22.0),
                        Vec2::splat(28.0),
                    );
                    let resp = ui.interact(b, Id::new(("lamma-toast-x", toast.id)), Sense::click());
                    let resp = resp.on_hover_text("Dismiss");
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Dismiss")
                    });
                    if resp.hovered() {
                        painter.circle_filled(b.center(), 14.0, color::WHITE_16);
                    }
                    crate::icons::paint(
                        painter,
                        b.shrink(7.0),
                        crate::icons::Icon::Close,
                        color::WOOL.gamma_multiply(alpha),
                    );
                    theme::focus_ring(painter, b, radius::PILL, &resp);
                    if resp.clicked() {
                        dismiss = Some(i);
                    }
                }
            });
            if let Some(life) = toast.life() {
                let left = life.saturating_sub(toast.raised.elapsed());
                next_wake = Some(next_wake.map_or(left, |w| w.min(left)));
            }
            if appear < 1.0 || leave < 1.0 {
                next_wake = Some(Duration::from_millis(16));
            }
            if pressed {
                pressed_key = toast.key.clone();
            }
        }
        if pressed_key.is_some() {
            self.pressed = pressed_key;
        }
        if let Some(i) = dismiss {
            self.items[i].dismissed = Some(Instant::now());
        }
        if let Some(w) = next_wake {
            ctx.request_repaint_after(w);
        }
    }
}

/// Break a notice into lines of at most `width`, at spaces, in reading order (each line is
/// put into display order afterwards, so Arabic wraps correctly too). A word longer than a
/// line is cut.
fn wrap_lines(fonts: &egui::text::Fonts, text: &str, font: &egui::FontId, width: f32) -> Vec<String> {
    let measure = |s: &str| fonts.layout_no_wrap(crate::bidi::visual(s).into_owned(), font.clone(), Color32::WHITE).size().x;
    if measure(text) <= width {
        return vec![text.to_string()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if measure(&tried) <= width || line.is_empty() {
            line = tried;
        } else {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        }
        // A single word wider than a line: cut it.
        while measure(&line) > width && line.chars().count() > 1 {
            let mut cut = line.chars().count() - 1;
            while cut > 1 && measure(&line.chars().take(cut).collect::<String>()) > width {
                cut -= 1;
            }
            let head: String = line.chars().take(cut).collect();
            line = line.chars().skip(cut).collect();
            lines.push(head);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_wait_for_their_cause() {
        let mut t = Toasts::new();
        t.error("net", "Lost the room. Reconnecting…");
        assert!(!t.items[0].expired());
        t.resolve("net");
        assert!(t.items[0].dismissed.is_some());
        t.info("Hi");
        t.info("Hi");
        assert_eq!(t.items.iter().filter(|x| x.text == "Hi").count(), 1);
    }

    /// A thousand notices in one moment do not pile up behind the three on show, and what
    /// went wrong stays up while they pass.
    #[test]
    fn notices_do_not_pile_up() {
        let mut t = Toasts::new();
        t.error("net", "Lost the room. Reconnecting…");
        for n in 0..1000 {
            t.info(format!("Guest {n} joined"));
        }
        assert_eq!(t.items.len(), MAX_KEPT);
        assert!(t.items.iter().any(|x| x.key.as_deref() == Some("net")));
        assert!(t.items.iter().any(|x| x.text == "Guest 999 joined"));
    }
}
