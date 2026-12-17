//! The invitation: a friend asks you over, and Lamma shows it as a scene of its own.
//! The friend stands in the dark under a light from above, the way the website opens,
//! so it can't be missed. Enter joins, Esc says not now (the invitation stays as a notice).

use crate::ld::motion::{ease_out_back, ease_out_cubic};
use crate::ld::theme;
use crate::ld::tokens::{color, text};
use crate::ui_common::{self as common, Look};
use crate::App;
use eframe::egui::{self, Color32, Id, Mesh, Painter, Pos2, Rect, Sense, Shape, Vec2, pos2, vec2};

/// The warm white of the lamp.
const LIGHT: Color32 = Color32::from_rgb(0xFF, 0xE9, 0xC4);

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
        let a = egui::lerp(a_top..=a_bottom, k);
        mesh.colored_vertex(pos2(top.x - half, y), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(top.x, y), lit(LIGHT, a));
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

/// "Rania", "Rania and Amine", "Rania, Amine and 2 more".
fn names(people: &[String]) -> String {
    match people {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

impl App {
    /// Draws the invitation over everything, if a friend is asking you over.
    /// Call before the keys are read: Enter and Esc belong to it while it shows.
    pub fn invite_screen(&mut self, ctx: &egui::Context) {
        let Some(call) = self.session.calling() else {
            self.calling_shown = None;
            return;
        };
        if self.calling_shown != Some(call.since) {
            self.calling_shown = Some(call.since);
            // If Lamma is behind other windows, its icon asks for attention.
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        let reduced = self.motion.reduced;
        let now = call.since.elapsed().as_secs_f32();
        // Each part arrives in its own moment: dark, light, friend, words, buttons.
        let part = |from: f32, len: f32| if reduced { 1.0 } else { ((now - from) / len).clamp(0.0, 1.0) };
        let veil_t = ease_out_cubic(part(0.0, 0.25));
        // The lamp catches twice before it holds.
        let lamp_t = if reduced || now > 0.62 { 1.0 } else if now < 0.16 { 0.0 } else if (0.24..0.30).contains(&now) || (0.40..0.44).contains(&now) { 0.15 } else { 0.85 };
        let open_t = ease_out_cubic(part(0.16, 0.7));
        let face_t = part(0.34, 0.5);
        let words_t = ease_out_cubic(part(0.6, 0.4));
        let buttons_t = ease_out_cubic(part(0.78, 0.35));
        ctx.request_repaint();

        let mut join = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let mut later = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));

        let screen = ctx.screen_rect();
        let scale = (screen.height() / 760.0).clamp(0.62, 1.0);
        let cx = screen.center().x;
        let side = 172.0 * scale;
        let face_y = (screen.center().y - 96.0 * scale).max(screen.top() + side * 0.5 + 70.0 * scale);
        let floor_y = face_y + side * 0.5 + 10.0 * scale;

        egui::Area::new(Id::new("invite-scene")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            // The whole window is the scene; nothing under it can be pressed.
            let _ = ui.allocate_exact_size(screen.size(), Sense::click());
            let painter = ui.painter().clone();
            // The room goes dark: this is a scene of its own, not a card over the page.
            painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 7, 11, (255.0 * veil_t) as u8));

            // The light: a wide soft cone, a tighter bright one inside it, and where it lands.
            let top = pos2(cx, screen.top() - 30.0);
            let glow = lamp_t * veil_t;
            let wide = egui::lerp(60.0..=300.0, open_t) * scale;
            cone(&painter, top, 26.0 * scale, floor_y + 40.0 * scale, wide, 0.20 * glow, 0.05 * glow);
            cone(&painter, top, 12.0 * scale, floor_y, wide * 0.55, 0.30 * glow, 0.07 * glow);
            pool(&painter, pos2(cx, floor_y), vec2(wide * 0.95, 30.0 * scale), LIGHT, 0.30 * glow * open_t);
            pool(&painter, pos2(cx, floor_y), vec2(wide * 0.5, 14.0 * scale), color::AMBER, 0.30 * glow * open_t);
            // The lamp itself, at the top edge.
            pool(&painter, pos2(cx, screen.top()), vec2(120.0 * scale, 46.0 * scale), LIGHT, 0.55 * glow);
            painter.rect_filled(Rect::from_center_size(pos2(cx, screen.top() + 3.0), vec2(74.0 * scale, 6.0)), 3.0, lit(LIGHT, glow));

            // Dust drifting through the beam.
            if !reduced {
                for i in 0..22 {
                    let seed = i as f32 * 12.9898;
                    let rnd = |k: f32| ((seed * k).sin() * 43758.547).fract().abs();
                    let fall = (rnd(1.0) + now * (0.012 + rnd(2.0) * 0.02)).fract();
                    let y = egui::lerp(screen.top() + 20.0..=floor_y - 10.0, fall);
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
            let lift = (1.0 - words_t) * 10.0;
            let mut y = floor_y + 58.0 * scale + lift;
            words.text(pos2(cx, y), egui::Align2::CENTER_CENTER, format!("{} is asking you over", call.name), theme::medium(text::BODY + 1.0), color::AMBER);
            y += 44.0 * scale;
            let title = if call.film.is_empty() { "Come and pick a film".to_string() } else { call.film.clone() };
            // Long titles step down a size and wrap, instead of running off the window.
            let size = if title.chars().count() > 34 { text::HEADLINE } else { text::DISPLAY * scale.max(0.8) };
            let galley = words.layout(title, theme::semibold(size), color::WOOL, (screen.width() - 80.0).min(820.0));
            let lines = galley.rows.len().min(2) as f32;
            words.galley(pos2(cx - galley.size().x * 0.5, y - size * 0.6), galley, color::WOOL);
            y += size * 0.62 * lines + 22.0 * scale;
            let with = names(&call.people);
            let line = if with.is_empty() { "Their room is open now".to_string() } else { format!("with {with}") };
            words.text(pos2(cx, y), egui::Align2::CENTER_CENTER, line, theme::body(text::BODY), color::TEXT_2);
            y += 46.0 * scale;

            // Join, or not now.
            let row = Rect::from_center_size(pos2(cx, y + 6.0), vec2(360.0, 46.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
                ui.set_opacity(buttons_t);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let font = theme::medium(text::BUTTON);
                    let w = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x + 32.0;
                    ui.add_space(((row.width() - (w("Not now") + w("Join the room") + 12.0)) / 2.0).max(0.0));
                    if common::button(ui, "Not now", None, Look::Plain, true).on_hover_text("Esc").clicked() {
                        later = true;
                    }
                    if common::button(ui, "Join the room", None, Look::Wool, true).on_hover_text("Enter").clicked() {
                        join = true;
                    }
                });
            });
        });

        if join {
            self.session.answer_calling(true);
        } else if later {
            self.session.answer_calling(false);
        }
    }
}
