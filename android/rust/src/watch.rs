//! The film. Upright it sits on top, with the room and its chat under it; sideways it fills the
//! screen and everything floats over it. `controls` has the buttons and the timeline, `react`
//! the reactions.

use crate::app::{App, Ask};
use crate::controls::FACES_H;
use crate::emoji::{self, EmojiKit};
use crate::home::{line, names};
use crate::lobby::{everyone, tap};
use crate::react::Hold;
use crate::room::Over;
use egui::{Align2, Color32, Id, Mesh, Pos2, Rect, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use lamma_core::session::{Act, Stage};
use lamma_design::avatar::Source;
use lamma_design::glass::{self, Backdrop, GlassBlur, GlassKind};
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::gestures::{Gesture, GestureReader, Side};
use lamma_design::mobile::insets::Insets;
use lamma_design::mobile::layout;
use lamma_design::mobile::tokens::{EDGE_TIGHT, TOUCH, text};
use lamma_design::mobile::widgets;
use lamma_design::motion::ease_out_cubic;
use lamma_design::tokens::{color, motion as timing, radius};
use lamma_design::who_pressed::Slot;
use lamma_design::{bidi, theme};
use std::time::{Duration, Instant};

/// Which way up the phone should be.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// However it is held.
    Free,
    Sideways,
    /// As it is now, whatever the hand does.
    Still,
    Upright,
}

#[derive(Default)]
pub struct Watch {
    /// The film blurred, for the frosted controls. Belongs to the drawing surface.
    pub blur: Option<GlassBlur>,
    pub emoji: EmojiKit,
    reader: GestureReader,
    /// Where the buttons were last drawn: a touch there is theirs, not the film's.
    pub hands: Vec<Rect>,
    /// How much of the controls shows, 0 to 1.
    pub alpha: f32,
    /// Tapped away on purpose: they stay away even while paused.
    away: bool,
    pub sideways: bool,
    /// The chat over the film, sideways.
    pub chat: bool,
    /// Touches do nothing but offer to unlock.
    pub locked: bool,
    unlock: Option<Instant>,
    /// Filling the whole screen, cutting the picture's edges.
    fill: bool,
    /// Dragging along the timeline, to this second.
    pub seeking: Option<f64>,
    /// A run of quick taps on one side.
    run: Option<(Side, f64, Instant)>,
    pub hold: Option<Hold>,
    /// A reaction being held down until it is pinned.
    pub pinning: Option<(usize, Instant, bool)>,
    /// The next episode was offered and turned down here.
    pub stay: Option<String>,
    /// What the player was last told, so it is told only changes.
    told: (bool, i64),
    /// The trouble between us the notice already speaks of: who, and whether paused alone.
    drift_told: Option<(String, Option<bool>)>,
    /// The film was on the screen, and the phone may have been turned for it.
    pub shown: bool,
}

impl Watch {
    /// The drawing surface went, and the pictures with it.
    pub fn pictures_lost(&mut self) {
        self.blur = None;
        self.emoji = EmojiKit::default();
        self.told = Default::default();
    }

    /// The chat can be read right now.
    pub fn chat_in_sight(&self) -> bool {
        !self.sideways || self.chat
    }
}

impl App {
    pub fn watch_screen(&mut self, ui: &mut Ui, screen: Rect, insets: Insets, keyboard: f32) {
        let ctx = ui.ctx().clone();
        self.watch.shown = true;
        ui.painter().rect_filled(screen, 0.0, color::NIGHT);
        let sideways = screen.width() > screen.height();
        if self.watch.sideways != sideways {
            self.watch.sideways = sideways;
            self.watch.hands.clear();
            self.typing.close(&mut self.asks);
            self.session.tray_open = false;
            if !sideways {
                self.watch.locked = false;
            }
        }
        let up = layout::upright(screen, insets);
        let film = if sideways { screen } else { up.film };
        self.touched(ui, film, screen);

        // A friend's press brings the controls back, too.
        if self.session.autohide.visible_now() {
            self.watch.away = false;
        }
        let paused = self.session.player.as_ref().is_none_or(|p| p.get_bool("pause"));
        let held = paused && !(sideways && self.watch.chat) || self.session.tray_open || self.watch.seeking.is_some();
        let visible = !self.watch.locked && (self.session.autohide.visible_now() || (held && !self.watch.away));
        self.watch.alpha = ctx.animate_bool_with_time(Id::new("film-controls"), visible, self.motion.fading(timing::BASE).as_secs_f32());
        self.session.who.tick(&ctx);
        if self.session.accent_moving() {
            ctx.request_repaint();
        }

        let backdrop = self.film(ui, film);
        self.watch.hands.clear();
        if sideways {
            self.sideways(ui, screen, insets, keyboard, backdrop);
        } else {
            self.upright(ui, &up, screen, insets, keyboard, backdrop);
        }
        self.countdown(ui, film);
    }

