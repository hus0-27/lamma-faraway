//! The buttons over the film and its timeline, upright and sideways.

use crate::app::{App, Ask};
use crate::lobby::tap;
use crate::room::Over;
use crate::watch::{Turn, state_font, write};
use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::net::Sticker;
use lamma_core::session::{Act, Stage};
use lamma_design::avatar::Source;
use lamma_design::glass::{self, Backdrop, GlassKind};
use lamma_design::icons::{self, Icon};
use lamma_design::identity::Identity;
use lamma_design::mobile::layout;
use lamma_design::mobile::tokens::{PLAY, PLAY_SIDEWAYS, TOUCH, text};
use lamma_design::motion::{ease_out_back, ease_out_cubic};
use lamma_design::tokens::{color, radius};
use lamma_design::who_pressed::Slot;
use lamma_design::{bidi, theme};
use std::time::Duration;

/// 29:44, or 1:29:44 for a film of an hour or more.
pub fn clock(seconds: f64, long: bool) -> String {
    let s = seconds.max(0.0) as u64;
    if long || s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// What the intro button offers.
#[derive(Clone, Copy, PartialEq)]
enum Intro {
    /// No opening known for this show: mark where it starts.
    Mark,
    /// Marking: it started this long ago.
    Ending(f64),
    Skip,
}

impl Intro {
    fn look(self) -> (Icon, String, bool) {
        match self {
            Intro::Mark => (Icon::Plus, "Mark intro".into(), false),
            Intro::Ending(since) => (Icon::Check, format!("Intro ends here · {}", clock(since, false)), true),
            Intro::Skip => (Icon::SkipIntro, "Skip intro".into(), true),
        }
    }
}

/// The faces over the timeline: with us, and somewhere else in the film.
const FACE_HERE: f32 = 24.0;
const FACE_APART: f32 = 19.0;
/// How high the faces reach over the line; what stands above it keeps clear of them.
pub const FACES_H: f32 = 39.0;

/// The middle of a face that floats just over the dot, above the line.
fn floating(side: f32) -> f32 {
    side / 2.0 + 11.5
}

/// Which faces lie on each other, from where each is along the bar (most recently active first):
/// (where the pile is, whose). The one at `here`, when anyone is, comes first.
fn pile_up(here: f32, at: &[f32]) -> Vec<(f32, Vec<usize>)> {
    let mut piles: Vec<(f32, Vec<usize>)> = vec![(here, Vec::new())];
    for (i, x) in at.iter().enumerate() {
        // Closer than this they would cover each other.
        let near = piles.iter().position(|(px, _)| (px - x).abs() < if *px == here { FACE_HERE } else { FACE_APART });
        match near {
            Some(k) => piles[k].1.push(i),
            None => piles.push((*x, vec![i])),
        }
    }
    piles.retain(|(_, who)| !who.is_empty());
    piles
}

impl App {
    /// The face of a friend who just pressed the control at `rect`, popping in over it.
    pub fn presser(&mut self, ui: &Ui, slot: Slot, rect: Rect, alpha: f32) -> f32 {
        let Some((press, a)) = self.session.who.showing(slot) else { return 0.0 };
        let Some(who) = press.identity else { return 0.0 };
        let pop = if self.motion.reduced { 1.0 } else { ease_out_back((press.at.elapsed().as_secs_f32() / 0.22).min(1.0)) };
        let r = Rect::from_center_size(rect.center(), rect.size() * (0.6 + 0.4 * pop));
        self.avatars.paint(ui.painter(), r, who.character, who.face, Some(who.badge), Source::Auto, Color32::WHITE.gamma_multiply(a * alpha));
        a
    }

    /// One control: frosted glass, or filled (with nothing, on a surface that is already there).
    /// True when it was tapped.
    #[allow(clippy::too_many_arguments)]
    fn control(&mut self, ui: &mut Ui, rect: Rect, corner: CornerRadius, icon: Icon, label: &str, fill: Option<Color32>, slot: Option<Slot>, backdrop: Backdrop, alpha: f32) -> bool {
        let hit = Rect::from_center_size(rect.center(), rect.size().max(Vec2::splat(TOUCH)));
        let live = alpha > 0.5;
        let resp = ui.interact(hit, ui.id().with(("control", label)), if live { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, live, label));
        if live {
            self.watch.hands.push(hit);
        }
        if alpha <= 0.0 {
            return false;
        }
        let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
        let r = rect.shrink(press * 1.5);
        let p = ui.painter();
        match fill {
            Some(c) => drop(p.rect_filled(r, corner, c.gamma_multiply(alpha))),
            None => glass::paint_with_alpha(p, r, corner, GlassKind::Control, backdrop, alpha),
        }
        if press > 0.0 {
            p.rect_filled(r, corner, Color32::from_black_alpha((30.0 * press * alpha) as u8));
        }
        let covered = match slot {
            Some(slot) => self.presser(ui, slot, Rect::from_center_size(r.center(), Vec2::splat(r.width().min(r.height()) * 0.64)), alpha),
            None => 0.0,
        };
        // Ink goes on the bright fills only.
        let tone = if fill.is_some_and(|c| c != color::SMOKE && c != Color32::TRANSPARENT) { color::INK } else { color::WOOL };
        let side = if rect.width() >= PLAY_SIDEWAYS { 28.0 } else { 22.0 };
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(side)), icon, tone.gamma_multiply(alpha * (1.0 - covered)));
        theme::focus_ring(ui.painter(), r, corner, &resp);
        resp.clicked()
    }

    /// A round [`App::control`].
    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, ui: &mut Ui, rect: Rect, icon: Icon, label: &str, fill: Option<Color32>, slot: Option<Slot>, backdrop: Backdrop, alpha: f32) -> bool {
        self.control(ui, rect, radius::PILL, icon, label, fill, slot, backdrop, alpha)
    }

    /// A pill with an icon and words, its left (or right) end at `at`. Returns where it is and
    /// whether it was tapped. `lit` gives it an amber edge.
    #[allow(clippy::too_many_arguments)]
    pub fn glass_pill(&mut self, ui: &mut Ui, at: Pos2, from_right: bool, tall: f32, icon: Icon, words: &str, backdrop: Backdrop, alpha: f32, lit: bool) -> (Rect, bool) {
        let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::semibold(text::SMALL), color::WOOL);
        let size = vec2(galley.size().x + 52.0, tall);
        // As tall as the dock's buttons, it has their corners, too.
        let corner = if tall >= TOUCH { radius::M } else { radius::PILL };
        let rect = Rect::from_min_size(pos2(if from_right { at.x - size.x } else { at.x }, at.y - size.y / 2.0), size);
        let hit = Rect::from_center_size(rect.center(), rect.size().max(Vec2::splat(TOUCH)));
        // The words change while an intro is marked; the button stays the same one.
        let resp = ui.interact(hit, ui.id().with(("pill", icon)), if alpha > 0.5 { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, words));
        if alpha > 0.5 {
            self.watch.hands.push(hit);
        }
        let p = ui.painter();
        let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
        let r = rect.shrink(1.5 * press);
        glass::paint_with_alpha(p, r, corner, GlassKind::Text, backdrop, alpha);
        if lit {
            p.rect_stroke(r, corner, Stroke::new(1.0_f32, color::AMBER.gamma_multiply(0.7 * alpha)), StrokeKind::Inside);
        }
        let tone = if lit { color::AMBER } else { color::WOOL };
        icons::paint(p, Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), Vec2::splat(16.0)), icon, tone.gamma_multiply(alpha));
        p.galley(pos2(r.left() + 36.0, r.center().y - galley.size().y / 2.0), galley, color::WOOL.gamma_multiply(alpha));
        theme::focus_ring(p, r, corner, &resp);
        (rect, resp.clicked())
    }

    /// Covers the picture for everyone, or shows it again. Only the room's owner gets it.
    fn cover_button(&mut self, ui: &mut Ui, at: Rect, corner: CornerRadius, backdrop: Backdrop, alpha: f32) {
        let on = self.session.covered.is_some();
        // While it is covered the way back never hides.
        let alpha = if on { 1.0 } else { alpha };
        if self.control(ui, at, corner, Icon::Cover, if on { "Show the film again" } else { "Cover the picture for everyone" }, on.then_some(color::ROSE), None, backdrop, alpha) {
            self.session.set_cover(!on);
        }
    }

    fn intro_offer(&self) -> Option<Intro> {
        let s = &self.session;
        s.episode.as_ref()?;
        if s.stage != Stage::Watching {
            return None;
        }
        let (at, long) = (s.my_position()?, s.my_duration());
        if let Some(start) = s.intro_mark {
            return Some(Intro::Ending(at - start));
        }
        match s.intro() {
            Some(intro) => (!s.intro_skipped && intro.skip_from(at, long).is_some()).then_some(Intro::Skip),
            // Offered during the first part of an episode.
            None => (at < if long > 0.0 { (long * 0.5).min(600.0) } else { 600.0 }).then_some(Intro::Mark),
        }
    }

    fn intro_button(&mut self, ui: &mut Ui, at: Pos2, from_right: bool, backdrop: Backdrop, alpha: f32) {
        // While the film is being searched, the time under the finger is there.
        let Some(offer) = self.intro_offer().filter(|_| self.watch.seeking.is_none()) else { return };
        let (icon, words, lit) = offer.look();
        // Halfway through marking, the button must not hide from the one who needs it.
        let alpha = if matches!(offer, Intro::Ending(_)) { 1.0 } else { alpha };
        if alpha > 0.0 && self.glass_pill(ui, at, from_right, if from_right { 36.0 } else { TOUCH }, icon, &words, backdrop, alpha, lit).1 {
            if offer == Intro::Skip { self.session.skip_intro() } else { self.session.mark_intro() }
        }
    }

    /// Play, or ten seconds either way.
    fn moves(&mut self, ui: &mut Ui, back: Rect, play: Rect, ahead: Rect, corner: CornerRadius, backdrop: Backdrop) {
        let a = self.watch.alpha;
        let paused = self.session.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let at = self.session.my_position();
        let accent = self.session.accent();
        let big = if corner == radius::PILL { radius::PILL } else { radius::L };
        if self.control(ui, play, big, if paused { Icon::Play } else { Icon::Pause }, "Play or pause", Some(accent), Some(Slot::PlayPause), backdrop, a) {
            self.session.act(Act::TogglePause);
            self.session.autohide.wake();
        }
        let mut go = None;
        if self.control(ui, back, corner, Icon::Back10, "Back 10 seconds", None, Some(Slot::Back10), backdrop, a) {
            go = Some(-10.0);
        }
        if self.control(ui, ahead, corner, Icon::Forward10, "Ahead 10 seconds", None, Some(Slot::Forward10), backdrop, a) {
            go = Some(10.0);
        }
        if let (Some(by), Some(at)) = (go, at) {
            self.session.act(Act::Seek(at + by));
            self.session.autohide.wake();
        }
    }

    pub fn upright_controls(&mut self, ui: &mut Ui, l: &layout::Upright, backdrop: Backdrop) {
        let a = self.watch.alpha;
        let c = &l.film_controls;
        debug_assert_eq!(c.play.width(), PLAY);
        let corner = |at: Pos2| Rect::from_center_size(at, Vec2::splat(38.0));
        if self.session.is_owner() {
            self.cover_button(ui, corner(l.film.left_top() + vec2(30.0, 30.0)), radius::PILL, backdrop, a);
        }
        if a > 0.0 {
            self.moves(ui, c.back10, c.play, c.forward10, radius::PILL, backdrop);
            if self.control(ui, corner(l.film.right_top() + vec2(-30.0, 30.0)), radius::PILL, Icon::Subtitles, "Subtitles and sound", None, Some(Slot::Subtitles), backdrop, a) {
                self.open_over(Over::Tracks);
            }
            let row = Rect::from_min_max(c.seek_row.min, pos2(c.fullscreen.left() - 10.0, c.seek_row.bottom()));
            self.seek_bar(ui, row, a);
            if self.control(ui, c.fullscreen, radius::PILL, Icon::Fullscreen, "Full screen", Some(Color32::TRANSPARENT), None, backdrop, a) {
                self.asks.push(Ask::Turn(Turn::Sideways));
            }
        }
        self.intro_button(ui, pos2(c.skip_intro.right(), c.seek_row.center().y - FACES_H - 18.0), true, backdrop, a);
    }

    /// `right`: how far the controls may reach (the open chat takes the rest).
    pub fn sideways_controls(&mut self, ui: &mut Ui, l: &layout::Sideways, right: f32, backdrop: Backdrop) {
        let a = self.watch.alpha;
        let m = radius::M;
        let y = l.dock.center().y;
        let next = |x: &mut f32| {
            let r = Rect::from_min_size(pos2(*x, y - TOUCH / 2.0), Vec2::splat(TOUCH));
            *x = r.right() + 10.0;
            r
        };
        let play = Rect::from_min_size(pos2(l.dock.left(), y - PLAY_SIDEWAYS / 2.0), Vec2::splat(PLAY_SIDEWAYS));
        let mut x = play.right() + 10.0;
        let (back, ahead) = (next(&mut x), next(&mut x));
        if self.session.is_owner() {
            self.cover_button(ui, next(&mut x), m, backdrop, a);
        }
        self.intro_button(ui, pos2(x, y), false, backdrop, a);
        if a <= 0.0 {
            return;
        }
        self.moves(ui, back, play, ahead, m, backdrop);
        self.seek_bar(ui, l.seek_row.with_max_x(right), a);

        let bar = l.top_bar;
        let out = Rect::from_min_size(bar.min, Vec2::splat(bar.height()));
        if tap(ui, out, "room-menu", "This room") {
            self.open_over(Over::Menu);
        }
        self.watch.hands.push(out);
        glass::paint_with_alpha(ui.painter(), out, radius::PILL, GlassKind::Control, backdrop, a);
        let c = out.center();
        ui.painter().line(vec![c + vec2(3.0, -7.0), c + vec2(-4.0, 0.0), c + vec2(3.0, 7.0)], Stroke::new(2.0_f32, color::WOOL.gamma_multiply(a)));
        let pill_w = 330.0;
        let words_end = if self.watch.chat { right } else { bar.right() - pill_w - 12.0 };
        let x = bar.left() + bar.height() + 12.0;
        let p = ui.painter().clone();
        let episode = self.session.episode_numbers().map(|(s, e)| {
            let name = self.session.show.as_ref().map(|s| s.line()).and_then(|l| l.splitn(3, " · ").nth(2).map(str::to_string));
            format!("S{s} · E{e}{}", name.map_or(String::new(), |n| format!(" · {n}")))
        });
        if let Some(title) = self.film_title() {
            let up = if episode.is_some() { 20.0 } else { 11.0 };
            write(&p, pos2(x, bar.center().y - up), &title, theme::semibold(text::BODY), color::WOOL.gamma_multiply(a), words_end - x);
        }
        if let Some(episode) = episode {
            write(&p, pos2(x, bar.center().y + 2.0), &episode, theme::body(12.5), color::TEXT_2.gamma_multiply(a), words_end - x);
        }
        if self.watch.chat {
            return;
        }

        // The right side of the dock, from the edge inwards.
        let mut x = right;
        let mut prev = || {
            let r = Rect::from_min_size(pos2(x - TOUCH, y - TOUCH / 2.0), Vec2::splat(TOUCH));
            x = r.left() - 10.0;
            r
        };
        let (exit, chat, react, tracks, lock) = (prev(), prev(), prev(), prev(), l.lock);
        if self.control(ui, exit, m, Icon::ExitFullscreen, "Leave full screen", None, None, backdrop, a) {
            self.asks.push(Ask::Turn(Turn::Upright));
        }
        if self.control(ui, chat, m, Icon::Chat, "Chat", None, None, backdrop, a) {
            self.watch.chat = true;
            self.session.tray_open = false;
            self.session.autohide.hide_now();
        }
        if self.session.unread > 0 {
            let at = chat.right_top() + vec2(-3.0, 3.0);
            p.circle_filled(at, 9.0, color::WOOL.gamma_multiply(a));
            p.text(at, Align2::CENTER_CENTER, self.session.unread.min(99).to_string(), theme::mono_medium(11.0), color::INK.gamma_multiply(a));
        }
        let open = self.session.tray_open;
        if self.control(ui, react, m, Icon::React, "Reactions", open.then_some(color::ROSE), None, backdrop, a) {
            self.session.tray_open = !open;
        }
        if self.control(ui, tracks, m, Icon::Subtitles, "Subtitles and sound", None, Some(Slot::Subtitles), backdrop, a) {
            self.open_over(Over::Tracks);
        }
        if self.round(ui, lock, Icon::Lock, "Lock the controls", None, None, backdrop, a) {
            self.lock_film();
        }
        if self.session.tray_open {
            let size = vec2(348.0, 130.0);
            let left = (react.center().x - size.x / 2.0).min(right - size.x);
            let tray = Rect::from_min_size(pos2(left, l.seek_row.center().y - FACES_H - 5.0 - size.y), size);
            self.watch.hands.push(tray);
            self.tray(ui, tray, backdrop, a, None);
        }

        // Who is here, how close together, and Sync.
        let (state, tone) = self.room_state();
        let words = p.layout_no_wrap(bidi::visual(&state).into_owned(), state_font(tone), if tone == color::TEAL { color::TEXT_2 } else { tone }.gamma_multiply(a));
        let count = (self.session.members.len() + 1).min(4);
        let faces = 28.0 + 20.2 * (count - 1) as f32 + if self.session.members.len() + 1 > count { 26.0 } else { 0.0 };
        let width = 8.0 + faces + 12.0 + 12.0 + words.size().x + 12.0 + 84.0 + 4.0;
        let pill = Rect::from_min_max(pos2(bar.right() - width, bar.top()), bar.right_bottom());
        self.watch.hands.push(pill);
        glass::paint_with_alpha(&p, pill, radius::PILL, GlassKind::Text, backdrop, a);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(pill));
        inner.set_opacity(a);
        let end = self.room_faces(&inner, pos2(pill.left() + 8.0, pill.center().y - 14.0), 28.0, count) + 12.0;
        p.circle_filled(pos2(end + 3.0, pill.center().y), 3.0, tone.gamma_multiply(a));
        p.galley(pos2(end + 12.0, pill.center().y - words.size().y / 2.0), words, color::WOOL);
        self.sync_pill(&mut inner, Rect::from_min_max(pos2(pill.right() - 88.0, pill.top() + 4.0), pos2(pill.right() - 4.0, pill.bottom() - 4.0)));
    }

    /// The timeline: how far we are, where the film has arrived to, what is skipped, pinned
    /// moments above it and where people last stopped below it. `row` holds the times as well.
    fn seek_bar(&mut self, ui: &mut Ui, row: Rect, alpha: f32) {
        let ctx = ui.ctx().clone();
        let (at, long) = (self.session.my_position().unwrap_or(0.0), self.session.my_duration());
        #[cfg(test)]
        let (at, long) = self.pretend.unwrap_or((at, long));
        let hours = long >= 3600.0;
        let shown = self.watch.seeking.unwrap_or(at);
        let cy = row.center().y;
        let fade = |c: Color32| c.gamma_multiply(alpha);
        let p = ui.painter().clone();
        let end = p.layout_no_wrap(clock(long, hours), theme::mono(12.0), fade(color::WOOL));
        let w = end.size().x;
        p.text(pos2(row.left(), cy), Align2::LEFT_CENTER, clock(shown, hours), theme::mono(12.0), fade(color::WOOL));
        p.galley(pos2(row.right() - w, cy - end.size().y / 2.0), end, color::WOOL);
        let (x0, x1) = (row.left() + w + 12.0, row.right() - w - 12.0);
        // The faces belong to it: a finger that lands on them has the dot.
        let up = if self.session.members.is_empty() { 20.0 } else { FACES_H - 3.0 };
        let hit = Rect::from_min_max(pos2(x0 - 8.0, cy - up), pos2(x1 + 8.0, cy + 20.0));
        if alpha > 0.5 {
            self.watch.hands.push(hit);
        }
        let resp = ui.interact(hit, ui.id().with("timeline"), if long > 0.0 && alpha > 0.5 { Sense::click_and_drag() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::slider(true, shown, "Position in the film"));
        let x_of = |s: f64| x0 + (if long > 0.0 { (s / long).clamp(0.0, 1.0) } else { 0.0 }) as f32 * (x1 - x0);
        let under = resp.interact_pointer_pos().map(|at| f64::from(((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0)) * long);
        let mut go = None;
        // A finger that goes up through the timeline is on its way to the chat, not along the film.
        let path = ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos())).map_or(Vec2::ZERO, |(from, to)| to - from);
        let passing = path.y.abs() > 48.0 && path.x.abs() < path.y.abs() * 0.5;
        if passing && resp.dragged() {
            self.watch.seeking = None;
            if self.watch.sideways && path.y < 0.0 {
                self.watch.chat = true;
            }
        } else if resp.dragged() {
            self.watch.seeking = under.or(self.watch.seeking);
        } else if resp.drag_stopped() {
            go = self.watch.seeking.take();
        } else if resp.clicked() {
            go = under.map(|s| self.near_a_face(s, long / f64::from(x1 - x0)));
        } else if self.watch.seeking.is_some() {
            // Android took the touch away: nothing was chosen.
            self.watch.seeking = None;
        }

        let bar = |from: f32, to: f32, thick: f32| Rect::from_min_max(pos2(from, cy - thick / 2.0), pos2(to, cy + thick / 2.0));
        p.rect_filled(bar(x0, x1, 4.0), 2.0, fade(Color32::from_white_alpha(70)));
        for (who, part) in self.session.fetch_fills() {
            // A film on its way pours in, in the colour of whoever is getting it.
            let (tint, head) = (who.badge.color(), (x0 + (x1 - x0) * part.clamp(0.0, 1.0)).max(x0 + 4.0));
            p.rect_filled(bar(x0, head, 6.0), 3.0, fade(tint.gamma_multiply(0.55)));
            if !self.motion.reduced {
                let sheen = x0 + (ui.input(|i| i.time) as f32 * 90.0) % (head - x0 + 60.0) - 30.0;
                let band = bar((sheen - 24.0).max(x0), (sheen + 24.0).min(head), 6.0);
                if band.width() > 0.0 {
                    p.rect_filled(band, 3.0, fade(Color32::from_white_alpha(40)));
                }
            }
            p.circle_filled(pos2(head, cy), 6.0, fade(tint.gamma_multiply(0.25)));
            p.circle_filled(pos2(head, cy), 4.0, fade(tint));
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let thumb = x_of(shown);
        let accent = self.session.accent();
        p.rect_filled(bar(x0, thumb, 4.0), 2.0, fade(accent));
        if let (Some(list), true) = (&self.session.skips, long > 0.0) {
            for cut in list.chosen(&self.session.skip_filter) {
                let (a, b) = (x_of(cut.start.max(0.0)), x_of(cut.end.min(long)));
                p.rect_filled(bar(a, b.max(a + 2.0), 4.0), 1.0, fade(color::BAD));
            }
        }
        let face = |x: f32, y: f32, side: f32| Rect::from_center_size(pos2(x, y), Vec2::splat(side));
        if long > 0.0 {
            for place in &self.session.last_places {
                let r = face(x_of(place.at), cy + 12.0, 13.0);
                p.circle_filled(r.center(), 7.5, fade(Color32::from_rgb(14, 13, 18)));
                self.avatars.paint(&p, r, place.identity.character, place.identity.face, None, Source::Auto, fade(Color32::from_gray(225)));
            }
            for moment in &self.session.moments {
                let r = face(x_of(moment.at), cy - 7.0, 16.0);
                match &moment.sticker {
                    Sticker::Character(reaction) => self.avatars.paint(&p, r, moment.character, *reaction, None, Source::Auto, fade(Color32::WHITE)),
                    Sticker::Emoji(key) => self.watch.emoji.paint(&p, r, key, alpha),
                }
            }
        }
        // Friends float over the timeline where they are in the film, as on the desktop: whoever is
        // where we are in a pile over the dot, the one who last did something in front; whoever is
        // somewhere else in the film has a pile of their own there.
        let here = x_of(at);
        let riders: Vec<(f32, Identity, String)> = self.session.watching_lately().into_iter().filter_map(|id| {
            let m = self.session.members.get(&id)?;
            let x = m.position_now().filter(|_| long > 0.0).map_or(here, x_of);
            Some((x, self.session.identity_of(&id), id))
        }).collect();
        let piles = pile_up(here, &riders.iter().map(|r| r.0).collect::<Vec<_>>());
        let with_us = piles.first().is_some_and(|(x, _)| *x == here);
        for (x, who) in &piles {
            let ours = *x == here;
            let who: Vec<(&str, Identity)> = who.iter().map(|i| (riders[*i].2.as_str(), riders[*i].1)).collect();
            let side = if ours { FACE_HERE } else { FACE_APART };
            self.pile(ui, pos2(*x, cy - floating(side)), side, &who, ours.then_some(accent), alpha);
        }
        // The dot is always there for the finger.
        let held = ctx.animate_bool_with_time(resp.id.with("h"), resp.dragged(), 0.12);
        p.circle_filled(pos2(thumb, cy), 7.0 + 3.0 * held, fade(accent));
        if held > 0.0 {
            // Above the finger, which covers the thumb, and above the faces.
            let words = p.layout_no_wrap(clock(shown, hours), theme::mono_medium(text::SMALL), fade(color::WOOL).gamma_multiply(held));
            let half = words.size().x / 2.0 + 12.0;
            let bubble = Rect::from_center_size(pos2(thumb.clamp(row.left() + half, row.right() - half), cy - FACES_H - 15.0), vec2(half * 2.0, 30.0));
            p.rect_filled(bubble, radius::PILL, fade(color::NIGHT_2).gamma_multiply(held));
            p.galley(bubble.center() - words.size() / 2.0, words, color::WOOL);
        }
        // Whoever jumped has just come to the front of the pile, when there is one.
        if !with_us {
            self.presser(ui, Slot::SeekBar, face(thumb, cy - floating(FACE_HERE), FACE_HERE), alpha);
        }
        if let Some(to) = go {
            self.session.act(Act::Seek(to));
            self.session.autohide.wake();
        }
    }

    /// Faces on top of each other, the first in front in the middle of `at` and up to two more
    /// looking out behind it, on the left. One that comes to the front slides there. `ring`: the
    /// colour round the front one.
    fn pile(&mut self, ui: &Ui, at: Pos2, side: f32, who: &[(&str, Identity)], ring: Option<Color32>, alpha: f32) {
        const MOST: usize = 3;
        let (p, ctx) = (ui.painter(), ui.ctx());
        let ground = Color32::from_rgb(14, 13, 18).gamma_multiply(alpha);
        let more = who.len().saturating_sub(MOST);
        if more > 0 {
            let words = p.layout_no_wrap(format!("+{more}"), theme::mono_medium(11.0), color::WOOL.gamma_multiply(alpha));
            let x = at.x - (side * (0.5 + 0.56 * (MOST - 1) as f32) + 5.0 + words.size().x / 2.0);
            let tag = Rect::from_center_size(pos2(x, at.y), words.size() + vec2(8.0, 3.0));
            p.rect_filled(tag, radius::PILL, ground);
            p.galley(tag.center() - words.size() / 2.0, words, color::WOOL);
        }
        for (place, (id, face)) in who.iter().enumerate().take(MOST).rev() {
            let deep = ctx.animate_value_with_time(Id::new(("rider", *id)), place as f32, self.motion.fading(Duration::from_millis(240)).as_secs_f32());
            let r = Rect::from_center_size(at - vec2(deep * side * 0.56, 0.0), Vec2::splat(side * (1.0 - 0.09 * deep)));
            let edge = if place == 0 { ring.map_or(ground, |c| c.gamma_multiply(alpha)) } else { ground };
            p.circle_filled(r.center(), r.width() / 2.0 + 3.0, ground);
            p.circle_filled(r.center(), r.width() / 2.0 + 1.75, edge);
            let shade = (255.0 - 42.0 * deep) as u8;
            self.avatars.paint(p, r, face.character, face.face, Some(face.badge), Source::Auto, Color32::from_gray(shade).gamma_multiply(alpha));
        }
    }

    /// A tap close to a pinned moment, or to where someone stopped, means that spot: a pinned
    /// moment from a little before it, so it can be seen coming. `step` is seconds per point.
    fn near_a_face(&self, to: f64, step: f64) -> f64 {
        let spots = self.session.moments.iter().map(|m| (m.at, (m.at - 3.0).max(0.0))).chain(self.session.last_places.iter().map(|l| (l.at, l.at)));
        nearest(to, step * 10.0, spots)
    }

    /// Near the end of an episode: the next one. "Stay" puts it away here. Returns where it is.
    pub fn next_card(&mut self, ui: &mut Ui, rect: Rect, backdrop: Backdrop) -> Option<Rect> {
        let ctx = ui.ctx().clone();
        let (at, long) = (self.session.my_position().unwrap_or(0.0), self.session.my_duration());
        let lead = (long * 0.1).clamp(20.0, 120.0);
        let due = long > 0.0 && long - at <= lead && self.session.stage == Stage::Watching && self.session.next_file.as_ref().is_some_and(|(path, _)| self.watch.stay.as_ref() != Some(path));
        let t = self.motion.toggle(&ctx, Id::new("next-episode"), due, Duration::from_millis(320));
        let (path, next) = self.session.next_file.clone()?;
        if t <= 0.0 {
            return None;
        }
        let e = ease_out_cubic(t);
        let r = rect.translate(vec2(0.0, if self.motion.reduced { 0.0 } else { -14.0 * (1.0 - e) }));
        self.watch.hands.push(r);
        let p = ui.painter().clone();
        match backdrop {
            Backdrop::None => drop(p.rect_filled(r, radius::L, color::SMOKE.gamma_multiply(e))),
            _ => glass::paint_with_alpha(&p, r, radius::L, GlassKind::Text, backdrop, e),
        }
        let x = r.left() + 18.0;
        p.text(pos2(x, r.top() + 27.0), Align2::LEFT_CENTER, "Next episode", theme::body(13.0), color::TEXT_2.gamma_multiply(e));
        p.text(pos2(x, r.top() + 52.0), Align2::LEFT_CENTER, format!("S{} · E{}", next.season_or_one(), next.episode), theme::semibold(text::TITLE), color::WOOL.gamma_multiply(e));
        let play = Rect::from_center_size(pos2(r.right() - 14.0 - 48.0, r.center().y), vec2(96.0, 40.0));
        let stay = Rect::from_center_size(pos2(play.left() - 34.0, r.center().y), vec2(60.0, 40.0));
        p.rect_filled(play, radius::PILL, color::AMBER.gamma_multiply(e));
        p.text(play.center(), Align2::CENTER_CENTER, "Play now", theme::semibold(text::SMALL), color::INK.gamma_multiply(e));
        p.text(stay.center(), Align2::CENTER_CENTER, "Stay", theme::medium(text::SMALL), color::TEXT_2.gamma_multiply(e));
        if tap(ui, stay, "stay", "Stay in this episode") {
            self.watch.stay = Some(path);
        }
        if tap(ui, play, "play-next", "Play the next episode, for everyone") {
            self.session.next_episode();
        }
        Some(r)
    }
}

