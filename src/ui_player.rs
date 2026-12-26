//! The film, full-bleed, with the glass room pill, dock, reaction tray and chat.

use crate::ld::avatar::Source;
use crate::ld::glass::{self, Backdrop, GlassKind};
use crate::ld::icons::{self, Icon};
use crate::ld::identity::Reaction;
use crate::net::Sticker;
use crate::{emoji, emoji_sets};
use crate::ld::who_pressed::{Slot, WhoPressed};
use crate::ld::widgets::{self, Accent, DockButton, Presser};
use crate::ld::tokens::{color, motion as timing, radius, size, text};
use crate::ld::{motion, theme};
use crate::ui_common as common;
use crate::{Act, App, Link, Stage, clock};
use eframe::egui::{self, Align, Color32, CornerRadius, Id, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use std::time::{Duration, Instant};

const EDGE: f32 = 24.0;
const DOCK_H: f32 = 112.0;
/// Chat is read at a glance during a film: a size up from the rest of the interface.
const CHAT_TEXT: f32 = 17.0;
const CHAT_EMOJI: f32 = 30.0;
const OVERLAY_TEXT: f32 = 20.0;

/// What the room pill's menu asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    CopyInvite,
    Lobby,
    Open,
    Subtitle,
    Skips,
    Settings,
    Keys,
    Leave,
    StartRoom,
    Home,
    Intro,
}

/// The title's menu while it is on screen. It opens with a small spring, a highlight
/// glides to the row under the pointer (or the keyboard), and it fades away when closed.
pub struct RoomMenu {
    since: Instant,
    pub closing: Option<Instant>,
    focus: Option<usize>,
    /// Where the highlight is now, gliding toward the focused row.
    glide: Option<f32>,
    /// "Copy invite" was chosen: the row turns green, then the menu closes by itself.
    copied: Option<Instant>,
    /// Drawn this recently; a menu left behind by a screen change is dropped.
    pub seen: Instant,
}

impl RoomMenu {
    fn new() -> Self {
        RoomMenu { since: Instant::now(), closing: None, focus: None, glide: None, copied: None, seen: Instant::now() }
    }
    pub fn close(&mut self) {
        if self.closing.is_none() {
            self.closing = Some(Instant::now());
        }
    }
}

struct MenuRow {
    what: Menu,
    icon: Icon,
    words: &'static str,
    hint: Option<String>,
    danger: bool,
    /// A thin line above this row starts a new group.
    group: bool,
}

const MENU_W: f32 = 304.0;
const MENU_ROW: f32 = 44.0;
const MENU_PAD: f32 = 8.0;
const MENU_HEAD: f32 = 34.0;
const MENU_GAP: f32 = 13.0;

/// What the button beside play offers for an episode.
enum IntroButton {
    /// No intro known for this show yet.
    Mark,
    /// Marking: the intro started this many seconds ago.
    Ending(f64),
    Skip,
}

/// The pill beside play. `look`: 0 quiet, 1 marking (amber outline that breathes), 2 amber.
fn intro_pill(ui: &mut Ui, icon: Icon, words: &str, look: u8, tip: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::medium(text::BUTTON), color::WOOL);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 52.0, size::CONTROL), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words));
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    let press = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.07);
    let arrive = ui.ctx().animate_bool_with_time(response.id.with("in").with(look), true, 0.25);
    let shown = rect.shrink(1.5 * press);
    let painter = ui.painter();
    let (fill, edge, ink) = match look {
        2 => (color::AMBER.lerp_to_gamma(color::WOOL, 0.18 * hover), color::AMBER, color::NIGHT),
        1 => {
            let breathe = (ui.input(|i| i.time) as f32 * 3.0).sin() * 0.5 + 0.5;
            ui.ctx().request_repaint();
            (color::AMBER.gamma_multiply(0.14 + 0.10 * breathe + 0.08 * hover), color::AMBER, color::WOOL)
        }
        _ => (color::WHITE_08.gamma_multiply(1.0 + hover), color::WHITE_16, color::TEXT_2.lerp_to_gamma(color::WOOL, hover)),
    };
    painter.rect_filled(shown, radius::PILL, fill.gamma_multiply(arrive));
    painter.rect_stroke(shown, radius::PILL, Stroke::new(1.0_f32, edge.gamma_multiply(arrive)), StrokeKind::Inside);
    icons::paint(painter, Rect::from_center_size(pos2(shown.left() + 22.0, shown.center().y), Vec2::splat(16.0)), icon, ink.gamma_multiply(arrive));
    painter.galley(pos2(shown.left() + 36.0 + 2.0 * hover * f32::from(look == 2), shown.center().y - galley.size().y / 2.0), galley, ink.gamma_multiply(arrive));
    theme::focus_ring(painter, rect, radius::PILL, &response);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(tip)
}

/// How long the film takes to grow onto the screen.
const REVEAL: f32 = 0.7;

/// The part of a picture of aspect `aspect` that fills a box of `size` without squashing it,
/// as texture coordinates (the middle of the picture, cut at two sides).
pub fn cover_uv(size: Vec2, aspect: f32) -> Rect {
    let box_aspect = (size.x / size.y.max(1.0)).max(0.01);
    if box_aspect < aspect {
        let keep = box_aspect / aspect;
        Rect::from_min_max(pos2(0.5 - keep / 2.0, 0.0), pos2(0.5 + keep / 2.0, 1.0))
    } else {
        let keep = aspect / box_aspect;
        Rect::from_min_max(pos2(0.0, 0.5 - keep / 2.0), pos2(1.0, 0.5 + keep / 2.0))
    }
}

fn presser<'a>(who: &'a WhoPressed, slot: Slot) -> Option<Presser<'a>> {
    let (press, alpha) = who.showing(slot)?;
    Some(Presser { identity: press.identity.as_ref()?, name: &press.who, alpha, age_secs: press.at.elapsed().as_secs_f32() })
}

impl App {
    pub(crate) fn set_sub_lift(&mut self, lift: i64) {
        if lift != self.sub_lift {
            self.sub_lift = lift;
            if let Some(p) = &self.player {
                p.set_sub_lift(lift);
            }
        }
    }