    /// What fingers do on the film itself.
    fn touched(&mut self, ui: &Ui, film: Rect, screen: Rect) {
        let ctx = ui.ctx();
        let down = ctx.input(|i| i.events.iter().rev().find_map(|e| if let egui::Event::PointerButton { pos, pressed: true, .. } = e { Some(*pos) } else { None }));
        let blocked = down.is_some_and(|at| self.watch.hands.iter().any(|r| r.contains(at)) || ctx.layer_id_at(at).is_some_and(|l| l != ui.layer_id()));
        for gesture in self.watch.reader.read(ctx, film, blocked) {
            if self.watch.locked {
                if let Gesture::Tap(_) = gesture {
                    self.watch.unlock = Some(Instant::now());
                }
                continue;
            }
            match gesture {
                // A tap beside what is open closes that, and nothing else.
                Gesture::Tap(_) if self.session.tray_open => {
                    self.session.tray_open = false;
                    // The tray kept the controls up: they stay a moment, not go with it.
                    if self.watch.alpha > 0.5 {
                        self.session.autohide.wake();
                    }
                }
                Gesture::Tap(_) if self.watch.sideways && self.watch.chat => self.close_side_chat(),
                Gesture::Tap(_) if self.typing.is_open() => self.typing.close(&mut self.asks),
                Gesture::Tap(_) if self.watch.alpha > 0.5 => {
                    self.session.autohide.hide_now();
                    self.watch.away = true;
                }
                Gesture::Tap(_) => self.session.autohide.wake(),
                Gesture::SeekStep { side, total } => self.watch.run = Some((side, total, Instant::now())),
                Gesture::SeekCommit { by } => {
                    if let Some(at) = self.session.my_position() {
                        self.session.act(Act::Seek(at + by));
                    }
                }
                Gesture::HoldStart(at) if ctx.multi_touch().is_none() => self.watch.hold = Some(Hold::new(at, screen)),
                Gesture::HoldStart(_) => {}
                Gesture::HoldMove(at) => {
                    if let Some(hold) = &mut self.watch.hold {
                        hold.slide(at);
                    }
                }
                // Read when the tray is drawn, which knows what is under the finger.
                Gesture::HoldEnd(at) => {
                    if let Some(hold) = &mut self.watch.hold {
                        hold.slide(at);
                        hold.over = true;
                    }
                }
                Gesture::SwipeUp if self.watch.sideways => self.watch.chat = true,
                Gesture::SwipeRight if self.watch.sideways && self.watch.chat => self.close_side_chat(),
                Gesture::Pinch { fill } if self.watch.sideways => self.watch.fill = fill,
                _ => {}
            }
        }
    }

    pub fn close_side_chat(&mut self) {
        self.typing.close(&mut self.asks);
        self.watch.chat = false;
    }

