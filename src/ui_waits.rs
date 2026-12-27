//! The moments between screens: the app opening, and a room being opened or found.
//! They only ever cover a wait that is really happening. A wait shorter than a third of a
//! second shows nothing; once shown, a moment leaves with a short ending of its own rather
//! than being cut; and nothing here holds the app back when it is ready.

use crate::curtain::smooth;
use crate::ld::motion::{ease_out_back, ease_out_cubic};
use crate::ld::theme;
use crate::ld::tokens::{color, text};
use crate::ui_common::{self as common, Look};
use crate::{App, Identity, Link, Page};
use eframe::egui::{self, Color32, Id, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

const LEAVE: f32 = 0.3;

/// The paintings Lamma opens on: the picture, the part of its width to keep in view in a
/// narrow window, and the point it slowly grows towards.
static PAINTINGS: [(&[u8], f32, Vec2); 3] = [
    (include_bytes!("../assets/art/splash-door.webp"), 0.62, vec2(0.58, 0.62)),
    (include_bytes!("../assets/art/splash-late.webp"), 0.46, vec2(0.55, 0.40)),
    (include_bytes!("../assets/art/splash-seat.webp"), 0.47, vec2(0.50, 0.62)),
];

/// Any painting but the last one.
fn next_painting(last: Option<usize>, roll: usize) -> usize {
    match last {
        Some(last) if last < PAINTINGS.len() => (last + 1 + roll % (PAINTINGS.len() - 1)) % PAINTINGS.len(),
        _ => roll % PAINTINGS.len(),
    }
}

/// The painting this start opens on.
pub(crate) struct Splash {
    which: usize,
    coming: Receiver<egui::ColorImage>,
    picture: Option<(egui::TextureHandle, Instant)>,
}

impl Splash {
    /// Chosen and unpacked beside everything else, while the window is still being made.
    pub(crate) fn begin(folder: Option<&Path>) -> Self {
        let kept = folder.map(|f| f.join("last-painting"));
        let last = kept.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| t.trim().parse().ok());
        let which = next_painting(last, rand::random::<u32>() as usize);
        if let Some(kept) = kept {
            let _ = std::fs::write(kept, which.to_string());
        }
        let (tx, coming) = channel();
        std::thread::spawn(move || crate::art::unpack(PAINTINGS[which].0).map(|picture| tx.send(picture)));
        Self { which, coming, picture: None }
    }
}

impl App {
    /// True while the opening moment still owns the logo.
    pub(crate) fn starting(&self) -> bool {
        self.first_frame.is_none_or(|at| at.elapsed().as_secs_f32() < START)
    }