    /// The chat as a solid panel at the right edge: it slides in and the rest makes room.
    /// `above_dock`: stop above the player's dock, which never moves.
    pub(crate) fn chat_side_panel(&mut self, ctx: &egui::Context, open: bool, above_dock: bool) {
        let t = self.motion.toggle(ctx, Id::new("chat-beside"), open, timing::PANEL);
        if t <= 0.0 {
            return;
        }
        // Margins that line up with the screen around it: in the player the panel's top meets
        // the room pill's and its bottom stops above the dock; in the lobby it lines up with the
        // top row and the page's own margins.
        let (top, right, gap) = if above_dock { (EDGE, EDGE, 12.0) } else { (28.0, 28.0, 8.0) };
        let full = gap + size::CHAT_W + right;
        let width = full * t;
        egui::SidePanel::right("chat").frame(egui::Frame::new().fill(if above_dock { Color32::BLACK } else { Color32::TRANSPARENT })).exact_width(width).resizable(false).show_separator_line(false).show(ctx, |ui| {
            let area = ui.max_rect();
            let screen = ctx.screen_rect();
            let bottom = if above_dock { egui::lerp((screen.bottom() - EDGE)..=(screen.bottom() - EDGE - DOCK_H - 14.0), motion::ease_out_cubic(self.controls_alpha)) } else { area.bottom() - 28.0 };
            // The panel keeps its full width and slides in from the edge, so nothing inside reflows.
            let left = area.right() - width + gap;
            let panel = Rect::from_min_max(pos2(left, area.top() + top), pos2(left + size::CHAT_W, bottom));
            ui.set_clip_rect(area);
            ui.set_opacity(motion::ease_out_cubic(t));
            ui.painter().rect_filled(panel, radius::PANEL, if above_dock { color::NIGHT_2 } else { Color32::from_rgba_unmultiplied(0x16, 0x13, 0x1C, 236) });
            ui.painter().rect_stroke(panel, radius::PANEL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
            self.chat_contents(ui, panel, above_dock);
        });
    }

    pub(crate) fn player_screen(&mut self, ctx: &egui::Context) {
        let open = self.chat_open && self.in_room();
        if !self.prefs.chat_over_film {
            self.chat_side_panel(ctx, open, true);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| self.film(ui));
    }

    fn film(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        // Under every control: it hears a click only where nothing else does.
        let ground = ui.interact(rect, Id::new("film-ground"), Sense::CLICK);
        let mut over_film = Rect::NOTHING;

        // Asked before the player is borrowed below.
        let hidden = self.picture_hidden();
        let uncover_hint = self.covered.is_some() && self.is_owner();
        let Some(p) = &mut self.session.player else {
            let msg = self.error.clone().unwrap_or_default();
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, msg, theme::body(text::BODY), color::BAD);
            return;
        };
        // mpv always draws at the window's size, even while the chat panel slides in and the
        // film's area shrinks: resizing its picture every frame is what made the film stutter.
        // The picture is scaled into the area instead, which costs nothing.
        let screen = ctx.screen_rect();
        let started = Instant::now();
        let new_picture = p.render([(screen.width() * ppp).round() as i32, (screen.height() * ppp).round() as i32]);
        if new_picture {
            let period = p.recent_f64("container-fps").filter(|fps| *fps > 1.0).map(|fps| (1000.0 / fps) as f32);
            self.diag.film_drawn(started.elapsed(), period);
        }
        let aspect = p.recent_f64("video-params/aspect").filter(|a| *a > 0.1).map(|a| a as f32);
        let fit = |area: Vec2, a: f32| if area.x / area.y > a { vec2(area.y * a, area.y) } else { vec2(area.x, area.x / a) };
        let scale = aspect.map_or(rect.width() / screen.width(), |a| fit(rect.size(), a).x / fit(screen.size(), a).x);
        let frame = Rect::from_center_size(rect.center(), screen.size() * scale);
        match self.session.film_reveal {
            // Coming on: the film grows out of the poster (or the Next episode button), the
            // picture filling its shape as it goes, corners easing square.
            Some((since, from)) if since.elapsed().as_secs_f32() < REVEAL => {
                let e = motion::ease_out_cubic(since.elapsed().as_secs_f32() / REVEAL);
                let a = aspect.unwrap_or(16.0 / 9.0);
                let to = Rect::from_center_size(rect.center(), fit(rect.size(), a));
                let shown = Rect::from_min_max(from.min + (to.min - from.min) * e, from.max + (to.max - from.max) * e);
                let corner = CornerRadius::same((f32::from(radius::L.nw) * (1.0 - e)) as u8);
                painter.add(egui::epaint::RectShape::filled(shown, corner, Color32::WHITE).with_texture(p.texture_id, cover_uv(shown.size(), a)));
                ctx.request_repaint();
            }
            _ => {
                self.session.film_reveal = None;
                painter.image(p.texture_id, frame, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        // Covered by the room's owner, or a skipped scene: the picture goes dark at once
        // (no fade in, so nothing slips through), with a quiet word about why.
        let shade = ctx.animate_bool_with_time(Id::new("picture-hidden"), hidden.is_some(), 0.25);
        if hidden.is_some() || shade > 0.0 {
            let dark = if hidden.is_some() { 1.0 } else { shade };
            painter.rect_filled(frame.expand(1.0), 0.0, Color32::BLACK.gamma_multiply(dark));
            if let Some(words) = &hidden {
                let glyph = Rect::from_center_size(frame.center() - vec2(0.0, 22.0), Vec2::splat(30.0));
                icons::paint(&painter, glyph, Icon::Cover, color::TEXT_3);
                painter.text(frame.center() + vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, words, theme::medium(text::BODY), color::TEXT_2);
                if uncover_hint {
                    painter.text(frame.center() + vec2(0.0, 38.0), egui::Align2::CENTER_CENTER, "Press B or the cover button to show the film again", theme::body(text::SMALL), color::TEXT_3);
                }
            }
        }
        let (film, film_size) = (p.gl_texture(), p.size());
        let place = p.get_f64("time-pos");
        let pos = place.unwrap_or(0.0);
        let dur = p.recent_f64("duration").unwrap_or(0.0);
        let paused = p.get_bool("pause");
        let loaded = p.recent_string("path").is_some();
        let buffering = self.session.fetch.as_ref().is_some_and(|f| !f.finished) && p.buffering();
        if let Some(blur) = &mut self.blur {
            let started = Instant::now();
            if blur.update_if_seen(film, film_size, new_picture) {
                self.diag.blur.add(started.elapsed().as_secs_f32() * 1000.0);
            }
        }
        // While the picture is hidden, the frosted controls must not show it blurred either.
        let backdrop = if hidden.is_some() { Backdrop::None } else { self.blur.as_ref().map_or(Backdrop::None, |b| Backdrop::film(b, frame)) };

        if !loaded {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Drop a film here", theme::semibold(text::TITLE), color::TEXT_3);
        }

        // Controls fade after a moment of stillness, and come back on any movement.
        let pointer = ctx.pointer_hover_pos();
        // A few seconds without moving the mouse and the film is alone on the screen,
        // wherever the pointer was left. They stay only while paused or with a menu open.
        let keep = crate::ld::autohide::Keep {
            paused: paused || matches!(self.stage, Stage::Countdown { .. }),
            menu_open: ctx.memory(|m| m.any_popup_open()) || self.room_menu.is_some(),
            // Writing in the dock's chat box.
            typing: self.dock_typing,
            ..Default::default()
        };
        // Any pointer movement at all brings them back, even a single small one.
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.autohide.wake();
        }
        let alpha = self.session.autohide.update(&ctx, &self.motion, keep, pointer.is_some_and(|at| rect.contains(at)));
        self.controls_alpha = alpha;
        self.set_sub_lift(if alpha > 0.5 { ((DOCK_H + EDGE + 10.0) / screen.height() * 100.0) as i64 } else { 0 });

        if let (Stage::Countdown { at }, true) = (self.stage, self.room.countdown > 0) {
            let left = at.saturating_duration_since(Instant::now()).as_secs_f32();
            painter.rect_filled(rect, 0.0, color::SCRIM);
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, format!("{}", left.ceil().max(1.0) as u32), theme::semibold(text::COUNTDOWN), color::WOOL);
            painter.text(rect.center() + vec2(0.0, 112.0), egui::Align2::CENTER_CENTER, "Starting together", theme::medium(text::TITLE), color::TEXT_2);
        }

        self.room_pill(ui, rect, backdrop, alpha, place, paused);

        // Technical details about the file (press I), for diagnosing playback.
        if let (true, Some(p)) = (self.show_info, &self.player) {
            let rows = [("Codec", "video-codec"), ("Pixel format", "video-params/pixelformat"), ("Colour matrix", "video-params/colormatrix"), ("Primaries", "video-params/primaries"), ("Transfer", "video-params/gamma"), ("Hardware decoding", "hwdec-current")];
            let lines: Vec<String> = rows.iter().map(|(label, prop)| format!("{label}: {}", p.get_string(prop).unwrap_or_else(|| "-".into()))).collect();
            let galley = painter.layout_no_wrap(lines.join("\n"), theme::mono(text::SMALL), color::WOOL);
            let at = rect.left_top() + vec2(EDGE + 16.0, EDGE + 74.0);
            glass::paint(&painter, Rect::from_min_size(at, galley.size()).expand(16.0), radius::XL, GlassKind::Text, backdrop);
            painter.galley(at, galley, color::WOOL);
        }

        // While the film is still arriving from friends, say how far along it is.
        if let Some(f) = self.fetch.as_ref().filter(|f| !f.finished) {
            let (done, total) = f.download.progress();
            let percent = done * 100 / total.max(1);
            let note = if buffering { format!("Waiting for more of the film to arrive · {percent}%") } else { format!("Fetching the film · {percent}%") };
            let galley = painter.layout_no_wrap(note, theme::medium(text::SMALL), color::WOOL);
            let at = rect.right_top() + vec2(-EDGE - 16.0 - galley.size().x, EDGE + 15.0);
            glass::paint(&painter, Rect::from_min_size(at, galley.size()).expand2(vec2(16.0, 10.0)), radius::PILL, GlassKind::Text, backdrop);
            painter.galley(at, galley, color::WOOL);
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // The dock is placed in the window, not in the film, so opening the chat never moves it.
        let screen = ctx.screen_rect();
        let mut top = ui.new_child(UiBuilder::new().max_rect(screen));
        top.set_clip_rect(screen);
        let dock = self.dock(&mut top, screen, backdrop, alpha, pos, dur, paused);
        self.next_episode_pill(&mut top, rect, backdrop, pos, dur);
        let fetching = self.fetch.as_ref().is_some_and(|f| !f.finished);
        self.overlay_chat(ui, &painter, rect, rect.top() + EDGE + if fetching { 52.0 } else { 0.0 }, backdrop);

        // Reactions rise on the right, clear of the chat lines.
        let lane = Rect::from_min_max(pos2(rect.right() - 330.0, rect.top() + 120.0), pos2(rect.right() - 70.0, dock.top() - 6.0));
        let mut avatars = std::mem::take(&mut self.avatars);
        self.paint_floats(&painter, lane, &mut avatars);

        if self.prefs.chat_over_film {
            let open = self.chat_open && self.in_room();
            let seconds = self.motion.fading(timing::MORPH).as_secs_f32();
            let t = ctx.animate_bool_with_time(Id::new("chat-over"), open, seconds);
            if t > 0.0 {
                // It stops above the dock, and reaches down to the bottom edge while the dock is away.
                let bottom = egui::lerp((rect.bottom() - EDGE)..=(rect.bottom() - EDGE - DOCK_H - 14.0), motion::ease_out_cubic(alpha));
                let panel = Rect::from_min_max(pos2(rect.right() - EDGE - size::CHAT_W, rect.top() + EDGE), pos2(rect.right() - EDGE, bottom));
                over_film = panel;
                let reveal = motion::chat_reveal(&self.motion, t, self.chat_button, panel);
                glass::paint_with_alpha(&painter, reveal.rect, reveal.corner, GlassKind::Text, backdrop, reveal.opacity);
                if let Some((centre, r, a)) = reveal.sparkle {
                    motion::paint_sparkle(&painter, centre, r, t * 2.4, color::WOOL.gamma_multiply(a));
                }
                if reveal.done {
                    self.avatars = avatars;
                    self.chat_contents(ui, panel, true);
                    avatars = std::mem::take(&mut self.avatars);
                }
            }
        }

        // A click on the film closes the chat, and does nothing else. The controls and the
        // chat itself are not the film, even between their buttons.
        if ground.clicked() && self.press_free && self.chat_open {
            let on_controls = alpha > 0.01 && ground.interact_pointer_pos().is_some_and(|at| dock.contains(at) || self.pill_rect.contains(at));
            if !on_controls && !ground.interact_pointer_pos().is_some_and(|at| over_film.contains(at)) {
                self.chat_open = false;
            }
        }

        let above = if self.tray_open { 176.0 } else { 14.0 };
        self.session.toasts.show(&ctx, pos2(dock.center().x, dock.top() - above), backdrop, &self.motion, &mut avatars);
        self.avatars = avatars;

        if !self.floats.is_empty() || self.messages.iter().any(|m| m.overlay && m.sent.elapsed() < Duration::from_secs(self.prefs.overlay_seconds)) {
            ctx.request_repaint();
        }
    }

    /// Top left: what is playing (a button for the room menu), who is here, the
    /// connection, and Sync.
    fn room_pill(&mut self, ui: &mut Ui, rect: Rect, backdrop: Backdrop, alpha: f32, place: Option<f64>, paused: bool) {
        if alpha <= 0.01 {
            self.pill_rect = Rect::NOTHING;
            return;
        }
        let ctx = ui.ctx().clone();
        let painter = ui.painter_at(ctx.screen_rect());
        let mut faded = painter.clone();
        faded.set_opacity(alpha);
        let fade = |c: Color32| c.gamma_multiply(alpha);
        let title = self.movie.as_ref().map(|m| m.title.clone()).or_else(|| self.episode.as_ref().map(|e| e.show.clone())).or_else(|| self.file.as_ref().map(|f| crate::media::title_from_name(&f.name))).unwrap_or_else(|| "Lamma".into());
        let title = match self.episode_numbers() {
            Some((season, episode)) => format!("{title} · S{season} E{episode}"),
            None => title,
        };
        let title = painter.layout_no_wrap(title, theme::semibold(17.0), color::WOOL);
        let title_w = title.size().x.min(320.0);

        let in_room = self.in_room();
        let people: Vec<(String, String, crate::Identity)> = std::iter::once((self.my_key(), self.name.clone(), self.my_identity()))
            .chain(self.members.iter().map(|(id, m)| (id.clone(), m.name.clone(), self.identity_of(id))))
            .collect();
        let ping = self.members.values().filter(|m| m.fresh()).filter_map(|m| m.rtt).fold(None, |worst: Option<f32>, ms| Some(worst.map_or(ms, |w| w.max(ms))));
        let holding = self.hold_until.map(|t| t.saturating_duration_since(Instant::now()).as_secs_f32());
        if holding.is_some() {
            // The seconds left are counting down.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let spread = place.and_then(|mine| lamma_core::session::Session::spread_of(&self.positions_from(mine, paused)));
        let (drift, drift_tint) = match (holding, &spread) {
            (Some(left), _) => (format!("waiting {left:.1} s"), color::WARN),
            (None, Some((gap, _))) => (format!("±{gap:.1} s"), if *gap <= f64::from(self.room.margin) { color::TEAL } else { color::WARN }),
            (None, None) => (String::new(), color::TEAL),
        };
        let ping_text = painter.layout_no_wrap(ping.map_or(String::new(), |ms| format!("{ms:.0} ms")), theme::mono(text::SMALL), color::WOOL);
        let drift_text = painter.layout_no_wrap(drift, theme::mono(text::SMALL), drift_tint);
        let stats_w = if ping.is_some() { 22.0 + ping_text.size().x + if drift_text.size().x > 0.0 { 10.0 + drift_text.size().x } else { 0.0 } } else { drift_text.size().x };

        // Widths of the parts, left to right.
        let title_zone = 10.0 + 32.0 + 10.0 + title_w + 8.0 + 14.0 + 10.0;
        let faces_w = 30.0 + 26.0 * (people.len().saturating_sub(1)) as f32;
        let sync_w = 96.0;
        let mut width = 6.0 + title_zone + 6.0;
        if in_room {
            width += 14.0 + faces_w + 14.0 + if stats_w > 0.0 { 14.0 + stats_w } else { 0.0 } + 14.0 + sync_w + 8.0;
        }
        let pill = Rect::from_min_size(rect.min + vec2(EDGE, EDGE), vec2(width, 56.0));
        self.pill_rect = pill;
        glass::paint_with_alpha(&painter, pill, radius::XL, GlassKind::Text, backdrop, alpha);
        let cy = pill.center().y;

        // Title: a button for the room's menu, lit when the pointer is on it.
        let zone = Rect::from_min_size(pos2(pill.left() + 6.0, pill.top() + 6.0), vec2(title_zone, pill.height() - 12.0));
        let title_button = ui.interact(zone, Id::new("room-title"), Sense::click());
        title_button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Room menu"));
        let hover = ctx.animate_bool_with_time(title_button.id.with("h"), title_button.hovered() || title_button.has_focus(), 0.12);
        let open_menu = self.room_menu.as_ref().is_some_and(|m| m.closing.is_none());
        painter.rect_filled(zone, CornerRadius::same(14), fade(color::WHITE_08).gamma_multiply(hover.max(f32::from(open_menu))));
        theme::focus_ring(&painter, zone, CornerRadius::same(14), &title_button);
        let mut x = zone.left() + 10.0;
        self.logo.paint(&ctx, &faded, Rect::from_min_size(pos2(x, cy - 16.0), Vec2::splat(32.0)));
        x += 42.0;
        faded.with_clip_rect(Rect::from_min_size(pos2(x, pill.top()), vec2(title_w, pill.height()))).galley(pos2(x, cy - title.size().y / 2.0), title, color::WOOL);
        x += title_w + 8.0;
        // A small chevron says it opens something; it turns over while the menu is open.
        let flip = 1.0 - 2.0 * ctx.animate_bool_with_time(Id::new("room-chevron"), open_menu, 0.18);
        let tip = pos2(x + 7.0, cy + 3.0 * flip);
        faded.line(vec![pos2(x + 2.0, cy - 2.0 * flip), tip, pos2(x + 12.0, cy - 2.0 * flip)], Stroke::new(1.8_f32, color::TEXT_2.lerp_to_gamma(color::WOOL, hover)));
        x = zone.right() + 6.0;

        let mut sync_clicked = false;
        if in_room {
            let divider = |x: f32| painter.vline(x, (cy - 12.0)..=(cy + 12.0), Stroke::new(1.0_f32, fade(color::WHITE_16)));
            divider(x);
            x += 14.0;
            // Faces: each lifts under the pointer and says whose it is.
            let mut avatars = std::mem::take(&mut self.avatars);
            let mut hovered_face = None;
            for (i, (id, name, identity)) in people.iter().enumerate() {
                let slot = Rect::from_min_size(pos2(x, cy - 15.0), Vec2::splat(30.0));
                let face = ui.interact(slot.shrink2(vec2(2.0, 0.0)), Id::new(("pill-face", id)), Sense::hover());
                let lift = ctx.animate_bool_with_time(face.id.with("h"), face.hovered(), 0.12);
                if face.hovered() {
                    hovered_face = Some(i);
                }
                let shown = Rect::from_center_size(slot.center() - vec2(0.0, 3.0 * lift), Vec2::splat(30.0 + 6.0 * lift));
                if i > 0 || lift > 0.0 {
                    // A thin ring keeps overlapping faces apart.
                    faded.circle_filled(shown.center(), shown.width() / 2.0 + 1.5, Color32::from_rgba_unmultiplied(14, 13, 18, 200));
                }
                let out = self.members.get(id).is_some_and(|m| !m.fresh());
                // Greyed while we can't hear them; the sign stays until they are in step again.
                let troubled = out || self.troubled.contains_key(id);
                avatars.paint(&faded, shown, identity.character, identity.face, Some(identity.badge), Source::Auto, if out { Color32::from_gray(110) } else { Color32::WHITE });
                if self.room_host.as_ref() == Some(id) {
                    common::crown(&faded, shown, 1.0);
                }
                if troubled {
                    icons::bad_network(&faded, shown.right_bottom() - Vec2::splat(2.0), 6.0, 1.0);
                }
                let status = if *id == self.my_key() {
                    format!("{name} (you) · {}", identity.describe())
                } else {
                    let m = &self.members[id];
                    let ms = m.rtt.map_or(String::new(), |ms| format!(" · {ms:.0} ms"));
                    let where_ = match place.and_then(|mine| lamma_core::session::Session::offset_from(m, mine)).filter(|_| m.watching && self.stage == Stage::Watching) {
                        Some(d) if d.abs() < 0.05 => " · with you".to_string(),
                        Some(d) => format!(" · {:.1} s {} you", d.abs(), if d >= 0.0 { "ahead of" } else { "behind" }),
                        None if m.watching => String::new(),
                        None => " · in the lobby".to_string(),
                    };
                    if m.fresh() { format!("{name}{ms}{where_}") } else { format!("{name} · connection trouble, they haven't left") }
                };
                face.on_hover_text(status);
                x += 26.0;
            }
            // The face under the pointer is drawn again on top, so it is not hidden by its neighbour.
            if let Some(i) = hovered_face {
                let (_, _, identity) = &people[i];
                let slot = Rect::from_min_size(pos2(pill.left() + 6.0 + title_zone + 6.0 + 14.0 + 26.0 * i as f32, cy - 15.0), Vec2::splat(30.0));
                let lift = ctx.animate_bool_with_time(Id::new(("pill-face", &people[i].0)).with("h"), true, 0.12);
                let shown = Rect::from_center_size(slot.center() - vec2(0.0, 3.0 * lift), Vec2::splat(30.0 + 6.0 * lift));
                faded.circle_filled(shown.center(), shown.width() / 2.0 + 1.5, Color32::from_rgba_unmultiplied(14, 13, 18, 220));
                avatars.paint(&faded, shown, identity.character, identity.face, Some(identity.badge), Source::Auto, Color32::WHITE);
            }
            self.avatars = avatars;
            x += 4.0 + 14.0;
            if stats_w > 0.0 {
                divider(x - 7.0);
                x += 7.0;
                let stats = Rect::from_min_size(pos2(x, pill.top()), vec2(stats_w, pill.height()));
                if let Some(ms) = ping {
                    common::signal(&faded, pos2(x, cy), ms);
                    x += 22.0;
                    faded.galley(pos2(x, cy - ping_text.size().y / 2.0), ping_text.clone(), color::WOOL);
                    x += ping_text.size().x + 10.0;
                }
                faded.galley(pos2(x, cy - drift_text.size().y / 2.0), drift_text, drift_tint);
                let tip = match &spread {
                    Some((gap, behind)) if *gap > f64::from(self.room.margin) => format!("Slowest connection {} · {gap:.1} s between you all, {behind} is last · allowed {} s", ping.map_or("-".to_string(), |ms| format!("{ms:.0} ms")), self.room.margin),
                    Some((gap, _)) => format!("Slowest connection {} · {gap:.1} s between you all, inside the allowed {} s", ping.map_or("-".to_string(), |ms| format!("{ms:.0} ms")), self.room.margin),
                    None => "Connection to your friends".to_string(),
                };
                ui.interact(stats, Id::new("pill-stats"), Sense::hover()).on_hover_text(tip);
                x = stats.right() + 14.0;
            }
            divider(x - 7.0);
            // Sync, at the end of the room's line.
            // Sync also waits for a friend with connection trouble.
            let can_sync = (spread.is_some() || self.troubled.values().any(|t| matches!(t, lamma_core::session::Trouble::Out))) && holding.is_none() && self.waiting_for.is_empty();
            let sync_rect = Rect::from_min_size(pos2(x, cy - 19.0), vec2(sync_w, 38.0));
            let mut sync_ui = ui.new_child(UiBuilder::new().max_rect(sync_rect));
            sync_ui.set_opacity(alpha);
            let mut avatars = std::mem::take(&mut self.avatars);
            sync_clicked = sync_pill(&mut sync_ui, &mut avatars, sync_rect.size(), can_sync, presser(&self.who, Slot::Sync)).clicked();
            self.avatars = avatars;
        }
        let _ = tip;

        // The room's menu: a glass sheet that springs out of the title.
        if title_button.clicked() {
            match &mut self.room_menu {
                Some(menu) if menu.closing.is_none() => menu.close(),
                _ => self.room_menu = Some(RoomMenu::new()),
            }
        }
        if self.room_menu.is_none() {
            let _ = title_button.on_hover_text(if in_room { "Room menu: invite, lobby, film, settings" } else { "Menu: film, room, settings" });
        }
        let chosen = self.room_menu_sheet(ui, zone, in_room, people.len(), backdrop);
        if sync_clicked {
            self.act(Act::SyncNow);
        }
        match chosen {
            Some(Menu::CopyInvite) => self.copy_invite(2),
            Some(Menu::Lobby) => {
                // Step out of the film to the lobby; "Join the film" brings you back.
                // Only this screen pauses: the others keep watching.
                self.record_history();
                self.set_paused(true);
                self.stage = Stage::Lobby;
                self.ready = false;
                self.tray_open = false;
                self.send_presence();
            }
            Some(Menu::Open) => self.open_dialog(),
            Some(Menu::Subtitle) => self.subtitle_dialog(),
            Some(Menu::Skips) => self.skips_dialog(),
            Some(Menu::Settings) => self.open_settings(0),
            Some(Menu::Keys) => self.show_keys = true,
            Some(Menu::Intro) => {
                self.save_intro(None);
                self.intro_mark = None;
                self.toasts.info("Use the Mark intro button next to play: once when the intro starts, once when it ends.");
            }
            Some(Menu::Leave) => self.leave_room(),
            Some(Menu::StartRoom) => {
                self.create_room();
                self.toast("Opening the room…".into());
            }
            // Going Home from a room leaves it: your place is kept on the film.
            Some(Menu::Home) if self.in_room() => self.leave_room(),
            Some(Menu::Home) => {
                self.set_paused(true);
                self.record_history();
                self.chat_counts.clear();
                self.home = true;
            }
            None => {}
        }
    }

    /// Which intro button to show beside play right now, if any.
    fn intro_button(&self, pos: f64, dur: f64) -> Option<IntroButton> {
        self.episode.as_ref()?;
        if self.in_lobby() {
            return None;
        }
        if let Some(start) = self.intro_mark {
            return Some(IntroButton::Ending(pos - start));
        }
        match self.intro() {
            Some(intro) => (!self.intro_skipped && intro.skip_from(pos, dur).is_some()).then_some(IntroButton::Skip),
            // No intro known: offer to mark one during the first part of the episode.
            None => (pos < if dur > 0.0 { (dur * 0.5).min(600.0) } else { 600.0 }).then_some(IntroButton::Mark),
        }
    }

    /// "Next episode", at the top of the film, in the last moments of an episode.
    fn next_episode_pill(&mut self, ui: &mut Ui, film: Rect, backdrop: Backdrop, pos: f64, dur: f64) {
        let ctx = ui.ctx().clone();
        let lead = (dur * 0.1).min(120.0).max(20.0);
        let due = self.next_file.is_some() && dur > 0.0 && dur - pos <= lead && !self.in_lobby();
        let t = self.motion.toggle(&ctx, Id::new("next-episode"), due, Duration::from_millis(320));
        let Some((_, next)) = &self.next_file else { return };
        if t <= 0.0 {
            return;
        }
        let words = format!("S{} · E{}", next.season_or_one(), next.episode);
        let painter = ui.painter().clone();
        let label = painter.layout_no_wrap("Next episode".to_owned(), theme::semibold(16.0), color::WOOL);
        let detail = painter.layout_no_wrap(words, theme::mono_medium(12.5), color::TEXT_2);
        let width = 18.0 + label.size().x + 12.0 + detail.size().x + 14.0 + 36.0 + 8.0;
        // Top centre of the film; to the right of the room's line if the window is narrow.
        let left = (film.center().x - width / 2.0).max(self.pill_rect.right() + 16.0).min(film.right() - EDGE - width);
        let ease = motion::ease_out_cubic(t);
        let rect = Rect::from_min_size(pos2(left, film.top() + EDGE + 4.0 - 18.0 * (1.0 - ease)), vec2(width, 48.0));
        self.next_spot = Some(rect);
        let response = ui.interact(rect, Id::new("next-episode-button"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Next episode"));
        let hover = ctx.animate_bool_with_time(response.id.with("h"), response.hovered(), 0.14);
        let press = ctx.animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.07);
        let shown = rect.expand(1.5 * hover - 1.5 * press);
        painter.add(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha((90.0 * ease) as u8) }.as_shape(shown, radius::PILL));
        glass::paint_with_alpha(&painter, shown, radius::PILL, GlassKind::Text, backdrop, ease);
        painter.rect_filled(shown, radius::PILL, Color32::from_rgba_unmultiplied(16, 14, 22, (120.0 * ease) as u8));
        painter.rect_stroke(shown, radius::PILL, Stroke::new(1.0_f32, color::AMBER.gamma_multiply((0.35 + 0.65 * hover) * ease)), StrokeKind::Inside);
        let cy = shown.center().y;
        let mut x = shown.left() + 18.0;
        painter.galley(pos2(x, cy - label.size().y / 2.0), label.clone(), color::WOOL.gamma_multiply(ease));
        x += label.size().x + 12.0;
        painter.galley(pos2(x, cy - detail.size().y / 2.0), detail, color::TEXT_2.gamma_multiply(ease));
        let disc = pos2(shown.right() - 8.0 - 18.0 + 2.0 * hover, cy);
        painter.circle_filled(disc, 18.0, color::AMBER.gamma_multiply(ease));
        icons::paint(&painter, Rect::from_center_size(disc, Vec2::splat(16.0)), Icon::Next, color::NIGHT.gamma_multiply(ease));
        theme::focus_ring(&painter, rect, radius::PILL, &response);
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let tip = if self.in_room() { "Open the next episode for everyone. It waits at the start until someone presses play." } else { "Open the next episode" };
        if response.on_hover_text(tip).clicked() {
            self.next_episode();
        }
    }

    /// Paints the title's menu (if it is on screen) and returns what was chosen.
    fn room_menu_sheet(&mut self, ui: &mut Ui, title: Rect, in_room: bool, watching: usize, backdrop: Backdrop) -> Option<Menu> {
        let ctx = ui.ctx().clone();
        let menu = self.room_menu.as_mut()?;
        menu.seen = Instant::now();
        let reduced = self.motion.reduced;
        let age = menu.since.elapsed().as_secs_f32();
        let open_t = if reduced { (age / 0.12).min(1.0) } else { (age / 0.32).min(1.0) };
        let close_t = menu.closing.map_or(0.0, |at| (at.elapsed().as_secs_f32() / if reduced { 0.1 } else { 0.16 }).min(1.0));
        if close_t >= 1.0 {
            self.room_menu = None;
            ctx.request_repaint();
            return None;
        }
        ctx.request_repaint();

        // The rows, grouped: the room, the film, the app, then the way out.
        let invite_code = match &self.link {
            Link::InRoom { invite } => Some(invite.chars().take(4).chain("…".chars()).chain(invite.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev()).collect::<String>().to_uppercase()),
            _ => None,
        };
        let mut rows = Vec::new();
        let mut row = |what, icon, words, hint: Option<String>, danger, group| rows.push(MenuRow { what, icon, words, hint, danger, group });
        if in_room {
            row(Menu::CopyInvite, Icon::Copy, "Copy invite", invite_code, false, false);
            row(Menu::Lobby, Icon::Lobby, "Back to the lobby", None, false, false);
        } else if !matches!(self.link, Link::Connecting) {
            row(Menu::StartRoom, Icon::Plus, "Start a room with this film", None, false, false);
        }
        row(Menu::Open, Icon::Film, "Open another film…", None, false, true);
        if in_room {
            row(Menu::Subtitle, Icon::Subtitles, "Add a subtitle for everyone…", None, false, false);
            let skipping = self.skips.as_ref().map(|l| format!("{} scenes", l.chosen(&self.skip_filter).len()));
            row(Menu::Skips, Icon::Cover, "Add a skip file…", skipping, false, false);
        }
        if self.episode.is_some() && self.intro().is_some() {
            row(Menu::Intro, Icon::History, "Mark the intro again", self.intro().map(|i| clock(i.length)), false, false);
        }
        row(Menu::Settings, Icon::Settings, "Settings", None, false, true);
        row(Menu::Keys, Icon::Keyboard, "Keyboard shortcuts", Some("?".into()), false, false);
        if in_room {
            row(Menu::Leave, Icon::Leave, "Leave room", None, true, true);
        } else {
            row(Menu::Home, Icon::Home, "Home", None, false, true);
        }
        if rows.first().is_some_and(|r| r.group) {
            rows[0].group = false;
        }
        let height = MENU_PAD + MENU_HEAD + rows.iter().map(|r| MENU_ROW + if r.group { MENU_GAP } else { 0.0 }).sum::<f32>() + MENU_PAD;
        let origin = title.left_bottom() + vec2(0.0, 12.0);
        let sheet = Rect::from_min_size(origin, vec2(MENU_W, height));

        // Keyboard: arrows move, Enter picks. (Esc is handled with the other keys.)
        let menu = self.room_menu.as_mut()?;
        let open = menu.closing.is_none() && menu.copied.is_none();
        let mut chosen = None;
        if open {
            let (down, up, enter) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown) || (i.key_pressed(egui::Key::Tab) && !i.modifiers.shift), i.key_pressed(egui::Key::ArrowUp) || (i.key_pressed(egui::Key::Tab) && i.modifiers.shift), i.key_pressed(egui::Key::Enter)));
            let n = rows.len();
            if down {
                menu.focus = Some(menu.focus.map_or(0, |f| (f + 1) % n));
            }
            if up {
                menu.focus = Some(menu.focus.map_or(n - 1, |f| (f + n - 1) % n));
            }
            if enter {
                chosen = menu.focus.map(|f| rows[f].what);
            }
        }

        // The sheet grows out of the chevron with a little spring, and shrinks back as it goes.
        let grow = if reduced { 1.0 } else { 0.9 + 0.1 * motion::ease_out_back(open_t) } * (1.0 - 0.04 * close_t);
        let alpha = motion::ease_out_cubic((age / 0.14).min(1.0)) * (1.0 - close_t);
        let pivot = pos2(title.right() - 24.0, origin.y);
        let lift = if reduced { 0.0 } else { -6.0 * (1.0 - motion::ease_out_cubic(open_t)) - 4.0 * close_t };
        let area = egui::Area::new(Id::new("room-menu-sheet")).order(egui::Order::Foreground).fixed_pos(origin).constrain(false);
        let shown = area.show(&ctx, |ui| {
            let (_, sheet_response) = ui.allocate_exact_size(sheet.size(), Sense::click());
            let painter = ui.painter().clone();
            // Soft shadow, then glass.
            painter.add(egui::Shadow { offset: [0, 14], blur: 36, spread: 0, color: Color32::from_black_alpha((110.0 * alpha) as u8) }.as_shape(sheet, radius::L));
            glass::paint_with_alpha(&painter, sheet, radius::L, GlassKind::Text, backdrop, alpha);
            painter.rect_filled(sheet, radius::L, Color32::from_rgba_unmultiplied(16, 14, 22, (175.0 * alpha) as u8));

            // Head: what this menu is for, and who is here.
            let head_y = sheet.top() + MENU_PAD + MENU_HEAD / 2.0;
            painter.text(pos2(sheet.left() + 18.0, head_y), egui::Align2::LEFT_CENTER, if in_room { "THIS ROOM" } else { "THIS FILM" }, theme::mono_medium(11.0), color::TEXT_3.gamma_multiply(alpha));
            if in_room {
                let words = format!("{watching} watching");
                let galley = painter.layout_no_wrap(words, theme::medium(12.5), color::TEXT_2.gamma_multiply(alpha));
                let right = sheet.right() - 18.0;
                painter.galley(pos2(right - galley.size().x, head_y - galley.size().y / 2.0), galley.clone(), color::TEXT_2);
                // A live dot that breathes.
                let breathe = if reduced { 0.0 } else { (age * 2.4).sin() * 0.5 + 0.5 };
                let dot = pos2(right - galley.size().x - 10.0, head_y);
                painter.circle_filled(dot, 3.0 + 3.5 * breathe, color::TEAL.gamma_multiply(0.22 * alpha));
                painter.circle_filled(dot, 3.0, color::TEAL.gamma_multiply(alpha));
            }

            // Where each row sits.
            let mut y = sheet.top() + MENU_PAD + MENU_HEAD;
            let mut spots = Vec::new();
            for r in &rows {
                if r.group {
                    painter.hline((sheet.left() + 18.0)..=(sheet.right() - 18.0), y + MENU_GAP / 2.0, Stroke::new(1.0_f32, color::WHITE_08.gamma_multiply(alpha)));
                    y += MENU_GAP;
                }
                spots.push(Rect::from_min_size(pos2(sheet.left() + MENU_PAD, y), vec2(MENU_W - 2.0 * MENU_PAD, MENU_ROW)));
                y += MENU_ROW;
            }

            // Pointer: hovering a row moves the focus there; clicking picks it.
            let menu = self.room_menu.as_mut().expect("menu");
            let mut pressed = None;
            let mut responses = Vec::new();
            for (i, spot) in spots.iter().enumerate() {
                let response = ui.interact(*spot, Id::new(("room-menu-row", i)), Sense::click());
                if open && response.hovered() && ui.input(|inp| inp.pointer.delta() != Vec2::ZERO || menu.focus.is_none()) {
                    menu.focus = Some(i);
                }
                if response.is_pointer_button_down_on() {
                    pressed = Some(i);
                }
                if open && response.clicked() {
                    chosen = Some(rows[i].what);
                }
                responses.push(response);
            }
            if open && !responses.iter().any(|r| r.hovered()) && sheet_response.hovered() && ui.input(|inp| inp.pointer.delta() != Vec2::ZERO) {
                // Between rows (the head, a line): keep the last row lit, as menus do.
            }

            // The highlight glides between rows instead of jumping.
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            let target = menu.focus.map(|f| spots[f].top());
            if let Some(target) = target {
                let now = menu.glide.unwrap_or(target);
                let step = if reduced { 1.0 } else { 1.0 - (-dt * 26.0).exp() };
                menu.glide = Some(now + (target - now) * step);
            }
            let lit = ctx.animate_bool_with_time(Id::new("room-menu-lit"), target.is_some() && open, 0.12);
            if let (Some(glide_y), Some(focus)) = (menu.glide, menu.focus) {
                let press = if pressed == Some(focus) { 1.0 } else { 0.0 };
                let press = ctx.animate_value_with_time(Id::new("room-menu-press"), press, 0.08);
                let band = Rect::from_min_size(pos2(sheet.left() + MENU_PAD, glide_y), vec2(MENU_W - 2.0 * MENU_PAD, MENU_ROW)).shrink(1.5 * press);
                let danger = rows[focus].danger;
                let fill = if danger { Color32::from_rgba_unmultiplied(214, 84, 96, 44) } else { Color32::from_rgba_unmultiplied(255, 244, 228, 16) };
                let edge = if danger { Color32::from_rgba_unmultiplied(232, 104, 116, 70) } else { Color32::from_rgba_unmultiplied(255, 244, 228, 26) };
                painter.rect_filled(band, CornerRadius::same(12), fill.gamma_multiply(lit * alpha * (1.0 - 0.25 * press)));
                painter.rect_stroke(band, CornerRadius::same(12), Stroke::new(1.0_f32, edge.gamma_multiply(lit * alpha)), StrokeKind::Inside);
            }

            // The rows, arriving one after another.
            for (i, (r, spot)) in rows.iter().zip(&spots).enumerate() {
                let arrive = if reduced { 1.0 } else { motion::ease_out_cubic(((age - 0.05 - 0.028 * i as f32) / 0.2).clamp(0.0, 1.0)) };
                let row_alpha = arrive * alpha;
                let spot = spot.translate(vec2(0.0, 7.0 * (1.0 - arrive)));
                let on = ctx.animate_bool_with_time(Id::new(("room-menu-on", i)), menu.focus == Some(i) && open, 0.14);
                let cy = spot.center().y;
                let tone = if r.danger { color::TEXT_2.lerp_to_gamma(color::BAD, 0.55 + 0.45 * on) } else { color::TEXT_2.lerp_to_gamma(color::WOOL, on) };
                // Icon in a small tile that warms up under the pointer.
                let tile = Rect::from_center_size(pos2(spot.left() + 10.0 + 16.0, cy), Vec2::splat(32.0 + 2.0 * on));
                // Lit, the tile turns solid (amber, or red for leaving) with a dark icon, like the play button.
                let solid = if r.danger { color::BAD } else { color::AMBER };
                let tile_fill = color::WHITE_08.lerp_to_gamma(solid, on);
                painter.rect_filled(tile, CornerRadius::same(10), tile_fill.gamma_multiply(row_alpha));
                let rest = if r.danger { color::BAD } else { color::TEXT_2 };
                let icon_tone = rest.lerp_to_gamma(color::NIGHT, on);
                icons::paint(&painter, Rect::from_center_size(tile.center(), Vec2::splat(18.0)), r.icon, icon_tone.gamma_multiply(row_alpha));
                // Words, nudged right a little when lit.
                let x = tile.right() + 12.0 + 3.0 * on;
                let words = painter.layout_no_wrap(r.words.to_string(), theme::medium(15.0), tone);
                painter.galley(pos2(x, cy - words.size().y / 2.0), words, tone.gamma_multiply(row_alpha));
                // Right side: a hint (the code, a key) or an arrow that slides in.
                let right = spot.right() - 12.0;
                if let Some(hint) = &r.hint {
                    let galley = painter.layout_no_wrap(hint.clone(), theme::mono_medium(12.0), color::TEXT_3);
                    let chip = Rect::from_min_max(pos2(right - galley.size().x - 14.0, cy - 11.0), pos2(right, cy + 11.0));
                    painter.rect_stroke(chip, CornerRadius::same(7), Stroke::new(1.0_f32, color::WHITE_16.gamma_multiply(row_alpha)), StrokeKind::Inside);
                    painter.galley(chip.center() - galley.size() / 2.0, galley, color::TEXT_3.lerp_to_gamma(color::WOOL, on).gamma_multiply(row_alpha));
                } else if on > 0.01 {
                    let ax = right - 6.0 - 6.0 * (1.0 - on);
                    let arrow = tone.gamma_multiply(on * row_alpha);
                    painter.line(vec![pos2(ax - 4.0, cy - 5.0), pos2(ax + 1.0, cy), pos2(ax - 4.0, cy + 5.0)], Stroke::new(1.8_f32, arrow));
                }
                if r.what == Menu::CopyInvite && menu.copied.is_some() {
                    common::copied_slide(&painter, spot, CornerRadius::same(12), menu.copied, "Invite copied");
                }
            }
            if !responses.is_empty() && open && menu.focus.is_some_and(|f| responses[f].hovered()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        });
        ctx.set_transform_layer(shown.response.layer_id, egui::emath::TSTransform::new(vec2(pivot.x * (1.0 - grow), pivot.y * (1.0 - grow) + lift), grow));

        let menu = self.room_menu.as_mut()?;
        // A click anywhere else closes it (the title's own click toggles it above).
        if open && ctx.input(|i| i.pointer.any_pressed()) {
            let at = ctx.input(|i| i.pointer.interact_pos());
            if at.is_some_and(|p| !sheet.contains(p) && !title.contains(p)) {
                menu.close();
            }
        }
        // After "Invite copied" has shown for a moment, the menu closes by itself.
        if menu.copied.is_some_and(|at| at.elapsed() > Duration::from_millis(1100)) {
            menu.close();
        }
        match chosen {
            Some(Menu::CopyInvite) => {
                menu.copied = Some(Instant::now());
                menu.focus = Some(0);
            }
            Some(_) => menu.close(),
            None => {}
        }
        chosen
    }

    /// The glass dock: seek rail on top, controls under it. Returns where it sits.
    #[allow(clippy::too_many_arguments)]
    fn dock(&mut self, ui: &mut Ui, rect: Rect, backdrop: Backdrop, alpha: f32, pos: f64, dur: f64, paused: bool) -> Rect {
        // Wide enough for a chat box between the controls.
        let width = (rect.width() - 2.0 * EDGE).min(1400.0);
        let dock = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - EDGE - DOCK_H / 2.0), vec2(width, DOCK_H));
        self.dock_rect = dock;
        if alpha <= 0.01 {
            self.chat_button = Rect::from_center_size(dock.right_center() - vec2(90.0, -20.0), Vec2::splat(size::CONTROL));
            self.dock_typing = false;
            return dock;
        }
        let ctx = ui.ctx().clone();
        let painter = ui.painter_at(rect);
        let fade = |c: Color32| c.gamma_multiply(alpha);
        glass::paint_with_alpha(&painter, dock, radius::PANEL, GlassKind::Text, backdrop, alpha);
        let mut act = None;
        let mut cover: Option<bool> = None;
        let in_room = self.in_room();
        let mut avatars = std::mem::take(&mut self.avatars);