    /// The film in `at`. Black at once while the room's owner covers it or a scene is being
    /// skipped (nothing slips through), and back with a short fade. Returns what frosted
    /// controls have behind them: while the picture is hidden, not even a blur of it.
    fn film(&mut self, ui: &Ui, at: Rect) -> Backdrop {
        let ctx = ui.ctx();
        let ppp = ctx.pixels_per_point();
        let hidden = self.session.picture_hidden();
        let p = ui.painter_at(at);
        p.rect_filled(at, 0.0, Color32::BLACK);
        let mut backdrop = Backdrop::None;
        let fill = self.watch.fill && self.watch.sideways;
        // Subtitles step up while the timeline and the faces over it are under them.
        let lift = if self.watch.alpha > 0.5 { (if self.watch.sideways { 132.0 } else { 64.0 } / at.height() * 100.0) as i64 } else { 0 };
        if let Some(player) = &mut self.session.player {
            if self.watch.told != (fill, lift) {
                self.watch.told = (fill, lift);
                let _ = player.mpv.set_property("panscan", if fill { 1.0 } else { 0.0 });
                player.set_sub_lift(lift);
            }
            player.render([(at.width() * ppp) as i32, (at.height() * ppp) as i32]);
            p.image(player.texture_id, at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            if let (Some(blur), None) = (&mut self.watch.blur, &hidden) {
                // A film alone on the screen needs no blur.
                if self.watch.sideways || self.watch.alpha > 0.0 || self.watch.hold.is_some() {
                    blur.update(player.gl_texture(), player.size());
                }
                backdrop = Backdrop::film(blur, at);
            }
        }
        let shade = ctx.animate_bool_with_time(Id::new("picture-hidden"), hidden.is_some(), 0.25);
        let Some(words) = hidden else {
            if shade > 0.0 {
                p.rect_filled(at, 0.0, Color32::BLACK.gamma_multiply(shade));
            }
            return backdrop;
        };
        // The blurred picture behind a sheet was taken before: it goes too.
        self.veil = None;
        p.rect_filled(at, 0.0, Color32::BLACK);
        // Out of the way of the play button while that shows.
        let a = 1.0 - self.watch.alpha;
        icons::paint(&p, Rect::from_center_size(at.center() - vec2(0.0, 22.0), Vec2::splat(30.0)), Icon::Cover, color::TEXT_3.gamma_multiply(a));
        p.text(at.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, bidi::visual(&words), theme::medium(text::BODY), color::TEXT_2.gamma_multiply(a));
        if self.session.covered.is_some() && self.session.is_owner() {
            p.text(at.center() + vec2(0.0, 38.0), Align2::CENTER_CENTER, "Tap the cover button to show the film again", theme::body(13.0), color::TEXT_3.gamma_multiply(a));
        }
        Backdrop::None
    }

    fn countdown(&mut self, ui: &Ui, film: Rect) {
        let Stage::Countdown { at } = self.session.stage else { return };
        if self.session.room.countdown == 0 {
            return;
        }
        let left = at.saturating_duration_since(Instant::now()).as_secs_f32();
        let p = ui.painter();
        p.rect_filled(film, 0.0, color::SCRIM);
        p.text(film.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, format!("{}", left.ceil().max(1.0) as u32), theme::semibold(text::COUNTDOWN), color::WOOL);
        p.text(film.center() + vec2(0.0, 66.0), Align2::CENTER_CENTER, "Starting together", theme::medium(text::SMALL), color::TEXT_2);
    }

    /// Playback stopped here because the rest of the film is still on its way.
    fn buffering(&self, ui: &Ui, at: Pos2, backdrop: Backdrop) {
        let Some(fetch) = self.session.fetch.as_ref().filter(|f| !f.finished) else { return };
        if !self.session.player.as_ref().is_some_and(|p| p.buffering()) {
            return;
        }
        let (done, total) = fetch.download.progress();
        let p = ui.painter();
        let words = p.layout_no_wrap(format!("Waiting for more of the film · {}%", done * 100 / total.max(1)), theme::medium(13.0), color::WOOL);
        let pill = Rect::from_center_size(at, words.size() + vec2(28.0, 16.0));
        glass::paint(p, pill, radius::PILL, GlassKind::Text, backdrop);
        p.galley(pill.center() - words.size() / 2.0, words, color::WOOL);
    }

    fn ripple(&mut self, ui: &Ui, film: Rect) {
        let Some((side, total, since)) = self.watch.run else { return };
        let age = since.elapsed().as_secs_f32();
        if age >= 0.6 {
            self.watch.run = None;
            return;
        }
        let w = film.width() / 3.0;
        let left = if side == Side::Left { film.left() } else { film.right() - w };
        widgets::seek_ripple(&ui.painter_at(film), Rect::from_min_size(pos2(left, film.top()), vec2(w, film.height())), total, age, &self.motion);
        ui.ctx().request_repaint();
    }

    /// Someone has fallen behind, or is paused alone: the core's notice about it, raised once for
    /// each such trouble. Raised again on every frame it would start fading in again every time,
    /// and never arrive.
    pub fn mind_drift(&mut self) {
        let s = &mut self.session;
        let apart = s.in_room() && s.stage == Stage::Watching && s.hold_until.is_none();
        let trouble = match s.odd_one_out() {
            _ if !apart => None,
            Some((who, paused)) => Some((who, Some(paused))),
            None => s.spread().filter(|(gap, _)| *gap > f64::from(s.room.margin)).map(|(_, who)| (who, None)),
        };
        if trouble.is_some() && trouble == self.watch.drift_told {
            return;
        }
        // The core waits a moment before it says anything: until then it has to be asked again.
        let ripe = s.desync_since.is_some_and(|t| t.elapsed() > Duration::from_millis(1500));
        s.watch_drift();
        self.watch.drift_told = trouble.filter(|_| ripe);
    }

    /// How far behind the furthest friend we are, once it is more than the room allows and no
    /// passing hiccup.
    fn left_behind(&self) -> Option<f64> {
        let s = &self.session;
        if s.stage != Stage::Watching || s.hold_until.is_some() || !s.desync_since.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            return None;
        }
        let ahead = s.members.values().filter(|m| m.fresh() && m.watching).filter_map(|m| s.offset_of(m)).fold(0.0, f64::max);
        (ahead > f64::from(s.room.margin)).then_some(ahead)
    }