    /// The app opening: one of the paintings, growing slowly, with the llama mark at its foot.
    /// Then the painting fades and the mark walks to its place in the corner. The first screen
    /// is already there underneath: this never blocks a click and nothing waits for it.
    // shortcut: Lamma is ready in under half a second, so there is no change to a second
    // painting after six; add it if the app ever has something to load before its first screen.
    pub(crate) fn start_moment(&mut self, ctx: &egui::Context) {
        let at = *self.first_frame.get_or_insert_with(Instant::now);
        let t = at.elapsed().as_secs_f32();
        if t >= START {
            self.splash = None;
            return;
        }
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        let reduced = self.motion.reduced;
        // Painted straight onto the top layer: nothing to click, and it is there from the very first frame.
        let mut painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("start-moment")));
        let out = 1.0 - smooth((t - START + LEAVE) / LEAVE);
        painter.set_opacity(out);

        let mut shown = 0.0;
        if let Some(splash) = &mut self.splash {
            if let Ok(picture) = splash.coming.try_recv() {
                splash.picture = Some((ctx.load_texture("splash", picture, crate::art::mipmapped()), Instant::now()));
            }
            if let Some((picture, since)) = &splash.picture {
                shown = smooth(since.elapsed().as_secs_f32() / 0.15);
                let (_, keep, to) = PAINTINGS[splash.which];
                let size = picture.size_vec2();
                let size = size * (screen.width() / size.x).max(screen.height() / size.y);
                let corner = screen.min + (screen.size() - size) * vec2(keep, 0.5);
                let grown = if reduced { 1.0 } else { 1.0 + 0.075 * (t / 7.4) };
                let point = screen.min + screen.size() * to;
                if shown < 1.0 {
                    painter.rect_filled(screen, 0.0, color::NIGHT);
                }
                painter.image(picture.id(), Rect::from_min_size(point + (corner - point) * grown, size * grown), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(shown));
                let foot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - screen.height() * 0.34), screen.max);
                crate::art::gradient(&painter, foot, &[(0.0, Color32::TRANSPARENT), (1.0, color::NIGHT.gamma_multiply(0.92 * shown))], false);
            }
        }
        if shown == 0.0 {
            painter.rect_filled(screen, 0.0, color::NIGHT);
        }

        // Where the logo lives on the first screen, if that screen has one.
        let home = self.home_logo.filter(|_| self.page == Page::Main && matches!(self.link, Link::Solo) && !reduced);
        let side = (screen.width() * 0.046).clamp(48.0, 84.0);
        let from = pos2(screen.left() + (screen.width() * 0.034).clamp(20.0, 64.0), screen.bottom() - (screen.height() * 0.046).clamp(26.0, 56.0) - side);
        let from = Rect::from_min_size(from, Vec2::splat(side));
        let mut rect = from;
        if let Some(to) = home {
            // It is up there before the first screen's words show, so it never crosses them.
            let walk = smooth((t - 0.24) / 0.4);
            rect = Rect::from_center_size(from.center() + (to.center() - from.center()) * walk, from.size() + (to.size() - from.size()) * walk);
            painter.set_opacity(1.0);
        }
        painter.multiply_opacity((t / 0.14).min(1.0));
        self.logo.paint(ctx, &painter, rect);
    }

    /// True while the people in the room are still being shown, before the lobby is seen.
    pub(crate) fn greeting(&self) -> bool {
        self.connect_since.is_some() && self.connect_joined.is_none_or(|joined| joined.elapsed().as_secs_f32() < self.hold())
    }

    fn hold(&self) -> f32 {
        if self.connect_created { HOLD_MINE } else { HOLD_JOIN }
    }

    /// True from the moment a room answers until its people have walked to their seats.
    pub(crate) fn arriving(&self) -> bool {
        // It ends a breath before the walk does, so a seat is never left empty for a frame.
        self.connect_since.is_some() && self.connect_joined.is_some_and(|joined| joined.elapsed().as_secs_f32() < self.hold() + WALK - 0.03)
    }

    /// Entering a room. While the connection is made, a light passes along empty seats. When
    /// the room answers, everyone already there is shown in the middle, then you arrive as the
    /// newest (alone and crowned if the room is yours), and after a beat everybody walks to
    /// their seat in the lobby. It is held on purpose for a moment: it says who is here.
    pub(crate) fn connect_moment(&mut self, ctx: &egui::Context) {
        let connecting = matches!(self.link, Link::Connecting);
        let in_room = self.in_room();
        match (self.connect_since, self.connect_joined) {
            (None, _) if connecting => {
                self.connect_since = Some(Instant::now());
                self.connect_joined = None;
                self.connect_exit = None;
                self.connect_created = self.creating;
                self.arrive_seen.clear();
            }
            (Some(_), None) if in_room => self.connect_joined = Some(Instant::now()),
            (Some(_), _) if !connecting && !in_room => {
                // It did not work out, or was cancelled: step back quietly.
                self.connect_since = None;
                self.connect_joined = None;
                self.connect_exit = (self.connect_shown > 0.0).then(Instant::now);
            }
            _ => {}
        }
        let reduced = self.motion.reduced;
        let hold = self.hold();
        // (how much of the scene shows, how far the walk to the seats has gone)
        let (alpha, walk) = match (self.connect_since, self.connect_joined, self.connect_exit) {
            (Some(_), Some(joined), _) => {
                let walk = (joined.elapsed().as_secs_f32() - hold) / if reduced { 0.2 } else { WALK };
                if walk >= 1.0 {
                    self.connect_since = None;
                    self.connect_joined = None;
                    self.connect_shown = 0.0;
                    ctx.request_repaint();
                    return;
                }
                (1.0, smooth(walk))
            }
            (Some(since), None, _) => {
                self.connect_shown = ease_out_cubic((since.elapsed().as_secs_f32() / 0.18).min(1.0));
                (self.connect_shown, 0.0)
            }
            (None, _, Some(exit)) => {
                let out = exit.elapsed().as_secs_f32() / LEAVE;
                if out >= 1.0 {
                    self.connect_exit = None;
                    self.connect_shown = 0.0;
                    return;
                }
                (self.connect_shown * (1.0 - ease_out_cubic(out)), 0.0)
            }
            _ => return,
        };
        ctx.request_repaint();
        let waited = self.connect_since.map_or(0.0, |since| since.elapsed().as_secs_f32());
        let here = self.connect_joined.map(|joined| joined.elapsed().as_secs_f32());
        let screen = ctx.screen_rect();
        let me = self.my_identity();
        let now_i = Instant::now();

        // Who to show: friends already in the room, oldest first, then you as the newest.
        let mut others: Vec<(String, String, crate::Identity, Instant)> = Vec::new();
        if here.is_some() {
            for (id, m) in self.session.members.iter().filter(|(_, m)| m.fresh() && !m.name.is_empty()) {
                let seen = *self.arrive_seen.entry(id.clone()).or_insert(now_i);
                others.push((id.clone(), m.name.clone(), self.identity_of(id), seen));
            }
            others.sort_by(|a, b| a.3.cmp(&b.3).then(a.0.cmp(&b.0)));
        }
        // You come in after the people who were here first have been seen.
        let my_cue = if self.connect_created { 0.12 } else { 0.62 };
        let host = self.room_host.clone();
        let mut avatars = std::mem::take(&mut self.avatars);
        let mut cancel = false;
        let area = egui::Area::new(Id::new("connect-moment")).order(egui::Order::Foreground).fixed_pos(screen.min).constrain(false);
        area.show(ctx, |ui| {
            // Everything under it waits: clicks stop here.
            ui.allocate_rect(screen, Sense::click());
            let scene = alpha * (1.0 - walk);
            let mut sky = ui.painter().clone();
            sky.set_opacity(scene);
            sky.rect_filled(screen, 0.0, color::NIGHT);
            // The same curtain the lobby opens on, so arriving there is one movement. The llama
            // is out of the way a breath before everyone sets off.
            self.art.closed_curtain(&sky, screen, here.map_or(-1.0, |t| t - hold + 0.25), reduced);
            sky.rect_filled(screen, 0.0, color::NIGHT.gamma_multiply(0.35));
            let mut painter = ui.painter().clone();
            painter.set_opacity(alpha);

            let c = screen.center() - vec2(0.0, 40.0);
            let now = ctx.input(|i| i.time) as f32;
            let (side, gap) = (88.0, 30.0);
            let title_y = c.y + side / 2.0 + 58.0;
            match here {
                // --- Still connecting: your seat is taken, the others wait for a light ---
                None => {
                    let seats = 4;
                    let width = seats as f32 * side + (seats - 1) as f32 * gap;
                    for i in 0..seats {
                        let centre = pos2(c.x - width / 2.0 + side / 2.0 + i as f32 * (side + gap), c.y);
                        let r = side / 2.0;
                        if i == 0 {
                            painter.circle_filled(centre, r + 7.0, color::TEAL.gamma_multiply(0.16));
                            painter.circle_stroke(centre, r + 4.0, Stroke::new(2.0_f32, color::TEAL));
                            avatars.paint_identity(&painter, Rect::from_center_size(centre, Vec2::splat(side)), &me);
                            continue;
                        }
                        let wave = if reduced { 0.35 } else { (1.0 - ((now * 0.55 - i as f32 * 0.22).rem_euclid(1.0) - 0.15).abs() / 0.3).clamp(0.0, 1.0) };
                        let lit = smooth(wave);
                        painter.circle_filled(centre, r, Color32::from_rgba_unmultiplied(19, 16, 24, 200));
                        painter.circle_filled(centre, r + 6.0 * lit, color::AMBER.gamma_multiply(0.10 * lit));
                        common::dashed_circle(&painter, centre, r, Stroke::new(1.5_f32, color::WHITE_16.lerp_to_gamma(color::AMBER, lit)));
                        painter.circle_filled(centre, 3.0 + 2.5 * lit, color::TEXT_3.lerp_to_gamma(color::AMBER, lit));
                    }
                    let dots = if reduced { 3 } else { 1 + (now * 2.2) as usize % 3 };
                    let words = if self.connect_created { "Opening your room" } else { "Finding the room" };
                    let line = painter.layout_no_wrap(words.to_owned(), theme::semibold(text::TITLE), color::WOOL);
                    let at = pos2(c.x - line.size().x / 2.0, title_y - line.size().y / 2.0);
                    painter.text(pos2(at.x + line.size().x + 2.0, title_y), egui::Align2::LEFT_CENTER, ".".repeat(dots), theme::semibold(text::TITLE), color::AMBER);
                    painter.galley(at, line, color::WOOL);
                    // Only once it has taken a while: say that this can be normal.
                    let patience = smooth((waited - 5.0) / 0.6);
                    let note = if self.connect_created { "Setting up the connection. This can take a few seconds." } else { "Still looking. A friend far away can take a little longer to reach." };
                    painter.text(pos2(c.x, title_y + 30.0), egui::Align2::CENTER_CENTER, note, theme::body(text::SMALL), color::TEXT_2.gamma_multiply(patience));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(pos2(c.x, title_y + 78.0), vec2(108.0, 44.0))).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
                    child.set_opacity(alpha);
                    cancel = common::button(&mut child, "Cancel", None, Look::Plain, true).clicked();
                }
                // --- The room answered: who is here, then you, then everyone to their seats ---
                Some(t) => {
                    let mine = (self.me.clone(), self.name.clone(), me, now_i);
                    let people: Vec<(&(String, String, crate::Identity, Instant), bool)> = others.iter().map(|o| (o, false)).chain(std::iter::once((&mine, true))).collect();
                    let n = people.len() as f32;
                    let width = n * side + (n - 1.0) * gap;
                    let words_fade = 1.0 - smooth(walk * 3.0);
                    for (i, ((id, name, identity, seen), is_me)) in people.iter().enumerate() {
                        // Places slide over when someone else turns up, rather than jumping.
                        let x = ctx.animate_value_with_time(Id::new(("arrive-x", id)), c.x - width / 2.0 + side / 2.0 + i as f32 * (side + gap), if reduced { 0.0 } else { 0.25 });
                        let age = if *is_me { t - my_cue } else { seen.elapsed().as_secs_f32() - 0.08 * i as f32 };
                        if age <= 0.0 {
                            continue;
                        }
                        let pop = if reduced { 1.0 } else { ease_out_back((age / 0.42).min(1.0)) };
                        let from = Rect::from_center_size(pos2(x, c.y), Vec2::splat(side * (0.35 + 0.65 * pop)));
                        // On the walk, each face heads for its own seat in the lobby.
                        let face = match self.seat_spots.get(id) {
                            Some(to) => Rect::from_center_size(from.center() + (to.center() - from.center()) * walk, from.size() + (to.size() - from.size()) * walk),
                            None => from,
                        };
                        let fade = (age / 0.15).min(1.0);
                        let mut one = ui.painter().clone();
                        one.set_opacity(alpha * fade);
                        if *is_me {
                            // You arrive with a ring of light that opens and goes.
                            let ring = ((age - 0.05) / 0.7).clamp(0.0, 1.0);
                            if !reduced && ring < 1.0 {
                                one.circle_stroke(face.center(), face.width() / 2.0 + 6.0 + 26.0 * ease_out_cubic(ring), Stroke::new(2.5 * (1.0 - ring), color::AMBER.gamma_multiply((1.0 - ring) * (1.0 - walk))));
                            }
                            one.circle_filled(face.center(), face.width() / 2.0 + 7.0, color::TEAL.gamma_multiply(0.16 * (1.0 - walk)));
                            one.circle_stroke(face.center(), face.width() / 2.0 + 4.0, Stroke::new(2.0_f32, color::TEAL.gamma_multiply(1.0 - walk)));
                        }
                        avatars.paint_identity(&one, face, identity);
                        if host.as_ref() == Some(id) {
                            // The crown lands a beat after its wearer.
                            common::crown(&one, face, smooth((age - 0.3) / 0.25));
                        }
                        let tone = if *is_me { color::AMBER } else { color::WOOL };
                        let label = common::elided(&one, name, theme::medium(14.0), tone, side + gap - 6.0);
                        one.galley(pos2(x - label.size().x / 2.0, c.y + side / 2.0 + 12.0), label, tone.gamma_multiply(words_fade));
                    }
                    let (title, note) = if self.connect_created {
                        ("Your room is open".to_string(), "You are the first one here. Send the invite to your friends.".to_string())
                    } else if others.is_empty() {
                        ("You're in".to_string(), if t > 0.9 { "Nobody else is here yet.".to_string() } else { String::new() })
                    } else {
                        let names: Vec<&str> = others.iter().map(|o| o.1.as_str()).collect();
                        let with = match names.as_slice() {
                            [one] => (*one).to_string(),
                            [first @ .., last] => format!("{} and {last}", first.join(", ")),
                            [] => String::new(),
                        };
                        ("You're in".to_string(), format!("with {with}"))
                    };
                    let rise = ease_out_cubic(((t - 0.1) / 0.35).clamp(0.0, 1.0));
                    painter.text(pos2(c.x, title_y + 6.0 * (1.0 - rise)), egui::Align2::CENTER_CENTER, title, theme::semibold(text::TITLE), color::WOOL.gamma_multiply(rise * words_fade));
                    let later = ease_out_cubic(((t - my_cue - 0.15) / 0.35).clamp(0.0, 1.0));
                    painter.text(pos2(c.x, title_y + 30.0), egui::Align2::CENTER_CENTER, note, theme::body(text::BODY), color::TEXT_2.gamma_multiply(later * words_fade));
                }
            }
        });
        self.avatars = avatars;
        if cancel || (here.is_none() && self.connect_since.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            // Step back at once; whatever the network still answers for this try is ignored.
            self.ignore_join = true;
            self.creating = false;
            self.net.send(crate::net::Cmd::Leave);
            self.link = Link::Solo;
        }
    }
}