        // --- Seek rail ---
        let cy = dock.top() + 24.0;
        let shown = self.seeking.unwrap_or(pos);
        painter.text(pos2(dock.left() + 20.0, cy), egui::Align2::LEFT_CENTER, clock(shown), theme::mono(text::SMALL), fade(color::WOOL));
        painter.text(pos2(dock.right() - 20.0, cy), egui::Align2::RIGHT_CENTER, clock(dur), theme::mono(text::SMALL), fade(color::TEXT_2));
        let (x0, x1) = (dock.left() + 96.0, dock.right() - 96.0);
        let rail = Rect::from_min_max(pos2(x0, cy - 11.0), pos2(x1, cy + 11.0));
        let seek = ui.interact(rail, Id::new("seek-rail"), if dur > 0.0 { Sense::click_and_drag() } else { Sense::hover() });
        seek.widget_info(|| egui::WidgetInfo::slider(true, shown, "Position in the film"));
        let at = |seconds: f64| x0 + (if dur > 0.0 { (seconds / dur).clamp(0.0, 1.0) } else { 0.0 }) as f32 * (x1 - x0);
        let under_pointer = seek.interact_pointer_pos().or(seek.hover_pos()).map(|p| f64::from(((p.x - x0) / (x1 - x0)).clamp(0.0, 1.0)) * dur);
        if seek.dragged() {
            self.seeking = under_pointer.or(self.seeking);
        }
        if seek.drag_stopped() {
            act = self.seeking.take().map(Act::Seek);
        } else if seek.clicked() {
            act = under_pointer.map(Act::Seek);
            self.seeking = None;
        }
        painter.rect_filled(Rect::from_min_max(pos2(x0, cy - 2.0), pos2(x1, cy + 2.0)), 2.0, fade(color::WHITE_16));
        // A film still arriving, for whoever is fetching it and whoever is sending it: each
        // fetcher's colour fills the bar as their copy arrives.
        let fills = self.fetch_fills();
        if !fills.is_empty() {
            common::fetch_fills(&painter, x0, x1, cy, 6.0, &fills, self.started.elapsed().as_secs_f32(), alpha, self.motion.reduced);
            ctx.request_repaint();
        }
        let thumb = at(shown);
        // The bar and the play button wear the colour of whoever pressed last (you, at first).
        let accent = self.accent();
        if self.accent_moving() {
            ctx.request_repaint();
        }
        painter.rect_filled(Rect::from_min_max(pos2(x0, cy - 2.0), pos2(thumb, cy + 2.0)), 2.0, fade(accent));
        let grow = ctx.animate_bool_with_time(seek.id.with("h"), seek.hovered() || seek.dragged(), 0.12);
        painter.circle_filled(pos2(thumb, cy), 7.0 + grow * 2.0, fade(color::WOOL));
        theme::focus_ring(&painter, rail, radius::XS, &seek);
        if self.stage == Stage::Watching {
            // Friends ride the rail where they are in the film.
            for (id, m) in self.members.iter().filter(|(_, m)| m.fresh() && m.watching) {
                if let Some(theirs) = m.position_now() {
                    let who = self.identity_of(id);
                    avatars.paint(&painter, Rect::from_center_size(pos2(at(theirs), cy - 17.0), Vec2::splat(18.0)), who.character, who.face, None, Source::Drawn, fade(Color32::WHITE));
                }
            }
        }
        // Pinned moments sit on the bar: hover to see whose, click to jump there.
        let mut jump = None;
        if dur > 0.0 {
            // Scenes the room skips: a red stretch on the bar.
            if let Some(list) = &self.session.skips {
                for cut in list.chosen(&self.session.skip_filter) {
                    let (a, b) = (at(cut.start.max(0.0)), at(cut.end.min(dur)));
                    if b > a {
                        let band = Rect::from_min_max(pos2(a, cy - 2.0), pos2(b.max(a + 2.0), cy + 2.0));
                        painter.rect_filled(band, 1.0, fade(color::BAD.gamma_multiply(0.85)));
                        let what = match cut.action {
                            lamma_core::skips::Action::Skip => "skipped",
                            lamma_core::skips::Action::Blank => "picture hidden",
                            lamma_core::skips::Action::Mute => "sound off",
                        };
                        ui.interact(band.expand2(vec2(2.0, 6.0)), Id::new(("skip-cut", cut.start.to_bits())), Sense::hover())
                            .on_hover_text(format!("{} · {} · {}–{}", cut.kind.label(), what, clock(cut.start), clock(cut.end)));
                    }
                }
            }
            // Where each person last left: their face hangs under the bar on a little stem.
            for place in &self.session.last_places {
                let x = at(place.at);
                let centre = pos2(x, cy + 16.0);
                let hit = ui.interact(Rect::from_center_size(centre, Vec2::splat(18.0)), Id::new(("last-place", &place.id)), Sense::click());
                let grow = ctx.animate_bool_with_time(hit.id.with("h"), hit.hovered(), 0.12);
                let side = 16.0 + 10.0 * grow;
                let shown = Rect::from_center_size(centre + vec2(0.0, 4.0 * grow), Vec2::splat(side));
                painter.line_segment([pos2(x, cy + 3.0), pos2(x, shown.top())], Stroke::new(1.0_f32, fade(color::WOOL.gamma_multiply(0.5))));
                painter.circle_filled(shown.center(), side / 2.0 + 1.5, Color32::from_rgba_unmultiplied(14, 13, 18, (210.0 * alpha) as u8));
                avatars.paint(&painter, shown, place.identity.character, place.identity.face, None, Source::Auto, Color32::from_gray(225).gamma_multiply(alpha));
                let who = if place.id == self.me { "You".to_string() } else { place.who.clone() };
                if hit.on_hover_text(format!("{who} left here, at {}. Click to go there.", clock(place.at))).clicked() {
                    jump = Some(place.at + 3.0);
                }
            }
            for m in &self.session.moments {
                let centre = pos2(at(m.at), cy);
                let hit = ui.interact(Rect::from_center_size(centre, Vec2::splat(22.0)), Id::new(("moment", m.id)), Sense::click());
                let grow = ctx.animate_bool_with_time(hit.id.with("h"), hit.hovered(), 0.12);
                let side = 22.0 + 18.0 * grow;
                let shown = Rect::from_center_size(centre - vec2(0.0, 12.0 * grow), Vec2::splat(side));
                painter.circle_filled(shown.center(), side / 2.0 + 1.5, Color32::from_rgba_unmultiplied(14, 13, 18, (210.0 * alpha) as u8));
                match &m.sticker {
                    Sticker::Character(reaction) => avatars.paint(&painter, shown, m.character, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(alpha)),
                    Sticker::Emoji(key) => self.emoji.paint(&painter, shown.shrink(side * 0.08), key, alpha),
                }
                if hit.on_hover_text(format!("{} pinned this at {}. Click to jump there.", m.who, clock(m.at))).clicked() {
                    jump = Some(m.at);
                }
            }
        }
        if let Some(to) = jump {
            // A few seconds early, so the moment can be seen coming.
            act = Some(Act::Seek((to - 3.0).max(0.0)));
        }
        if let Some((press, a)) = self.who.showing(Slot::SeekBar) {
            if let Some(who) = &press.identity {
                avatars.paint(&painter, Rect::from_center_size(pos2(thumb, cy - 26.0), Vec2::splat(30.0)), who.character, who.face, Some(who.badge), Source::Auto, fade(Color32::WHITE).gamma_multiply(a));
            }
        }
        if let Some(seconds) = under_pointer.filter(|_| dur > 0.0) {
            seek.on_hover_text_at_pointer(clock(seconds));
        }