    /// "Catch up": only this phone jumps to where the others are; nobody waits.
    fn catch_up(&mut self, ui: &mut Ui, at: Pos2, backdrop: Backdrop) {
        let Some(behind) = self.left_behind().filter(|_| self.watch.seeking.is_none()) else { return };
        let words = format!("Catch up · {behind:.0} s");
        let (_, go) = self.glass_pill(ui, at, false, 36.0, Icon::Forward10, &words, backdrop, 1.0, true);
        if go {
            // As for someone arriving late: straight to the furthest friend, telling nobody to move.
            self.session.act(Act::JoinMovie);
        }
    }

    /// How the room is doing, in a few words: what we wait for, or how quick and how close
    /// together everyone is.
    pub fn room_state(&self) -> (String, Color32) {
        let s = &self.session;
        let called = |ids: &[String]| names(&ids.iter().filter_map(|id| s.members.get(id)).map(|m| m.name.clone()).collect::<Vec<_>>());
        if !s.waiting_for.is_empty() {
            return (format!("Waiting for {}", called(&s.waiting_for)), color::WARN);
        }
        if let Some(until) = s.hold_until {
            return (format!("waiting {:.1} s", until.saturating_duration_since(Instant::now()).as_secs_f32()), color::WARN);
        }
        if s.members.is_empty() {
            return ("Nobody else is here".into(), color::TEXT_3);
        }
        if let Some((done, total)) = s.fetch.as_ref().filter(|f| !f.finished).map(|f| f.download.progress()) {
            return (format!("Getting the film · {}%", done * 100 / total.max(1)), color::AMBER);
        }
        let lost: Vec<String> = s.troubled.iter().filter(|(_, t)| matches!(t, lamma_core::session::Trouble::Out)).map(|(id, _)| id.clone()).collect();
        if !lost.is_empty() {
            return (format!("{}: no signal", called(&lost)), color::WARN);
        }
        let Some(ping) = s.members.values().filter(|m| m.fresh()).filter_map(|m| m.rtt).fold(None, |w: Option<f32>, ms| Some(w.map_or(ms, |w| w.max(ms)))) else {
            let quiet = !s.members.values().any(|m| m.fresh());
            return (if quiet { "Connection trouble" } else { "Here with you" }.into(), if quiet { color::WARN } else { color::TEAL });
        };
        match s.spread() {
            Some((gap, _)) => (format!("{ping:.0} ms · {gap:.1} s"), if gap <= f64::from(s.room.margin) { color::TEAL } else { color::WARN }),
            None => (format!("{ping:.0} ms"), color::TEAL),
        }
    }

    /// Everyone's face, greyed with a sign while we can't hear them. Returns where they end.
    pub fn room_faces(&mut self, ui: &Ui, at: Pos2, side: f32, most: usize) -> f32 {
        let p = ui.painter();
        let (faces, host) = everyone(self);
        let out: Vec<(bool, bool)> = std::iter::once((false, false)).chain(self.session.members.iter().map(|(id, m)| (!m.fresh(), self.session.troubled.contains_key(id)))).collect();
        let step = side * 0.72;
        let shown = faces.len().min(most);
        for (i, who) in faces.iter().take(shown).enumerate() {
            let r = Rect::from_min_size(at + vec2(i as f32 * step, 0.0), Vec2::splat(side));
            let gone = out[i].0;
            self.avatars.paint(p, r, who.character, who.face, Some(who.badge), Source::Auto, if gone { Color32::from_gray(110) } else { Color32::WHITE });
            if host == Some(i) {
                widgets::paint_crown(p, r);
            }
        }
        // After all the faces, or the next one would lie over the sign.
        for (i, _) in out.iter().take(shown).enumerate().filter(|(_, o)| o.0 || o.1) {
            icons::bad_network(p, at + vec2(i as f32 * step + side - 3.0, side - 3.0), 6.5, 1.0);
        }
        let mut end = at.x + step * shown.saturating_sub(1) as f32 + side;
        if faces.len() > shown {
            p.text(pos2(end + 5.0, at.y + side / 2.0), Align2::LEFT_CENTER, format!("+{}", faces.len() - shown), theme::medium(12.0), color::TEXT_2);
            end += 26.0;
        }
        end
    }

