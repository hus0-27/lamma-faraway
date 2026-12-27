//! The invitation: a friend asks you over, and Lamma shows it as a scene of its own instead of
//! the page. The light, the timings and the words are the desktop's (`src/ui_invite.rs`); the
//! buttons stand where a thumb reaches them. Back says not now, and the invitation stays as a
//! notice. While Lamma is off the screen Android rings instead (`Invitation.java`).

use crate::app::{App, Ask};
use crate::home::{broken, names};
use egui::{Align2, Color32, Context, Id, Mesh, Order, Painter, Pos2, Rect, Sense, Shape, UiBuilder, Vec2, pos2, vec2};
use lamma_core::session::Calling;
use lamma_core::tonight::words::MISSED;
use lamma_design::mobile::insets::Insets;
use lamma_design::mobile::tokens::{BUTTON_H, EDGE, text};
use lamma_design::mobile::widgets::{Kind, button_sized};
use lamma_design::motion::{ease_out_back, ease_out_cubic};
use lamma_design::{theme, tokens::color};
use std::collections::HashMap;
use std::time::Instant;

/// The warm white of the lamp.
const LIGHT: Color32 = Color32::from_rgb(0xFF, 0xE9, 0xC4);

/// A ring Android makes while Lamma is off the screen.
pub struct Ring {
    /// The friend's id, which comes back when the notification is pressed.
    pub from: String,
    pub title: String,
    pub words: String,
    /// The title it keeps when nobody answers, as a missed call does.
    pub missed: String,
    /// It may take the whole screen. Not while a film plays on as sound.
    pub scene: bool,
}

/// How an invitation that rang came to its end. The numbers are `Invitation.over`'s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    NotNow = 0,
    Join = 1,
    /// Nobody answered. Android keeps it on a locked phone as missed.
    Missed = 2,
}

#[derive(Default)]
pub struct Invite {
    /// The invitation on the stage, and when its first frame was drawn. One that rang while we
    /// were away arrives when it is looked at, not when it was sent.
    stage: Option<(Instant, Instant)>,
    /// Opened from its notification: dark at once, so the page under it isn't seen first,
    /// least of all on a locked phone.
    dark: bool,
    /// The invitation already seen here or rung for.
    told: Option<Instant>,
    /// The invitations known when Lamma left the screen. `None` while it is on it.
    heard: Option<HashMap<String, (String, String)>>,
    /// Android is ringing, or was.
    rang: bool,
}