/// Of `spots` (where it shows, where it leads), the closest within `reach` of `to`.
fn nearest(to: f64, reach: f64, spots: impl Iterator<Item = (f64, f64)>) -> f64 {
    spots.filter(|(at, _)| (at - to).abs() <= reach).min_by(|a, b| (a.0 - to).abs().total_cmp(&(b.0 - to).abs())).map_or(to, |(_, leads)| leads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_have_hours_only_in_long_films() {
        assert_eq!(clock(1784.9, false), "29:44");
        assert_eq!(clock(1784.0, true), "0:29:44");
        assert_eq!(clock(5384.0, false), "1:29:44");
        assert_eq!(clock(-3.0, false), "00:00");
    }

    #[test]
    fn friends_at_the_same_place_share_a_pile() {
        // Two with us, one far ahead with another beside them; the most recently active leads.
        let piles = pile_up(100.0, &[104.0, 220.0, 96.0, 230.0]);
        assert_eq!(piles, [(100.0, vec![0, 2]), (220.0, vec![1, 3])]);
        assert_eq!(pile_up(100.0, &[200.0]), [(200.0, vec![0])], "nobody here: no pile over the dot");
        assert!(pile_up(100.0, &[]).is_empty());
    }

    #[test]
    fn a_tap_near_a_face_goes_to_it() {
        let spots = [(100.0, 97.0), (112.0, 112.0)];
        assert_eq!(nearest(104.0, 10.0, spots.into_iter()), 97.0);
        assert_eq!(nearest(110.0, 10.0, spots.into_iter()), 112.0);
        assert_eq!(nearest(150.0, 10.0, spots.into_iter()), 150.0);
    }
}