    /// The Sync pill, with the face of a friend who just pressed it.
    pub fn sync_pill(&mut self, ui: &mut Ui, at: Rect) {
        let s = &self.session;
        let someone_out = s.troubled.values().any(|t| matches!(t, lamma_core::session::Trouble::Out));
        let can = s.stage == Stage::Watching && (s.spread().is_some() || someone_out) && s.hold_until.is_none() && s.waiting_for.is_empty();
        let mut inner = ui.new_child(UiBuilder::new().max_rect(at));
        let pressed = widgets::button_sized(&mut inner, "Sync", Some(Icon::Sync), widgets::Kind::Sync, Some(at.width()), at.height(), can).clicked();
        self.presser(ui, Slot::Sync, Rect::from_center_size(pos2(at.left() + 23.0, at.center().y), Vec2::splat(28.0)), 1.0);
        if pressed {
            self.session.act(Act::SyncNow);
        }
    }

    fn upright(&mut self, ui: &mut Ui, l: &layout::Upright, screen: Rect, insets: Insets, keyboard: f32, backdrop: Backdrop) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let a = self.watch.alpha;
        let c = &l.film_controls;
        self.floats(ui, l.film, c.float_lane);
        shade(&p, l.film, a);
        self.upright_controls(ui, l, backdrop);
        self.ripple(ui, l.film);
        self.buffering(ui, pos2(l.film.center().x, l.film.top() + 28.0), backdrop);
        self.catch_up(ui, pos2(l.film.left() + 12.0, c.seek_row.center().y - FACES_H - 18.0), backdrop);

        // The room: who, how we are doing, and Sync.
        let strip = l.room_strip;
        let end = self.room_faces(ui, pos2(strip.left() + EDGE_TIGHT, strip.center().y - 15.0), 30.0, 5) + 10.0;
        let width = l.sync_button.left() - 10.0 - end;
        let friends: Vec<String> = self.session.members.values().map(|m| m.name.clone()).collect();
        let mut title = if friends.is_empty() { "Just you".to_string() } else { names(&friends) };
        // Half a list of names says less than a count.
        if p.layout_no_wrap(bidi::visual(&title).into_owned(), theme::semibold(15.0), color::WOOL).size().x > width && friends.len() > 1 {
            title = format!("With {} friends", friends.len());
        }
        write(&p, pos2(end, strip.center().y - 18.0), &title, theme::semibold(15.0), color::WOOL, width);
        let (state, tone) = self.room_state();
        p.circle_filled(pos2(end + 3.0, strip.center().y + 9.0), 3.0, tone);
        write(&p, pos2(end + 12.0, strip.center().y + 1.0), &state, state_font(tone), if tone == color::TEAL { color::TEXT_2 } else { tone }, width - 12.0);
        if tap(ui, Rect::from_min_max(strip.min, pos2(l.sync_button.left() - 6.0, strip.bottom())), "room", "This room") {
            self.open_over(Over::Menu);
        }
        self.sync_pill(ui, l.sync_button);
        let hair = Stroke::new(1.0_f32, color::LINE);
        p.hline(strip.x_range(), strip.bottom(), hair);