        // --- Controls ---
        let row = Rect::from_min_max(pos2(dock.left() + 18.0, dock.bottom() - 16.0 - size::PLAY), pos2(dock.right() - 18.0, dock.bottom() - 16.0));
        let mut row_ui = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
        row_ui.set_opacity(alpha);
        row_ui.spacing_mut().item_spacing.x = 8.0;
        let mut toggle_tray = false;
        let mut toggle_chat = false;
        let mut send_from_dock = false;
        let (mut skip_intro, mut mark_intro) = (false, false);
        let mut react_rect = Rect::NOTHING;
        let mut cc_response = None;
        {
            let ui = &mut row_ui;
            if widgets::play_button_in(ui, &mut avatars, paused, backdrop, 1.0, presser(&self.who, Slot::PlayPause), accent).clicked() {
                act = Some(Act::TogglePause);
            }
            // Series and anime: the intro button lives beside play.
            match self.intro_button(pos, dur) {
                Some(IntroButton::Skip) => {
                    if intro_pill(ui, Icon::Next, "Skip intro", 2, "Jump past the opening titles, for everyone").clicked() {
                        skip_intro = true;
                    }
                }
                Some(IntroButton::Mark) => {
                    if intro_pill(ui, Icon::Plus, "Mark intro", 0, "Press when the opening titles start, and again when they end. Later episodes then get a Skip intro button.").clicked() {
                        mark_intro = true;
                    }
                }
                Some(IntroButton::Ending(since)) => {
                    if intro_pill(ui, Icon::Check, &format!("Intro ends here · {}", clock(since.max(0.0))), 1, "Press the moment the opening titles end").clicked() {
                        mark_intro = true;
                    }
                }
                None => {}
            }
            let (gap, _) = ui.allocate_exact_size(vec2(9.0, 28.0), Sense::hover());
            ui.painter().vline(gap.center().x, gap.y_range(), Stroke::new(1.0_f32, color::WHITE_16));
            if DockButton::new(Icon::Back10, "Back 10 s (←)", backdrop).presser(presser(&self.who, Slot::Back10)).show(ui, &mut avatars).clicked() {
                act = Some(Act::Seek(pos - 10.0));
            }
            if DockButton::new(Icon::Forward10, "Ahead 10 s (→)", backdrop).presser(presser(&self.who, Slot::Forward10)).show(ui, &mut avatars).clicked() {
                act = Some(Act::Seek(pos + 10.0));
            }
            // The room's owner can cover the picture for everyone, without pausing.
            if in_room && self.is_owner() {
                let covered = self.covered.is_some();
                if DockButton::new(Icon::Cover, if covered { "Show the film again (B)" } else { "Cover the picture for everyone (B)" }, backdrop).accent(Accent::Rose, covered).show(ui, &mut avatars).clicked() {
                    cover = Some(!covered);
                }
            }
            if let Some(p) = &self.player {
                let muted = p.get_bool("mute");
                if DockButton::new(if muted { Icon::Mute } else { Icon::Volume }, "Mute (M)", backdrop).accent(Accent::Wool, muted).show(ui, &mut avatars).clicked() {
                    let _ = p.mpv.set_property("mute", !muted);
                }
                let mut volume = p.get_f64("volume").unwrap_or(100.0);
                if volume_rail(ui, &mut volume, muted) {
                    let _ = p.mpv.set_property("volume", volume);
                    if muted {
                        let _ = p.mpv.set_property("mute", false);
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let full = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                if DockButton::new(if full { Icon::ExitFullscreen } else { Icon::Fullscreen }, "Full screen (F)", backdrop).show(ui, &mut avatars).clicked() {
                    self.toggle_fullscreen();
                }
                if in_room {
                    let chat = DockButton::new(Icon::Chat, "Chat (C)", backdrop).accent(Accent::Wool, self.chat_open).show(ui, &mut avatars);
                    self.chat_button = chat.rect;
                    if self.unread > 0 && !self.chat_open {
                        let badge = chat.rect.right_top() + vec2(-3.0, 3.0);
                        ui.painter().circle_filled(badge, 10.0, color::WOOL);
                        ui.painter().text(badge, egui::Align2::CENTER_CENTER, self.unread.min(99).to_string(), theme::mono_medium(11.0), color::INK);
                    }
                    toggle_chat = chat.clicked();
                    // The chat box: write to the room with the panel open or closed.
                    let room = ui.available_width() - 2.0 * (size::CONTROL + 8.0) - 8.0;
                    if room >= 120.0 {
                        send_from_dock = self.dock_chat_box(ui, room, &mut avatars);
                    } else {
                        self.dock_typing = false;
                    }
                    let react = DockButton::new(Icon::React, "Reactions (R)", backdrop).accent(Accent::Rose, self.tray_open).show(ui, &mut avatars);
                    react_rect = react.rect;
                    toggle_tray = react.clicked();
                }
                let subtitles = DockButton::new(Icon::Subtitles, "Subtitles and sound", backdrop).presser(presser(&self.who, Slot::Subtitles)).show(ui, &mut avatars);
                cc_response = Some(subtitles);
            });
        }

        // Subtitles and audio menu.
        let mut pick_sub = None;
        let mut pick_audio = None;
        let mut add_sub = false;
        if let (Some(response), Some(p)) = (cc_response, &self.player) {
            let id = Id::new("subtitle-menu");
            if response.clicked() {
                ui.memory_mut(|m| {
                    m.toggle_popup(id);
                    m.data.insert_temp(id.with("fresh"), true);
                });
            }
            // Asked only while the menu is open: it takes several questions to mpv per track.
            let (subs, audio) = if ui.memory(|m| m.is_popup_open(id)) { (p.sub_tracks(), p.audio_tracks()) } else { Default::default() };
            // A film can carry dozens of tracks: the lists stay short and scroll, the chosen
            // track first in view, and the menu closes once something is picked.
            egui::popup_above_or_below_widget(ui, id, &response, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_width(280.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                // Just opened: bring the chosen tracks into view once.
                let fresh = ui.memory_mut(|m| {
                    let fresh = m.data.get_temp::<bool>(id.with("fresh")).unwrap_or(false);
                    m.data.insert_temp(id.with("fresh"), false);
                    fresh
                });
                let row = |ui: &mut Ui, on: bool, words: &str| -> bool {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.1);
                    ui.painter().rect_filled(rect, radius::XS, if on { color::AMBER.gamma_multiply(0.16) } else { color::WHITE_08.gamma_multiply(hover) });
                    let tone = if on { color::AMBER } else { color::TEXT_2.lerp_to_gamma(color::WOOL, hover) };
                    if on {
                        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(14.0)), Icon::Check, color::AMBER);
                    }
                    let words = common::elided(ui.painter(), words, theme::medium(14.5), tone, rect.width() - 44.0);
                    ui.painter().galley(pos2(rect.left() + 32.0, rect.center().y - words.size().y / 2.0), words, tone);
                    if on && fresh {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    response.clicked()
                };
                ui.horizontal(|ui| {
                    common::label(ui, "Subtitles", theme::semibold(15.0), color::WOOL);
                    common::label(ui, "only for you", theme::body(text::SMALL), color::TEXT_3);
                });
                egui::ScrollArea::vertical().id_salt("menu-subs").max_height(232.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if row(ui, subs.iter().all(|t| !t.2), "Off") {
                        pick_sub = Some(None);
                    }
                    for (track, label, on) in &subs {
                        if row(ui, *on, label) {
                            pick_sub = Some(Some(*track));
                        }
                    }
                });
                if common::button(ui, "Add a subtitle file for everyone…", Some(Icon::Plus), common::Look::Plain, true).clicked() {
                    add_sub = true;
                }
                if audio.len() > 1 {
                    ui.add_space(4.0);
                    let line = ui.available_rect_before_wrap();
                    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, color::LINE));
                    ui.add_space(6.0);
                    common::label(ui, "Sound", theme::semibold(15.0), color::WOOL);
                    egui::ScrollArea::vertical().id_salt("menu-sound").max_height(112.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (track, label, on) in &audio {
                            if row(ui, *on, label) {
                                pick_audio = Some(*track);
                            }
                        }
                    });
                }
                if pick_sub.is_some() || pick_audio.is_some() || add_sub {
                    ui.memory_mut(|m| m.close_popup());
                }
            });
            if let Some(choice) = pick_sub {
                p.select_subtitle(choice);
            }
            if let Some(track) = pick_audio {
                p.select_audio(track);
            }
        }

        // The reaction tray stays open so you can keep sending, until a press anywhere else.
        let tray_t = self.motion.toggle(&ctx, Id::new("tray"), self.tray_open && in_room, timing::PANEL);
        let mut reacted = None;
        let mut pin = None;
        if tray_t > 0.0 && react_rect.is_positive() {
            let tray_size = vec2(58.0 * 6.0 + 6.0 * 5.0 + 24.0, 58.0 * 2.0 + 6.0 + 24.0);
            let left = (react_rect.center().x - tray_size.x / 2.0).clamp(rect.left() + EDGE, rect.right() - EDGE - tray_size.x);
            let slide = if self.motion.reduced { 0.0 } else { (1.0 - tray_t) * 8.0 };
            let tray = Rect::from_min_size(pos2(left, dock.top() - 12.0 - tray_size.y + slide), tray_size);
            let a = tray_t * alpha;
            let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
            if self.tray_open && pressed.is_some_and(|at| !tray.contains(at) && !react_rect.contains(at)) {
                self.tray_open = false;
            }
            let me = self.my_identity();
            glass::paint_with_alpha(&painter, tray, radius::XL, GlassKind::Text, backdrop, a);
            for (i, sticker) in self.tray_stickers().iter().enumerate() {
                let cell = Rect::from_min_size(tray.min + vec2(12.0 + (i % 6) as f32 * 64.0, 12.0 + (i / 6) as f32 * 64.0), Vec2::splat(58.0));
                let response = ui.interact(cell, Id::new(("tray", i)), Sense::click());
                let hover = ctx.animate_bool_with_time(response.id.with("h"), response.hovered(), 0.1);
                let press = ctx.animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.06);
                if hover > 0.0 {
                    painter.rect_filled(cell, radius::M, color::WHITE_08.gamma_multiply(hover * a));
                }
                let face = cell.shrink(3.0 + press * 4.0 - hover * 2.0);
                let name = match sticker {
                    Sticker::Character(reaction) => {
                        avatars.paint(&painter, face, me.character, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(a));
                        reaction.label()
                    }
                    Sticker::Emoji(key) => {
                        self.emoji.paint(&painter, face.shrink(4.0), key, a);
                        "Send"
                    }
                };
                theme::focus_ring(&painter, cell, radius::M, &response);
                // Hold a reaction to pin it to this second of the film: a ring fills, then it lands on the bar.
                let down = response.is_pointer_button_down_on();
                let held = match &mut self.tray_hold {
                    Some((which, since, done)) if *which == i && down => {
                        let t = since.elapsed().as_secs_f32() / 0.6;
                        if t >= 1.0 && !*done {
                            *done = true;
                            pin = Some(sticker.clone());
                        }
                        ctx.request_repaint();
                        t
                    }
                    _ if down => {
                        self.tray_hold = Some((i, Instant::now(), false));
                        0.0
                    }
                    _ => 0.0,
                };
                if held > 0.2 {
                    let t = ((held - 0.2) / 0.8).clamp(0.0, 1.0);
                    let points: Vec<egui::Pos2> = (0..=40).map(|k| cell.center() + 31.0 * Vec2::angled(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * t * k as f32 / 40.0)).collect();
                    painter.add(egui::Shape::line(points, Stroke::new(3.0_f32, color::AMBER.gamma_multiply(a))));
                }
                let pinned_here = matches!(self.tray_hold, Some((which, _, true)) if which == i);
                let key = if i < 6 { format!("{}", i + 1) } else { format!("Shift {}", i - 5) };
                if response.on_hover_text(format!("{name} ({key}). Hold to pin it to this second of the film.")).clicked() && !pinned_here {
                    reacted = Some(sticker.clone());
                }
                if !down && matches!(self.tray_hold, Some((which, _, _)) if which == i) {
                    self.tray_hold = None;
                }
            }
        }
        self.avatars = avatars;
        if let Some(sticker) = pin {
            self.pin_moment(sticker);
        }

        if skip_intro {
            self.skip_intro();
        }
        if mark_intro {
            self.mark_intro();
        }
        if toggle_tray {
            self.tray_open = !self.tray_open;
        }
        if toggle_chat {
            self.toggle_chat();
        }
        if send_from_dock {
            self.send_message();
        }
        if add_sub {
            self.subtitle_dialog();
        }
        if let Some(sticker) = reacted {
            self.react(sticker);
        }
        if let Some(on) = cover {
            self.set_cover(on);
        }
        if let Some(act) = act {
            self.act(act);
        }
        dock
    }

    /// The chat box in the dock. It shares what you are writing with the chat panel's
    /// box, so you can start in one and finish in the other. True when Enter sends it.
    fn dock_chat_box(&mut self, ui: &mut Ui, width: f32, avatars: &mut crate::ld::avatar::AvatarKit) -> bool {
        let me = self.my_identity();
        let (rect, _) = ui.allocate_exact_size(vec2(width, size::CONTROL), Sense::hover());
        let id = Id::new("dock-chat");
        let focused = ui.memory(|m| m.has_focus(id));
        let lit = ui.ctx().animate_bool_with_time(id.with("lit"), focused, 0.12);
        ui.painter().rect_filled(rect, radius::M, color::WHITE_08);
        ui.painter().rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::WHITE_16.lerp_to_gamma(color::AMBER, lit)), StrokeKind::Inside);
        let mut kit = std::mem::take(&mut self.emoji);
        let font = theme::body(CHAT_TEXT);
        let mut pictures = |ui: &Ui, words: &str, _wrap: f32| emoji::layout_typing(ui, words, font.clone(), color::WOOL, CHAT_EMOJI).galley;
        let inner = rect.shrink2(vec2(14.0, 0.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
        let output = egui::TextEdit::singleline(&mut self.draft).id(id).frame(false).hint_text("Message the room…  (Enter)").font(font.clone()).desired_width(inner.width()).layouter(&mut pictures).show(&mut child);
        let laid = emoji::layout_typing(ui, &self.draft, font, color::WOOL, CHAT_EMOJI);
        emoji::paint_items(&laid, &ui.painter().with_clip_rect(output.text_clip_rect), output.galley_pos, &mut kit, avatars, &me, 1.0);
        self.emoji = kit;
        let input = output.response;
        if std::mem::take(&mut self.focus_dock) {
            input.request_focus();
        }
        let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        // Enter sends and keeps you writing; Enter on an empty box leaves it.
        let send = enter && !self.draft.trim().is_empty();
        if send {
            input.request_focus();
        }
        // Esc leaves the box and clears the screen for the film.
        if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.autohide.hide_now();
        }
        self.dock_typing = input.has_focus() || send;
        send
    }

    /// Reactions rising over the film: just the face or the emoji, in a random spot.
    fn paint_floats(&mut self, painter: &egui::Painter, lane: Rect, avatars: &mut crate::ld::avatar::AvatarKit) {
        let reduced = self.motion.reduced;
        let life = if reduced { 1.8 } else { 3.6 };
        self.floats.retain(|f| f.born.elapsed().as_secs_f32() < life);
        let side = 78.0;
        for f in &self.session.floats {
            let p = (f.born.elapsed().as_secs_f32() / life).clamp(0.0, 1.0);
            let alpha = if p < 0.05 { p / 0.05 } else if p > 0.7 { 1.0 - (p - 0.7) / 0.3 } else { 1.0 };
            let (rise, sway, scale) = if reduced {
                (0.0, 0.0, 1.0)
            } else {
                let height = lane.height().min(380.0) * (0.75 + 0.25 * f.x);
                (motion::ease_out_cubic(p) * height, ((p * 6.0 + f.sway).sin() * 14.0 + f.drift * 70.0) * p, 0.5 + 0.5 * motion::ease_out_back((p / 0.08).min(1.0)))
            };
            let centre = pos2(lane.left() + f.x * lane.width() + sway, lane.bottom() - rise - side / 2.0);
            let rect = Rect::from_center_size(centre, Vec2::splat(side * scale));
            match &f.sticker {
                Sticker::Character(reaction) => avatars.paint(painter, rect, f.character, *reaction, None, Source::Auto, Color32::WHITE.gamma_multiply(alpha)),
                Sticker::Emoji(key) => self.emoji.paint(painter, rect.shrink(5.0), key, alpha),
            }
            if !f.who.is_empty() {
                // Whose it is, as plain words with a soft shadow.
                let at = pos2(centre.x, rect.bottom() + 1.0);
                painter.text(at + vec2(0.0, 1.5), egui::Align2::CENTER_TOP, &f.who, theme::medium(text::SMALL), Color32::from_black_alpha((200.0 * alpha) as u8));
                painter.text(at, egui::Align2::CENTER_TOP, &f.who, theme::medium(text::SMALL), color::WOOL.gamma_multiply(alpha));
            }
        }
        if !self.floats.is_empty() {
            painter.ctx().request_repaint();
        }
    }

    /// Chat lines over the film while the panel is closed: top right, where the chat opens.
    fn overlay_chat(&mut self, ui: &Ui, painter: &egui::Painter, rect: Rect, top: f32, backdrop: Backdrop) {
        if self.chat_open || self.prefs.overlay_seconds == 0 {
            return;
        }
        let life = self.prefs.overlay_seconds as f32;
        let mut avatars = std::mem::take(&mut self.avatars);
        let mut kit = std::mem::take(&mut self.emoji);
        let right = rect.right() - EDGE;
        let mut y = top;
        // Oldest first: a new line appears under the ones already showing.
        let mut lines: Vec<&crate::Message> = self.messages.iter().rev().filter(|m| m.overlay && m.sent.elapsed().as_secs_f32() < life).take(3).collect();
        lines.reverse();
        for m in lines {
            let age = m.sent.elapsed().as_secs_f32();
            let arrive = (age / 0.24).clamp(0.0, 1.0);
            let a = ((life - age) / 0.5).clamp(0.0, 1.0) * arrive;
            let jumbo = emoji::only_emoji(&m.text);
            let name = painter.layout_no_wrap(crate::ld::bidi::visual(&m.who).into_owned(), theme::semibold(OVERLAY_TEXT), m.identity.badge.color().gamma_multiply(a));
            let wrap = ((rect.width() * 0.44).clamp(280.0, 640.0) - name.size().x - 80.0).max(120.0);
            let laid = emoji::layout(ui, &m.text, theme::body(OVERLAY_TEXT), color::WOOL.gamma_multiply(a), wrap, if jumbo { 52.0 } else { 32.0 });
            let height = laid.galley.size().y.max(name.size().y) + 22.0;
            let width = 56.0 + name.size().x + 10.0 + laid.galley.size().x + 20.0;
            let slide = if self.motion.reduced { 0.0 } else { (1.0 - motion::ease_out_cubic(arrive)) * 28.0 };
            let pill = Rect::from_min_size(pos2(right - width + slide, y), vec2(width, height));
            glass::paint_with_alpha(painter, pill, CornerRadius::same((height / 2.0).min(26.0) as u8), GlassKind::Text, backdrop, a);
            avatars.paint(painter, Rect::from_center_size(pos2(pill.left() + 30.0, pill.top() + (height.min(52.0)) / 2.0), Vec2::splat(32.0)), m.identity.character, m.identity.face, None, Source::Drawn, Color32::WHITE.gamma_multiply(a));
            let first_row = laid.galley.rows.first().map_or(name.size().y, |r| r.rect.height());
            painter.galley(pos2(pill.left() + 56.0, pill.top() + 11.0 + (first_row - name.size().y).max(0.0) / 2.0), name.clone(), color::WOOL);
            emoji::paint(&laid, painter, pos2(pill.left() + 66.0 + name.size().x, pill.top() + 11.0), &mut kit, &mut avatars, &m.identity, a);
            y = pill.bottom() + 8.0;
        }
        self.avatars = avatars;
        self.emoji = kit;
    }

    /// The chat panel's inside: header, lines, emoji, message box.
    /// `in_player`: show the switch between beside and over the film.
    pub(crate) fn chat_contents(&mut self, ui: &mut Ui, panel: Rect, in_player: bool) {
        let mut avatars = std::mem::take(&mut self.avatars);
        let mut kit = std::mem::take(&mut self.emoji);
        let me = self.my_identity();
        let mut close = false;
        let mut switch_layout = false;
        let mut send = false;
        let mut typed: Option<String> = None;
        let mut toggle_panel = false;
        let watching = 1 + self.members.values().filter(|m| m.fresh()).count();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(panel.shrink(20.0)).layout(Layout::top_down(Align::Min)));
        ui.set_clip_rect(panel.intersect(ui.clip_rect()));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                common::label(ui, "Chat", theme::semibold(22.0), color::WOOL);
                let saved = if self.room.save_chat { "chat saved with the film" } else { "chat not saved" };
                common::label(ui, format!("{watching} watching, {saved}"), theme::body(14.0), color::TEXT_2);
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                close = common::icon_button(ui, Icon::Close, "Close chat (C)").clicked();
                if in_player {
                    let over = self.prefs.chat_over_film;
                    let tip = if over { "Put the chat beside the film" } else { "Float the chat over the film" };
                    if common::layout_button(ui, !over, tip).clicked() {
                        switch_layout = true;
                    }
                }
            });
        });
        ui.add_space(8.0);
        let line = ui.available_rect_before_wrap();
        ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, color::WHITE_16));
        ui.add_space(4.0);

        // One emoji or sticker, as a button that types it into the message.
        let mut piece = |ui: &mut Ui, what: &str, cell: f32, avatars: &mut crate::ld::avatar::AvatarKit, kit: &mut emoji::EmojiKit| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(cell), Sense::click());
            if !ui.is_rect_visible(rect) {
                return;
            }
            let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.1);
            let press = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.06);
            if hover > 0.0 {
                ui.painter().rect_filled(rect, radius::S, color::WHITE_08.gamma_multiply(hover));
            }
            let face = rect.shrink(2.0 + press * 3.0);
            let name = match emoji::find(what).into_iter().next().map(|f| f.2) {
                Some(emoji::Item::Sticker(reaction)) => {
                    avatars.paint(ui.painter(), face, me.character, reaction, None, Source::Auto, Color32::WHITE);
                    reaction.label()
                }
                Some(emoji::Item::Emoji(key)) => {
                    kit.paint(ui.painter(), face.shrink(cell * 0.07), &key, 1.0);
                    ""
                }
                None => "",
            };
            theme::focus_ring(ui.painter(), rect, radius::S, &response);
            let response = if name.is_empty() { response } else { response.on_hover_text(name) };
            if response.clicked() {
                typed = Some(what.to_owned());
            }
        };

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            // Message box.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (face, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                avatars.paint_identity(ui.painter(), face, &me);
                let width = ui.available_width() - 2.0 * 52.0;
                let font = theme::body(CHAT_TEXT);
                let mut pictures = |ui: &Ui, words: &str, _wrap: f32| emoji::layout_typing(ui, words, font.clone(), color::WOOL, CHAT_EMOJI).galley;
                let output = egui::TextEdit::singleline(&mut self.draft).id(Id::new("chat-input")).hint_text("Say something…").font(font.clone()).margin(vec2(14.0, 11.0)).desired_width(width - 28.0).layouter(&mut pictures).show(ui);
                // The emoji in the box are pictures too.
                let laid = emoji::layout_typing(ui, &self.draft, font.clone(), color::WOOL, CHAT_EMOJI);
                emoji::paint_items(&laid, &ui.painter().with_clip_rect(output.text_clip_rect), output.galley_pos, &mut kit, &mut avatars, &me, 1.0);
                let input = output.response;
                if std::mem::take(&mut self.focus_chat) {
                    input.request_focus();
                }
                if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    send = true;
                    input.request_focus();
                }
                toggle_panel = common::toggle_icon_button(ui, Icon::React, self.emoji_panel, if self.emoji_panel { "Close the emoji" } else { "All emoji" }).clicked();
                send |= common::icon_button(ui, Icon::Send, "Send (Enter)").clicked();
            });
            ui.add_space(2.0);
            // The emoji stay out of the way until the smiley next to the box is pressed, and each
            // one keeps its place: nothing moves to the front for having been used.
            if self.emoji_panel {
                ui.add_space(10.0);
                let list: Vec<String> = match self.emoji_tab {
                    0 => Reaction::ALL.iter().map(|r| emoji::sticker_char(*r).to_string()).collect(),
                    1 | 2 => emoji_sets::FACES.iter().map(|e| e.to_string()).collect(),
                    3 => emoji_sets::HEARTS.iter().map(|e| e.to_string()).collect(),
                    4 => emoji_sets::HANDS.iter().map(|e| e.to_string()).collect(),
                    _ => emoji_sets::FILM.iter().map(|e| e.to_string()).collect(),
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (i, name) in ["Mine", "", "Faces", "Hearts", "Hands", "Film"].iter().enumerate() {
                        if name.is_empty() {
                            continue;
                        }
                        let on = self.emoji_tab == i || (i == 2 && self.emoji_tab == 1);
                        let words = ui.painter().layout_no_wrap((*name).to_owned(), theme::medium(14.0), if on { color::INK } else { color::TEXT_2 });
                        let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 14.0, 30.0), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, *name));
                        if on {
                            ui.painter().rect_filled(rect, radius::XS, color::WOOL);
                        } else if response.hovered() {
                            ui.painter().rect_filled(rect, radius::XS, color::WHITE_08);
                        }
                        ui.painter().galley(rect.center() - words.size() / 2.0, words, color::WOOL);
                        theme::focus_ring(ui.painter(), rect, radius::XS, &response);
                        if response.clicked() {
                            self.emoji_tab = i;
                        }
                    }
                });
                ui.add_space(8.0);
                let (cell, per_row) = if self.emoji_tab == 0 { (50.0, 6) } else { (50.0, 6) };
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 184.0), Layout::top_down(Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt(("emoji-grid", self.emoji_tab)).auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        if list.is_empty() {
                            common::label(ui, "Emoji you use show up here.", theme::body(14.0), color::TEXT_3);
                        }
                        for row in list.chunks(per_row) {
                            ui.horizontal(|ui| {
                                for what in row {
                                    piece(ui, what, cell, &mut avatars, &mut kit);
                                }
                            });
                        }
                    });
                });
                ui.add_space(2.0);
                let line = ui.available_rect_before_wrap();
                ui.painter().hline(line.x_range(), line.bottom(), Stroke::new(1.0_f32, color::WHITE_16));
                ui.add_space(4.0);
                // A press outside the emoji and the message box puts them away again.
                let whole = Rect::from_min_max(pos2(panel.left(), ui.min_rect().top()), panel.max);
                let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
                if pressed.is_some_and(|at| !whole.contains(at)) {
                    self.emoji_panel = false;
                }
            }

            // The lines, newest at the bottom.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("chat-lines").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if self.messages.is_empty() {
                        ui.add_space(12.0);
                        common::label(ui, "No messages yet.", theme::body(15.0), color::TEXT_3);
                    }
                    let had_earlier = self.messages.first().is_some_and(|first| first.earlier);
                    let mut shown_tonight = false;
                    for m in &self.messages {
                        if !m.earlier && !shown_tonight && had_earlier {
                            ui.add_space(6.0);
                            ui.vertical_centered(|ui| common::label(ui, "Tonight", theme::medium(text::SMALL), color::TEXT_3));
                        }
                        shown_tonight |= !m.earlier;
                        ui.add_space(10.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (face, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                            avatars.paint(ui.painter(), face, m.identity.character, m.identity.face, None, Source::Drawn, Color32::WHITE);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    common::label(ui, m.who.as_str(), theme::medium(15.0), m.identity.badge.color());
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        // Before the film starts, the film's clock says nothing: show the time of day instead.
                                        let when = if m.movie_time < 1.0 { m.local_time.clone() } else { clock(m.movie_time) };
                                        common::label(ui, when, theme::mono(text::SMALL), color::TEXT_3).on_hover_text(format!("Sent at {} your time, {} into the film", m.local_time, clock(m.movie_time)));
                                    });
                                });
                                // A line that is only emoji is shown large, so the faces can be read.
                                let side = if emoji::only_emoji(&m.text) { 64.0 } else { CHAT_EMOJI };
                                emoji::label(ui, &m.text, theme::body(CHAT_TEXT), color::WOOL, side, &mut kit, &mut avatars, &m.identity);
                            });
                        });
                    }
                    ui.add_space(6.0);
                });
            });
        });
        self.avatars = avatars;
        self.emoji = kit;

        if close {
            self.chat_open = false;
        }
        if switch_layout {
            self.prefs.chat_over_film = !self.prefs.chat_over_film;
            self.save_prefs();
        }
        if toggle_panel {
            self.emoji_panel = !self.emoji_panel;
            if self.emoji_panel {
                // Open on what this person uses: their character, or the emoji.
                self.emoji_tab = if self.prefs.emoji_noto { 2 } else { 0 };
            }
        }
        if let Some(what) = typed {
            self.type_in_chat(&what);
        }
        if send {
            self.send_message();
        }
    }
}

