//! The hidden diagnostics panel: Ctrl+Shift+D (Cmd+Shift+D on a Mac) shows and hides it, on
//! any screen. One screenshot of it says what a feeling of "a bit laggy" cannot. It names no
//! film and no person, so it is safe to send.

use crate::App;
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use eframe::egui::{self, Color32, Id, Order, Rect, Stroke, StrokeKind, pos2, vec2};
use lamma_core::{diag, report};
use std::time::{Duration, Instant};

/// How often the numbers change: slow enough to read, and to photograph.
const PACE: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Panel {
    open: bool,
    lines: Vec<(&'static str, String)>,
    read: Option<Instant>,
}

impl App {
    pub(crate) fn diagnostics(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::D)) {
            self.panel.open = !self.panel.open;
            self.panel.read = None;
        }
        if !self.panel.open {
            return;
        }
        ctx.request_repaint_after(PACE);
        if self.panel.read.is_none_or(|at| at.elapsed() >= PACE) {
            self.panel.read = Some(Instant::now());
            self.panel.lines = self.diagnostic_lines(ctx);
        }
        // Under the room's line, above everything, and never in the way of a click.
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::new("diagnostics")));
        let mono = |words: &str, tint: Color32| painter.layout(words.to_owned(), theme::mono(text::SMALL), tint, 600.0);
        let rows: Vec<_> = self.panel.lines.iter().map(|(name, value)| (mono(name, color::TEXT_2), mono(value, color::WOOL))).collect();
        let height: f32 = rows.iter().map(|(_, v)| v.size().y + 5.0).sum();
        let width = rows.iter().map(|(_, v)| v.size().x).fold(0.0, f32::max) + 92.0;
        let at = pos2(34.0, 98.0);
        let sheet = Rect::from_min_size(at, vec2(width, height)).expand(14.0);
        painter.rect_filled(sheet, radius::M, Color32::from_rgba_unmultiplied(12, 11, 16, 235));
        painter.rect_stroke(sheet, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        let mut y = at.y;
        for (name, value) in rows {
            let step = value.size().y + 5.0;
            painter.galley(pos2(at.x, y), name, color::TEXT_2);
            painter.galley(pos2(at.x + 92.0, y), value, color::WOOL);
            y += step;
        }
    }

    fn diagnostic_lines(&self, ctx: &egui::Context) -> Vec<(&'static str, String)> {
        let screen = ctx.screen_rect();
        let ppp = ctx.pixels_per_point();
        let mut lines = vec![("Lamma", format!("{} · {}", crate::build_name(), std::env::consts::OS)), ("Graphics", self.graphics.clone())];
        let rate = match diag::screen_rate() {
            Some(hz) => format!("{hz} Hz"),
            None => format!("drawn every {:.1} ms", self.diag.gap.usual()),
        };
        let full = if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) { " · full screen" } else { "" };
        lines.push(("Screen", format!("{rate} · window {:.0}×{:.0} at {ppp:.2}{full}", screen.width() * ppp, screen.height() * ppp)));
        if let Some(p) = self.player.as_ref().filter(|p| p.get_f64("duration").is_some()) {
            let (w, h) = (p.get_i64("video-params/w").unwrap_or(0), p.get_i64("video-params/h").unwrap_or(0));
            lines.push(("Film", format!("{} · {w}×{h} · {} · {:.3} frames a second", p.get_string("video-format").unwrap_or_else(|| "?".into()), p.get_string("video-params/hw-pixelformat").or_else(|| p.get_string("video-params/pixelformat")).unwrap_or_else(|| "?".into()), p.get_f64("container-fps").unwrap_or(0.0))));
            lines.push(("Decoder", decoder(p)));
            let dropped = p.get_i64("frame-drop-count").unwrap_or(0) + p.get_i64("decoder-frame-drop-count").unwrap_or(0);
            lines.push(("Shown", format!("{:.1} a second · {dropped} dropped · {} late or early of {}", self.diag.film.per_second(), self.diag.uneven, self.diag.film_frames)));
        }
        lines.push(("Window", format!("{:.0} a second · {:.1} ms each, worst {:.1} (film {:.1}, blur {:.1}, asking mpv {:.1})", self.diag.gap.per_second(), self.diag.work.average(), self.diag.work.worst(), self.diag.film.average(), self.diag.blur.average(), self.diag.asks.average())));
        let (refused, _) = eframe::missed_frames();
        if refused > 0 {
            lines.push(("Refused", format!("{refused} frames, by the graphics card")));
        }
        if self.in_room() {
            let ping = self.members.values().filter(|m| m.fresh()).filter_map(|m| m.rtt).fold(0.0, f32::max);
            let drift = self.spread().map_or("no one to compare with".to_string(), |(gap, _)| format!("±{gap:.2} s"));
            lines.push(("Drift", format!("{drift} · network {ping:.0} ms")));
        }
        if let Some((all, own)) = diag::memory() {
            // What Task Manager shows is the part that is the app's alone.
            let own = if own > 0 { own } else { all };
            let ahead = self.player.as_ref().and_then(|p| p.get_f64("demuxer-cache-duration")).filter(|s| *s > 0.0).map_or(String::new(), |s| format!(" · film {s:.0} s ahead"));
            lines.push(("Memory", format!("{own} MB{ahead}")));
        }
        lines
    }

    /// One line for the log when a film leaves the screen: how it ran.
    pub(crate) fn log_how_it_ran(&self) {
        if self.diag.film_frames < 100 {
            return;
        }
        let Some(p) = &self.player else { return };
        let rate = diag::screen_rate().map_or("?".to_string(), |hz| hz.to_string());
        report::note(&format!(
            "how the film ran: {} late or early of {}, {} dropped · {}×{} at {:.2} · {} · screen {rate} Hz · worst frame {:.0} ms · memory {} MB",
            self.diag.uneven,
            self.diag.film_frames,
            p.get_i64("frame-drop-count").unwrap_or(0) + p.get_i64("decoder-frame-drop-count").unwrap_or(0),
            p.get_i64("video-params/w").unwrap_or(0),
            p.get_i64("video-params/h").unwrap_or(0),
            p.get_f64("container-fps").unwrap_or(0.0),
            decoder(p),
            self.diag.work.worst(),
            diag::memory().map_or(0, |(all, own)| if own > 0 { own } else { all }),
        ));
    }
}

/// Who unpacks the film: the graphics card (and how), or the processor.
fn decoder(p: &crate::player::Player) -> String {
    match p.get_string("hwdec-current").filter(|d| !d.is_empty() && d != "no") {
        Some(way) => format!("graphics card ({way})"),
        None => "processor".to_string(),
    }
}