        // The message box rides on the keyboard.
        let keys = ctx.animate_value_with_time(Id::new("film-keys"), (keyboard - insets.bottom).max(0.0), if self.motion.reduced { 0.0 } else { 0.16 });
        let up = vec2(0.0, -keys);
        let composer = l.composer.translate(up);
        let mut y = strip.bottom() + 14.0;
        let mut offer = false;
        if let Some(card) = self.next_card(ui, Rect::from_min_size(pos2(strip.left() + 12.0, strip.bottom() + 10.0), vec2(strip.width() - 24.0, 84.0)), Backdrop::None) {
            y = card.bottom() + 14.0;
            offer = true;
        }
        if composer.top() - y > 170.0 && !offer {
            if let Some(title) = self.film_title() {
                write(&p, pos2(strip.left() + EDGE_TIGHT, y), &title, theme::semibold(text::TITLE), color::WOOL, strip.width() - 32.0);
                y += 24.0;
                if let Some(episode) = self.session.episode_line() {
                    write(&p, pos2(strip.left() + EDGE_TIGHT, y), &episode, theme::body(13.0), color::TEXT_3, strip.width() - 32.0);
                    y += 20.0;
                }
                y += 8.0;
            }
        }
        let thread = Rect::from_min_max(pos2(strip.left() + EDGE_TIGHT, y), pos2(strip.right() - EDGE_TIGHT, composer.top() - 6.0));
        if thread.height() > 40.0 {
            self.chat_thread(ui, thread);
        }

        // Reactions over the chat, which dims.
        let t = self.motion.toggle(&ctx, Id::new("film-tray"), self.session.tray_open, timing::PANEL);
        if t > 0.0 {
            let dim = Rect::from_min_max(pos2(screen.left(), strip.bottom() + 1.0), pos2(screen.right(), composer.top()));
            p.rect_filled(dim, 0.0, color::NIGHT.gamma_multiply(0.5 * t));
            if tap(ui, dim, "tray-out", "Close the reactions") {
                self.session.tray_open = false;
            }
            let slide = if self.motion.reduced { 0.0 } else { 12.0 * (1.0 - ease_out_cubic(t)) };
            self.tray(ui, l.tray.translate(up + vec2(0.0, slide)), Backdrop::None, t, None);
        }

        p.rect_filled(Rect::from_min_max(composer.min, screen.max), 0.0, color::NIGHT_2);
        p.hline(strip.x_range(), composer.top(), hair);
        let react = l.react_button.translate(up);
        if self.round(ui, react, Icon::React, "Reactions", if self.session.tray_open { Some(color::ROSE) } else { Some(color::SMOKE) }, None, Backdrop::None, 1.0) {
            self.session.tray_open = !self.session.tray_open;
            self.typing.close(&mut self.asks);
        }
        let row = Rect::from_min_max(l.message_box.min, l.send_button.max).translate(up);
        self.composer(ui, row);
        if self.typing.is_open() {
            self.session.tray_open = false;
        }
        self.held_tray(ui, backdrop);