/// "Sync": the teal pill next to play. Whoever is ahead waits; nobody is sped up.
fn sync_pill(ui: &mut Ui, avatars: &mut crate::ld::avatar::AvatarKit, size: Vec2, enabled: bool, presser: Option<Presser<'_>>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, "Sync everyone now"));
    let a = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(rect, radius::M, color::TEAL.gamma_multiply(0.24 * a));
    painter.rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::TEAL.gamma_multiply(0.9 * a)), StrokeKind::Inside);
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && enabled, 0.12);
    if hover > 0.0 {
        painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
    }
    let press = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.06);
    if press > 0.0 {
        painter.rect_filled(rect, radius::M, color::TEAL.gamma_multiply(0.25 * press));
    }
    let icon = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(size::ICON));
    let face = presser.as_ref().map_or(0.0, |p| p.alpha.min(1.0));
    icons::paint(painter, icon, Icon::Sync, color::WOOL.gamma_multiply(a * (1.0 - face)));
    if let Some(p) = &presser {
        avatars.paint(painter, icon.expand(6.0), p.identity.character, p.identity.face, Some(p.identity.badge), Source::Auto, Color32::WHITE.gamma_multiply(face));
    }
    painter.text(pos2(rect.left() + 42.0, rect.center().y), egui::Align2::LEFT_CENTER, "Sync", theme::medium(text::BUTTON), color::WOOL.gamma_multiply(a));
    theme::focus_ring(painter, rect, radius::M, &response);
    let tip = match &presser {
        Some(p) => format!("Sync everyone (S). {} pressed this", p.name),
        None => "Sync everyone (S). Whoever is ahead waits for the others; nobody is sped up or slowed down.".to_string(),
    };
    response.on_hover_text(tip)
}