/// How long the people in a room are shown before they walk to their seats: a beat for a
/// room of your own, a little longer when joining, so friends' faces have time to arrive.
const HOLD_MINE: f32 = 1.35;
const HOLD_JOIN: f32 = 1.75;
const WALK: f32 = 0.55;

/// How long the opening moment lasts.
const START: f32 = 0.86;

impl App {
    /// Closing the window while in a room asks "Leave the party?" first. Leaving keeps your
    /// place on the film for everyone, says goodbye to the room, then closes.
    pub fn quit_window(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.quit_at.is_none() {
            lamma_core::report::note(if self.in_room() { "the window's close button, in a room: asking first" } else { "the window's close button" });
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.quit_at.is_none() && self.in_room() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_ask.get_or_insert_with(Instant::now);
            // Typing stops: the keys answer the question now.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if let Some(at) = self.quit_at {
            // A moment for the goodbye to reach the room, then close.
            if at.elapsed().as_secs_f32() > 0.45 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            return;
        }
        if self.quit_ask.is_none() && self.closing_question(ctx) {
            return;
        }
        let Some(since) = self.quit_ask else { return };
        if !self.in_room() {
            self.quit_ask = None;
            return;
        }
        let t = if self.motion.reduced { 1.0 } else { ease_out_cubic(since.elapsed().as_secs_f32() / 0.22) };
        if t < 1.0 {
            ctx.request_repaint();
        }
        let screen = ctx.screen_rect();
        let mut stay = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut leave = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        egui::Area::new(Id::new("quit-veil")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (veil, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(veil, 0.0, Color32::from_black_alpha((150.0 * t) as u8));
            if response.clicked() {
                stay = true;
            }
        });
        let card = Rect::from_center_size(screen.center() + vec2(0.0, 12.0 * (1.0 - t)), vec2(400.0, 228.0));
        egui::Area::new(Id::new("quit-card")).order(egui::Order::Tooltip).fixed_pos(card.min).show(ctx, |ui| {
            let mut painter = ui.painter().clone();
            painter.set_opacity(t);
            painter.rect_filled(card, 22.0, color::NIGHT_2);
            painter.rect_stroke(card, 22.0, Stroke::new(1.0_f32, color::LINE), egui::StrokeKind::Inside);
            // Your face, with the room's other faces behind it.
            let me = self.my_identity();
            let face = Rect::from_center_size(pos2(card.center().x, card.top() + 48.0), Vec2::splat(52.0));
            let friends: Vec<Identity> = self.members.keys().take(3).map(|id| self.identity_of(id)).collect();
            for (i, identity) in friends.into_iter().enumerate() {
                let off = (i as f32 + 1.0) * 30.0 * if i % 2 == 0 { -1.0 } else { 1.0 };
                let r = Rect::from_center_size(face.center() + vec2(off, 4.0), Vec2::splat(36.0));
                self.avatars.paint(&painter, r, identity.character, identity.face, Some(identity.badge), crate::ld::avatar::Source::Auto, Color32::from_gray(150));
            }
            painter.circle_filled(face.center(), 28.0, color::NIGHT_2);
            self.avatars.paint_identity(&painter, face, &me);
            painter.text(pos2(card.center().x, card.top() + 100.0), egui::Align2::CENTER_CENTER, "Leave the party?", theme::semibold(20.0), color::WOOL);
            let others = self.members.len();
            let note = if others == 0 { "The room closes when you leave.".to_string() } else { "Your place in the film stays here for everyone.".to_string() };
            painter.text(pos2(card.center().x, card.top() + 128.0), egui::Align2::CENTER_CENTER, note, theme::medium(text::SMALL), color::TEXT_2);
            let row = Rect::from_min_max(pos2(card.left() + 24.0, card.bottom() - 68.0), pos2(card.right() - 24.0, card.bottom() - 24.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
                ui.set_opacity(t);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    // The two buttons, centred together.
                    let font = theme::medium(text::BUTTON);
                    let w = |words: &str| ui.painter().layout_no_wrap(words.to_owned(), font.clone(), Color32::WHITE).size().x + 32.0;
                    let total = w("Stay") + w("Leave and quit") + 26.0 + 12.0;
                    ui.add_space(((row.width() - total) / 2.0).max(0.0));
                    if common::button(ui, "Stay", None, Look::Plain, true).clicked() {
                        stay = true;
                    }
                    if common::button(ui, "Leave and quit", Some(crate::ld::icons::Icon::Leave), Look::Danger, true).on_hover_text("Enter").clicked() {
                        leave = true;
                    }
                });
            });
        });
        if leave {
            lamma_core::report::note("chose Leave and quit");
            self.quit_ask = None;
            self.leave_room();
            self.quit_at = Some(Instant::now());
        } else if stay {
            self.quit_ask = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_the_same_painting_twice_in_a_row() {
        for last in 0..3 {
            let mut next: Vec<usize> = (0..2).map(|roll| next_painting(Some(last), roll)).collect();
            next.sort();
            assert_eq!(next, (0..3).filter(|n| *n != last).collect::<Vec<_>>());
        }
        // The first start ever, or a file that says something else: any of them.
        assert_eq!([0, 1, 2].map(|roll| next_painting(None, roll)), [0, 1, 2]);
        assert!(next_painting(Some(77), 5) < 3);
        assert!(PAINTINGS.iter().all(|(bytes, ..)| crate::art::unpack(bytes).is_some_and(|p| p.size == [1920, 1080])));
    }
}