        // What passes by itself shows over the film, as in the guide. What stays until it is
        // solved (a friend we lost touch with, say) can be long: it goes over the chat.
        let s = &self.session;
        let lasting = !s.troubled.is_empty() || s.cut_off.is_some() || s.desync_since.is_some() || !s.invitations.is_empty();
        if lasting {
            // Never on the reactions: it would stay on their second row.
            self.toasts_above = Some(if s.tray_open { l.tray.top() + up.y - 8.0 } else { composer.top() - 12.0 });
        } else {
            self.toasts_below = Some(l.film.top() + 8.0);
        }
    }

    fn sideways(&mut self, ui: &mut Ui, screen: Rect, insets: Insets, keyboard: f32, backdrop: Backdrop) {
        let ctx = ui.ctx().clone();
        let l = layout::sideways(screen, insets);
        let p = ui.painter().clone();
        let chat = self.motion.toggle(&ctx, Id::new("film-chat"), self.watch.chat, timing::PANEL);
        // With the chat open, what is left of the film is what the controls have.
        let right = if self.watch.chat { l.chat.left() - 16.0 } else { l.dock.right() };
        let lane = Rect::from_min_max(pos2(l.float_lane.left().min(right - 200.0), l.float_lane.top()), pos2(right.min(l.float_lane.right()), l.float_lane.bottom()));
        self.floats(ui, screen, lane);
        shade(&p, screen, self.watch.alpha);
        self.sideways_controls(ui, &l, right, backdrop);
        self.ripple(ui, screen);
        self.buffering(ui, pos2(screen.center().x, l.top_bar.bottom() + 18.0), backdrop);
        // Over the faces, and beside the lock where the screen is too low for both.
        let y = l.seek_row.center().y - FACES_H - 20.0;
        let x = if y - 20.0 < l.lock.bottom() { l.lock.right() + 10.0 } else { l.dock.left() };
        self.catch_up(ui, pos2(x, y), backdrop);
        self.next_card(ui, l.next_card.with_max_y(l.next_card.top() + 84.0), backdrop);
        self.lines_over_film(ui, &l, backdrop);
        if chat > 0.0 {
            let floor = if keyboard > 0.0 { screen.bottom() - keyboard - 6.0 } else { l.chat.bottom() };
            let slide = if self.motion.reduced { 0.0 } else { (1.0 - ease_out_cubic(chat)) * (l.chat.width() + 20.0) };
            let panel = l.chat.with_max_y(floor).translate(vec2(slide, 0.0));
            self.side_chat(ui, panel, backdrop, chat);
        }
        self.held_tray(ui, backdrop);
        self.lock(ui, l.lock, backdrop);
        // At the top: at the bottom one that stays would lie on the subtitles.
        self.toasts_below = Some(if self.watch.alpha > 0.5 { l.top_bar.bottom() + 8.0 } else { l.top_bar.top() });
    }

    /// Locked, the film takes no touches. A tap shows how to unlock it, for a moment.
    fn lock(&mut self, ui: &mut Ui, at: Rect, backdrop: Backdrop) {
        if !self.watch.locked {
            return;
        }
        let shown = self.watch.unlock.is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
        let a = ui.ctx().animate_bool_with_time(Id::new("film-unlock"), shown, 0.15);
        if a <= 0.0 {
            return;
        }
        let (rect, open) = self.glass_pill(ui, at.left_center(), false, 36.0, Icon::Lock, "Unlock", backdrop, a, true);
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        if open && a > 0.5 {
            self.watch.locked = false;
            self.watch.unlock = None;
            self.asks.push(Ask::Turn(Turn::Sideways));
            self.session.autohide.wake();
        }
        self.watch.hands.push(rect);
    }

    pub fn lock_film(&mut self) {
        self.watch.locked = true;
        // Show once where it is undone.
        self.watch.unlock = Some(Instant::now());
        self.session.tray_open = false;
        self.asks.push(Ask::Turn(Turn::Still));
    }

    /// Back, with nothing open over the film. False when there is nothing here to undo.
    pub fn back_from_film(&mut self) -> bool {
        if self.watch.locked {
            self.watch.unlock = Some(Instant::now());
        } else if self.session.tray_open {
            self.session.tray_open = false;
        } else if self.watch.sideways && self.watch.chat {
            self.close_side_chat();
        } else if self.watch.sideways {
            self.asks.push(Ask::Turn(Turn::Upright));
        } else {
            return false;
        }
        true
    }

    /// The chat over the right side of the film, with six quick reactions.
    fn side_chat(&mut self, ui: &mut Ui, panel: Rect, backdrop: Backdrop, t: f32) {
        self.watch.hands.push(panel);
        let p = ui.painter().clone();
        glass::paint_with_alpha(&p, panel, radius::L, GlassKind::Text, backdrop, t);
        let inside = panel.shrink2(vec2(14.0, 10.0));
        // With the keyboard up there is room for the box and a few words, no more.
        let tight = panel.height() < 230.0;
        let mut y = inside.top();
        if !tight {
            widgets::heading(&p, pos2(inside.left(), y + 10.0), "Chat", text::TITLE, color::WOOL);
            let close = Rect::from_min_size(pos2(panel.right() - TOUCH - 4.0, y - 4.0), Vec2::splat(TOUCH));
            if self.round(ui, close, Icon::Close, "Close the chat", Some(Color32::TRANSPARENT), None, Backdrop::None, 1.0) {
                self.close_side_chat();
            }
            y += 44.0;
        }
        let row = Rect::from_min_max(pos2(inside.left() - 2.0, inside.bottom() - TOUCH), pos2(inside.right() + 2.0, inside.bottom()));
        let mut foot = row.top() - 8.0;
        if !tight {
            let stickers = self.session.tray_stickers();
            let cells = Rect::from_min_max(pos2(inside.left(), foot - TOUCH), pos2(inside.right(), foot));
            foot = cells.top() - 4.0;
            let w = cells.width() / 6.0;
            for (i, sticker) in stickers.iter().take(6).enumerate() {
                let cell = Rect::from_min_size(cells.min + vec2(w * i as f32, 0.0), vec2(w, TOUCH));
                self.sticker_cell(ui, cell, i, sticker, 1.0, false);
            }
        }
        if foot - y > 30.0 {
            self.chat_thread(ui, Rect::from_min_max(pos2(inside.left(), y), pos2(inside.right(), foot)));
        }
        self.composer(ui, row);
    }

    /// New chat lines over the film while the chat is closed, under the room's pill.
    fn lines_over_film(&mut self, ui: &Ui, l: &layout::Sideways, backdrop: Backdrop) {
        let life = self.session.prefs.overlay_seconds as f32;
        if self.watch.chat || self.session.tray_open || life <= 0.0 {
            return;
        }
        let p = ui.painter();
        let mut lines: Vec<_> = self.session.messages.iter().rev().filter(|m| m.overlay && m.sent.elapsed().as_secs_f32() < life).take(3).collect();
        lines.reverse();
        let mut y = l.top_bar.bottom() + 12.0;
        for m in lines {
            let age = m.sent.elapsed().as_secs_f32();
            let arrive = (age / 0.24).clamp(0.0, 1.0);
            let a = ((life - age) / 0.5).clamp(0.0, 1.0) * arrive;
            let name = p.layout_no_wrap(bidi::visual(&m.who).into_owned(), theme::semibold(text::SMALL), m.identity.badge.color().gamma_multiply(a));
            let side = if lamma_core::emoji::only_emoji(&m.text) { 34.0 } else { 21.0 };
            let words = emoji::layout(ui, &m.text, theme::body(text::SMALL + 1.0), color::WOOL.gamma_multiply(a), (l.top_bar.width() * 0.42 - name.size().x).max(110.0), side);
            let size = vec2(40.0 + name.size().x + 8.0 + words.galley.size().x + 14.0, words.galley.size().y.max(name.size().y) + 14.0);
            let slide = if self.motion.reduced { 0.0 } else { (1.0 - ease_out_cubic(arrive)) * 24.0 };
            let pill = Rect::from_min_size(pos2(l.top_bar.right() - size.x + slide, y), size);
            glass::paint_with_alpha(p, pill, egui::CornerRadius::same((size.y / 2.0).min(18.0) as u8), GlassKind::Text, backdrop, a);
            self.avatars.paint(p, Rect::from_min_size(pill.min + vec2(8.0, (words.galley.rows.first().map_or(17.0, |r| r.rect.center().y) - 5.0).max(5.0)), Vec2::splat(24.0)), m.identity.character, m.identity.face, None, Source::Auto, Color32::WHITE.gamma_multiply(a));
            let x = pill.left() + 40.0;
            // Level with the first line, which an emoji makes taller.
            let first = words.galley.rows.first().map_or(0.0, |r| r.rect.center().y);
            p.galley(pos2(x, pill.top() + 7.0 + first - name.size().y / 2.0), name.clone(), color::WOOL);
            emoji::paint(&words, p, pos2(x + name.size().x + 8.0, pill.top() + 7.0), &mut self.watch.emoji, &mut self.avatars, &m.identity, a);
            y = pill.bottom() + 6.0;
            ui.ctx().request_repaint_after(Duration::from_millis(if arrive < 1.0 { 16 } else { 100 }));
        }
    }
}