fn lit(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

/// A cone of light from `top` down to `bottom_y`: bright along its middle, fading to
/// nothing at both edges and towards the floor.
fn cone(painter: &Painter, top: Pos2, top_half: f32, bottom_y: f32, bottom_half: f32, a_top: f32, a_bottom: f32) {
    const ROWS: usize = 10;
    let mut mesh = Mesh::default();
    for r in 0..=ROWS {
        let k = r as f32 / ROWS as f32;
        let y = egui::lerp(top.y..=bottom_y, k);
        let half = egui::lerp(top_half..=bottom_half, k);
        mesh.colored_vertex(pos2(top.x - half, y), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(top.x, y), lit(LIGHT, egui::lerp(a_top..=a_bottom, k)));
        mesh.colored_vertex(pos2(top.x + half, y), Color32::TRANSPARENT);
        if r > 0 {
            let i = (r * 3) as u32;
            mesh.add_triangle(i - 3, i - 2, i);
            mesh.add_triangle(i - 2, i + 1, i);
            mesh.add_triangle(i - 2, i - 1, i + 1);
            mesh.add_triangle(i - 1, i + 2, i + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A soft pool of light: brightest in the middle, gone at the rim.
fn pool(painter: &Painter, centre: Pos2, radii: Vec2, c: Color32, a: f32) {
    const N: u32 = 40;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, lit(c, a));
    for i in 0..=N {
        let t = i as f32 / N as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(centre + vec2(t.cos() * radii.x, t.sin() * radii.y), Color32::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// How far the lamp is on: it catches twice before it holds.
fn lamp(now: f32) -> f32 {
    match now {
        t if t > 0.62 => 1.0,
        t if t < 0.16 => 0.0,
        t if (0.24..0.30).contains(&t) || (0.40..0.44).contains(&t) => 0.15,
        _ => 0.85,
    }
}

impl App {
    /// The friend asking us over right now, if any. Ends the ringing once nobody is.
    pub fn called(&mut self, pressed: Option<String>) -> Option<Calling> {
        self.invite.heard = None;
        if let Some(from) = pressed.filter(|from| (self.session.invitations.contains_key(from) || self.evening_calls(from)) && !self.session.player_showing()) {
            // Pressed on its notification, however long after: it has the stage again.
            self.session.calling_from = Some((from, Instant::now()));
            self.invite.stage = None;
            self.invite.dark = true;
        }
        let call = self.session.calling();
        match &call {
            None => {
                self.invite.stage = None;
                self.hush(End::Missed);
            }
            Some(call) if self.invite.stage.is_none_or(|(since, _)| since != call.since) => {
                self.invite.stage = Some((call.since, Instant::now()));
                self.invite.told = Some(call.since);
                self.typing.close(&mut self.asks);
            }
            Some(_) => {}
        }
        call
    }

    /// `from` is the call of an evening that is on, whose room we aren't in.
    pub(crate) fn evening_calls(&self, from: &str) -> bool {
        let now = chrono::Utc::now().timestamp();
        from.strip_prefix("tonight-").and_then(|id| self.session.tonight.get(id)).is_some_and(|e| e.live(now) && !self.session.in_evening_room(e))
    }

    /// Android stops ringing, and Lamma goes back behind the lock screen. Joining from there
    /// asks for the phone to be unlocked.
    fn hush(&mut self, end: End) {
        self.invite.dark = false;
        if std::mem::take(&mut self.invite.rang) {
            self.asks.push(Ask::Hush(end));
        }
    }

    /// The scene hides the whole page, so there is no need to draw one.
    pub fn invite_covers(&self) -> bool {
        self.invite.stage.is_some_and(|(_, at)| self.motion.reduced || self.invite.dark || at.elapsed().as_secs_f32() > 0.25)
    }

    pub fn answer(&mut self, join: bool) {
        if join {
            self.overs.open = None;
            self.join.open = false;
            if self.me.open {
                self.close_me();
            }
        }
        self.session.answer_calling(join);
        self.invite.stage = None;
        self.hush(if join { End::Join } else { End::NotNow });
    }

    /// While Lamma is off the screen: ring for an invitation that has just come.
    pub fn ring(&mut self) {
        let call = self.session.calling();
        let heard = self.invite.heard.get_or_insert_default();
        let new = self.session.invitations.iter().find(|(from, asked)| heard.get(*from) != Some(asked)).map(|(from, _)| from.clone());
        heard.clone_from(&self.session.invitations);
        let ring = if let Some(call) = call.filter(|c| self.invite.told != Some(c.since)) {
            self.invite.told = Some(call.since);
            let missed = if self.evening_calls(&call.from) { MISSED.to_string() } else { format!("{} asked you over", call.name) };
            Some((call.from, call.line, missed, call.film, true))
        } else {
            // In the middle of a film, or while someone else is ringing: a notice there too.
            new.and_then(|from| {
                let name = self.session.friends.get(&from)?.name.clone();
                let film = self.session.invitations.get(&from)?.0.clone();
                Some((from, format!("{name} is asking you over"), format!("{name} asked you over"), film, false))
            })
        };
        if let Some((from, title, missed, film, scene)) = ring {
            self.invite.rang = true;
            let words = if film.is_empty() { "Come and pick a film".into() } else { film };
            self.asks.push(Ask::Ring(Ring { from, title, words, missed, scene }));
        }
    }

    /// What was already known when Lamma left the screen isn't rung for.
    pub fn before_ringing(&mut self) {
        if self.invite.heard.is_none() {
            self.invite.heard = Some(self.session.invitations.clone());
        }
    }

    pub fn invite_scene(&mut self, ctx: &Context, insets: Insets, call: &Calling) {
        let Some((_, at)) = self.invite.stage else { return };
        let reduced = self.motion.reduced;
        let now = at.elapsed().as_secs_f32();
        // Each part arrives in its own moment: dark, light, friend, words, buttons.
        let part = |from: f32, len: f32| if reduced { 1.0 } else { ((now - from) / len).clamp(0.0, 1.0) };
        let veil_t = if self.invite.dark { 1.0 } else { ease_out_cubic(part(0.0, 0.25)) };
        let lamp_t = if reduced { 1.0 } else { lamp(now) };
        let open_t = ease_out_cubic(part(0.16, 0.7));
        let face_t = part(0.34, 0.5);
        let words_t = ease_out_cubic(part(0.6, 0.4));
        let buttons_t = ease_out_cubic(part(0.78, 0.35));
        ctx.request_repaint();

        let screen = ctx.screen_rect();
        let safe = insets.shrink(screen);
        let upright = screen.height() > screen.width();
        let scale = (screen.height() / 760.0).clamp(0.62, 1.0);
        let cx = screen.center().x;
        let side = 172.0 * scale;
        // The lamp hangs under Android's own bar and the camera.
        let ceiling = safe.top();
        let face_y = (screen.center().y - 96.0 * scale).max(ceiling + side * 0.5 + 24.0 * scale);
        let floor_y = face_y + side * 0.5 + 10.0 * scale;
        let mut answer = None;

        // In front of the sheets and notices, which stay until the dark has come.
        egui::Area::new(Id::new("invite-scene")).order(Order::Tooltip).fixed_pos(screen.min).show(ctx, |ui| {
            // Nothing under it can be pressed.
            let _ = ui.allocate_exact_size(screen.size(), Sense::click());
            let painter = ui.painter().clone();
            painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 7, 11, (255.0 * veil_t) as u8));

            // The light: a wide soft cone, a tighter bright one inside it, and where it lands.
            let top = pos2(cx, ceiling);
            let glow = lamp_t * veil_t;
            let widest = (300.0 * scale).min(screen.width() * 0.62);
            let wide = egui::lerp(60.0 * scale..=widest, open_t);
            cone(&painter, top, 34.0 * scale, floor_y + 40.0 * scale, wide, 0.20 * glow, 0.0);
            cone(&painter, top, 18.0 * scale, floor_y, wide * 0.55, 0.30 * glow, 0.07 * glow);
            pool(&painter, pos2(cx, floor_y), vec2(wide * 0.95, 30.0 * scale), LIGHT, 0.30 * glow * open_t);
            pool(&painter, pos2(cx, floor_y), vec2(wide * 0.5, 14.0 * scale), color::AMBER, 0.30 * glow * open_t);
            pool(&painter, top, vec2(120.0 * scale, 46.0 * scale), LIGHT, 0.55 * glow);
            painter.rect_filled(Rect::from_center_size(top, vec2(74.0 * scale, 6.0)), 3.0, lit(LIGHT, glow));

            // Dust drifting through the beam.
            if !reduced {
                for i in 0..22 {
                    let seed = i as f32 * 12.9898;
                    let rnd = |k: f32| ((seed * k).sin() * 43758.547).fract().abs();
                    let fall = (rnd(1.0) + now * (0.012 + rnd(2.0) * 0.02)).fract();
                    let y = egui::lerp(ceiling + 20.0..=floor_y - 10.0, fall);
                    let half = egui::lerp(20.0 * scale..=wide * 0.8, fall);
                    let x = cx + (rnd(3.0) * 2.0 - 1.0) * half + (now * (0.3 + rnd(4.0)) + seed).sin() * 6.0;
                    let twinkle = 0.5 + 0.5 * (now * (0.8 + rnd(5.0) * 1.4) + seed).sin();
                    let middle = 1.0 - ((x - cx).abs() / half.max(1.0)).powi(2);
                    painter.circle_filled(pos2(x, y), 0.8 + rnd(6.0) * 1.2, lit(LIGHT, 0.5 * twinkle * middle.max(0.0) * glow * open_t));
                }
            }

            // The friend, stepping into the light.
            let rise = (1.0 - ease_out_cubic(face_t)) * 18.0;
            let grow = if reduced { 1.0 } else { 0.9 + 0.1 * ease_out_back(face_t) };
            let bob = if reduced { 0.0 } else { (now * 1.5).sin() * 2.5 };
            let face = Rect::from_center_size(pos2(cx, face_y + rise + bob), Vec2::splat(side * grow));
            let mut on_stage = painter.clone();
            on_stage.set_opacity(ease_out_cubic(face_t));
            pool(&on_stage, face.center(), Vec2::splat(side * 0.95), color::AMBER, 0.16 * glow);
            self.avatars.paint_identity(&on_stage, face, &call.identity);

            // Who, what, and who else.
            let mut words = painter.clone();
            words.set_opacity(words_t);
            let width = (safe.width() - EDGE * 2.0).min(560.0);
            let say = |y: f32, line: &str, font, tone| {
                words.text(pos2(cx, y), Align2::CENTER_CENTER, line, font, tone);
            };
            let mut y = floor_y + if upright { 58.0 * scale } else { 30.0 } + (1.0 - words_t) * 10.0;
            let who = theme::medium(text::BODY + 1.0);
            say(y, &broken(&painter, &call.line, &who, width, 1).join(""), who, color::AMBER);
            let title = if call.film.is_empty() { "Come and pick a film" } else { &call.film };
            // Long titles step down a size and wrap. Held sideways there is room for one line.
            let fits = upright && broken(&painter, title, &theme::semibold(34.0), width, 2).len() == 1;
            let size = if fits { 34.0 } else { 26.0 };
            y += if upright { 44.0 * scale } else { 32.0 };
            let rows = broken(&painter, title, &theme::semibold(size), width, if upright { 3 } else { 1 });
            for row in &rows {
                say(y, row, theme::semibold(size), color::WOOL);
                y += size * 1.2;
            }
            let with = if call.people.is_empty() { "Their room is open now".to_string() } else { format!("with {}", names(&call.people)) };
            let small = theme::body(text::BODY);
            say(y + if upright { 4.0 } else { -4.0 }, &broken(&painter, &with, &small, width, 1).join(""), small, color::TEXT_2);

            // Join, or not now.
            let across = width.min(420.0);
            let row = Rect::from_min_size(pos2(cx - across / 2.0, safe.bottom() - BUTTON_H - if upright { 24.0 } else { 12.0 }), vec2(across, BUTTON_H));
            ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
                ui.set_opacity(buttons_t);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let later = ((across - 12.0) * 0.4).floor();
                    if button_sized(ui, "Not now", None, Kind::Secondary, Some(later), BUTTON_H, true).clicked() {
                        answer = Some(false);
                    }
                    if button_sized(ui, "Join the room", None, Kind::Primary, Some(across - 12.0 - later), BUTTON_H, true).clicked() {
                        answer = Some(true);
                    }
                });
            });
        });
        if let Some(join) = answer {
            self.answer(join);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamma_core::friends::{Film, Friends};
    use lamma_design::identity::Identity;

    fn app(name: &str) -> App {
        let folder = std::env::temp_dir().join(format!("lamma-invite-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = App::new(&Context::default(), Err("no player here".into()), folder);
        let mut friends = Friends::default();
        for id in ["yacine", "rania"] {
            friends.note(id, id, Identity::default(), &Film { fingerprint: "a", title: "Harbour Lights", poster: None }, 1);
        }
        app.session.friends = friends;
        app
    }

    fn asked(app: &mut App, from: &str, calling: bool) {
        app.session.invitations.insert(from.into(), ("Harbour Lights".into(), "code".into()));
        if calling {
            app.session.calling_from = Some((from.into(), Instant::now()));
        }
    }

    fn rings(app: &mut App) -> Vec<(String, bool)> {
        app.before_ringing();
        app.ring();
        std::mem::take(&mut app.asks).into_iter().filter_map(|a| if let Ask::Ring(r) = a { Some((r.from, r.scene)) } else { None }).collect()
    }

    #[test]
    fn rings_once_for_each_invitation_that_comes_while_away() {
        let mut app = app("once");
        assert!(rings(&mut app).is_empty());
        asked(&mut app, "yacine", true);
        assert_eq!(rings(&mut app), [("yacine".to_string(), true)]);
        assert!(rings(&mut app).is_empty(), "not again at the next look");
        asked(&mut app, "rania", false);
        assert_eq!(rings(&mut app), [("rania".to_string(), false)], "a second friend doesn't take the screen");
    }

    #[test]
    fn what_was_seen_on_the_screen_does_not_ring() {
        let mut app = app("seen");
        asked(&mut app, "yacine", true);
        assert!(app.called(None).is_some());
        assert!(rings(&mut app).is_empty());
    }

    #[test]
    fn its_notification_opens_the_scene_however_late() {
        let mut app = app("late");
        asked(&mut app, "yacine", true);
        rings(&mut app);
        app.session.answer_calling(false);
        assert!(app.called(Some("yacine".into())).is_some());
        assert!(app.invite_covers(), "the page under it isn't seen first");
        app.answer(false);
        assert!(app.called(None).is_none());
        assert!(matches!(app.asks.as_slice(), [.., Ask::Hush(End::NotNow)]), "Android stops ringing");
        assert!(app.called(Some("a stranger".into())).is_none());
    }

    #[test]
    fn one_nobody_answers_is_missed_once() {
        let mut app = app("missed");
        asked(&mut app, "yacine", true);
        rings(&mut app);
        assert!(app.called(None).is_some());
        let long_ago = Instant::now().checked_sub(std::time::Duration::from_secs(91)).unwrap();
        app.session.calling_from = Some(("yacine".into(), long_ago));
        assert!(app.called(None).is_none());
        assert!(matches!(app.asks.as_slice(), [.., Ask::Hush(End::Missed)]));
        app.asks.clear();
        assert!(app.called(None).is_none());
        assert!(!app.asks.iter().any(|a| matches!(a, Ask::Hush(_))));
    }
}