/// Your own volume: a short wool rail next to the sound button. True when it was moved.
fn volume_rail(ui: &mut Ui, volume: &mut f64, muted: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(84.0, 28.0), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, *volume, "Your volume"));
    let (x0, x1, cy) = (rect.left() + 4.0, rect.right() - 4.0, rect.center().y);
    let mut moved = false;
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked()) {
        *volume = f64::from(((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0)) * 100.0;
        moved = true;
    }
    if response.has_focus() {
        let step = ui.input(|i| f64::from(i.key_pressed(egui::Key::ArrowRight) as i8 - i.key_pressed(egui::Key::ArrowLeft) as i8)) * 5.0;
        if step != 0.0 {
            *volume = (*volume + step).clamp(0.0, 100.0);
            moved = true;
        }
    }
    let level = x0 + (*volume as f32 / 100.0).clamp(0.0, 1.0) * (x1 - x0);
    let painter = ui.painter();
    painter.rect_filled(Rect::from_min_max(pos2(x0, cy - 2.0), pos2(x1, cy + 2.0)), 2.0, color::WHITE_16);
    painter.rect_filled(Rect::from_min_max(pos2(x0, cy - 2.0), pos2(level, cy + 2.0)), 2.0, if muted { color::TEXT_3 } else { color::WOOL });
    let grow = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() || response.dragged(), 0.12);
    painter.circle_filled(pos2(level, cy), 4.0 + grow * 2.0, color::WOOL);
    theme::focus_ring(painter, rect, radius::XS, &response);
    response.on_hover_text(format!("Your volume · {:.0}%", *volume));
    moved
}