/// Numbers stand still in mono; words in warm colours read better, and shorter, in the usual letters.
pub fn state_font(tone: Color32) -> egui::FontId {
    if tone == color::TEAL { theme::mono(12.0) } else { theme::body(13.0) }
}

/// One line of words from its top left, cut to `width`.
pub fn write(p: &egui::Painter, at: Pos2, words: &str, font: egui::FontId, tone: Color32, width: f32) {
    let galley = line(p, words, font, tone, width);
    p.galley(at, galley, tone);
}

/// Darkens the film's top and bottom, so the controls can be read over snow.
fn shade(p: &egui::Painter, film: Rect, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let band = |top: f32, bottom: f32, from: u8, to: u8| {
        let (from, to) = (Color32::from_black_alpha((f32::from(from) * alpha) as u8), Color32::from_black_alpha((f32::from(to) * alpha) as u8));
        let mut mesh = Mesh::default();
        for (x, y, c) in [(film.left(), top, from), (film.right(), top, from), (film.right(), bottom, to), (film.left(), bottom, to)] {
            mesh.colored_vertex(pos2(x, y), c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(mesh);
    };
    let h = film.height();
    band(film.top(), film.top() + h * 0.4, 120, 30);
    band(film.top() + h * 0.4, film.top() + h * 0.55, 30, 30);
    band(film.top() + h * 0.55, film.bottom(), 30, 170);
}
