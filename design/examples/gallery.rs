//! `cargo run --example gallery` — every piece of the design system over a test film.
//! The test film has pure white areas on purpose: the glass must stay readable over them.

use eframe::egui;
use eframe::glow::{self, HasContext as _};
use lamma_design::{
    avatar::{AvatarKit, Source},
    glass::{self, Backdrop, GlassBlur, GlassKind},
    icons::{self, Icon},
    identity::{Badge, Character, Face, Identity, Reaction},
    motion::{self, Motion},
    reactions::{self, Floating},
    theme,
    toast::Toasts,
    tokens::{color, radius, size, space, text},
    widgets::{self, DockButton, Presser},
};
use std::time::Instant;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_icon(lamma_design::logo::window_icon()),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Lamma design gallery",
        options,
        Box::new(|cc| Ok(Box::new(Gallery::new(cc)))),
    )
}

struct Gallery {
    gl: std::sync::Arc<glow::Context>,
    film: glow::Texture,
    film_id: Option<egui::TextureId>,
    film_size: [i32; 2],
    blur: GlassBlur,
    avatars: AvatarKit,
    toasts: Toasts,
    floats: Floating,
    start: Instant,
    motion: Motion,
    seeded: bool,
}

fn test_film(w: usize, h: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            // Dusk sky, a white sun, a white strip near the bottom (worst case for the dock).
            let mut c = [
                40.0 + 200.0 * fy,
                60.0 + 80.0 * (1.0 - fy),
                140.0 + 80.0 * fx,
            ];
            let d = ((fx - 0.72).powi(2) + ((fy - 0.32) * 0.56).powi(2)).sqrt();
            if d < 0.09 {
                c = [255.0, 250.0, 235.0];
            }
            if fy > 0.82 && fy < 0.95 && fx > 0.25 {
                c = [255.0, 255.0, 255.0];
            }
            if fy > 0.6 && ((fx * 18.0).sin() > 0.6) && fy < 0.8 {
                c = [20.0, 30.0, 40.0];
            }
            let i = (y * w + x) * 4;
            px[i] = c[0].min(255.0) as u8;
            px[i + 1] = c[1].min(255.0) as u8;
            px[i + 2] = c[2].min(255.0) as u8;
            px[i + 3] = 255;
        }
    }
    px
}

impl Gallery {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let gl = cc.gl.clone().expect("glow");
        let (w, h) = (1280usize, 760usize);
        let film = unsafe {
            let t = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::SRGB8_ALPHA8 as i32,
                w as i32,
                h as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&test_film(w, h))),
            );
            t
        };
        let blur = GlassBlur::new(gl.clone()).expect("blur");
        Self {
            gl,
            film,
            film_id: None,
            film_size: [w as i32, h as i32],
            blur,
            avatars: AvatarKit::new(),
            toasts: Toasts::new(),
            floats: Floating::new(),
            start: Instant::now(),
            motion: Motion::default(),
            seeded: false,
        }
    }
}

impl eframe::App for Gallery {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.film_id.is_none() {
            self.film_id = Some(frame.register_native_glow_texture(self.film));
            self.blur.texture_id = Some(frame.register_native_glow_texture(self.blur.output()));
        }
        let _ = &self.gl;
        self.blur.update(self.film, self.film_size);
        if !self.seeded {
            self.seeded = true;
            let yacine = Identity {
                character: Character::Cat,
                badge: Badge::Orange,
                face: Face::Laugh,
            };
            self.toasts.about(yacine, "Yacine paused");
            self.toasts
                .error("net", "Lost Rania's connection. Reconnecting…");
            for (i, (c, b, r)) in [
                (Character::Owl, Badge::Blue, Reaction::Lol),
                (Character::Cactus, Badge::Green, Reaction::Hype),
                (Character::Llama, Badge::Pink, Reaction::Adore),
            ]
            .into_iter()
            .enumerate()
            {
                self.floats.push(["Rania", "Amine", ""][i], c, Some(b), r);
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(color::NIGHT))
            .show(ctx, |ui| {
                let video = ui.max_rect();
                let painter = ui.painter().clone();
                painter.image(
                    self.film_id.unwrap(),
                    video,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                let backdrop = Backdrop::film(&self.blur, video);

                // Room pill, top left.
                let pill = egui::Rect::from_min_size(
                    video.min + egui::vec2(space::EDGE, space::EDGE),
                    egui::vec2(330.0, 48.0),
                );
                glass::paint(&painter, pill, radius::XL, GlassKind::Text, backdrop);
                let mut x = pill.left() + 12.0;
                for id in [
                    Identity {
                        character: Character::Llama,
                        badge: Badge::Orange,
                        face: Face::Happy,
                    },
                    Identity {
                        character: Character::Cat,
                        badge: Badge::Pink,
                        face: Face::Laugh,
                    },
                    Identity {
                        character: Character::Cloud,
                        badge: Badge::Blue,
                        face: Face::Happy,
                    },
                    Identity {
                        character: Character::Penguin,
                        badge: Badge::Green,
                        face: Face::Sleepy,
                    },
                ] {
                    self.avatars.paint(
                        &painter,
                        egui::Rect::from_min_size(
                            egui::pos2(x, pill.top() + 10.0),
                            egui::Vec2::splat(size::AVATAR_S),
                        ),
                        id.character,
                        id.face,
                        Some(id.badge),
                        Source::Auto,
                        egui::Color32::WHITE,
                    );
                    x += 24.0;
                }
                painter.text(
                    egui::pos2(x + 12.0, pill.center().y),
                    egui::Align2::LEFT_CENTER,
                    "4 watching",
                    theme::medium(text::SMALL),
                    color::WOOL,
                );
                painter.text(
                    egui::pos2(pill.right() - 14.0, pill.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "38 ms · 0.4 s",
                    theme::mono(text::CAPTION),
                    color::TEXT_2,
                );

                // Chat panel, right, opened with the morph at t=1.
                let panel = egui::Rect::from_min_max(
                    egui::pos2(
                        video.right() - space::EDGE - size::CHAT_W,
                        video.top() + space::EDGE,
                    ),
                    egui::pos2(video.right() - space::EDGE, video.bottom() - 110.0),
                );
                let reveal = motion::chat_reveal(&self.motion, 1.0, egui::Rect::NOTHING, panel);
                glass::paint(
                    &painter,
                    reveal.rect,
                    reveal.corner,
                    GlassKind::Text,
                    backdrop,
                );
                painter.text(
                    panel.left_top() + egui::vec2(20.0, 22.0),
                    egui::Align2::LEFT_TOP,
                    "Chat",
                    theme::semibold(text::TITLE),
                    color::WOOL,
                );
                painter.text(
                    panel.left_top() + egui::vec2(20.0, 50.0),
                    egui::Align2::LEFT_TOP,
                    "4 watching, chat not saved",
                    theme::body(text::SMALL),
                    color::TEXT_2,
                );
                let mut y = panel.top() + 96.0;
                for (id, name, msg, t) in [
                    (
                        Identity {
                            character: Character::Cat,
                            badge: Badge::Pink,
                            face: Face::Laugh,
                        },
                        "Yacine",
                        "no way he opens that door",
                        "1:02:14",
                    ),
                    (
                        Identity {
                            character: Character::Cloud,
                            badge: Badge::Blue,
                            face: Face::Wow,
                        },
                        "Rania",
                        "HE OPENED THE DOOR",
                        "1:02:31",
                    ),
                    (
                        Identity {
                            character: Character::Llama,
                            badge: Badge::Orange,
                            face: Face::Happy,
                        },
                        "You",
                        "called it",
                        "1:02:33",
                    ),
                ] {
                    self.avatars.paint(
                        &painter,
                        egui::Rect::from_min_size(
                            egui::pos2(panel.left() + 20.0, y),
                            egui::Vec2::splat(size::AVATAR_S),
                        ),
                        id.character,
                        id.face,
                        Some(id.badge),
                        Source::Auto,
                        egui::Color32::WHITE,
                    );
                    painter.text(
                        egui::pos2(panel.left() + 58.0, y),
                        egui::Align2::LEFT_TOP,
                        name,
                        theme::medium(text::SMALL),
                        color::WOOL,
                    );
                    painter.text(
                        egui::pos2(panel.right() - 20.0, y),
                        egui::Align2::RIGHT_TOP,
                        t,
                        theme::mono(text::CAPTION),
                        color::TEXT_3,
                    );
                    painter.text(
                        egui::pos2(panel.left() + 58.0, y + 20.0),
                        egui::Align2::LEFT_TOP,
                        msg,
                        theme::body(text::BODY),
                        color::WOOL,
                    );
                    y += 62.0;
                }

                // Avatars row (art and drawn), over the film.
                let row = egui::Rect::from_min_size(
                    egui::pos2(video.left() + space::EDGE, video.top() + 90.0),
                    egui::vec2(560.0, 230.0),
                );
                glass::paint(&painter, row, radius::PANEL, GlassKind::Text, backdrop);
                for (i, c) in Character::ALL.iter().enumerate() {
                    let (col, r) = (i % 10, i / 10);
                    let rect = egui::Rect::from_min_size(
                        row.min + egui::vec2(16.0 + col as f32 * 53.0, 16.0 + r as f32 * 56.0),
                        egui::Vec2::splat(48.0),
                    );
                    self.avatars.paint(
                        &painter,
                        rect,
                        *c,
                        Reaction::ALL[i % 12],
                        None,
                        Source::Auto,
                        egui::Color32::WHITE,
                    );
                }
                for (i, c) in Character::ALL.iter().enumerate() {
                    let rect = egui::Rect::from_min_size(
                        row.min + egui::vec2(16.0 + i as f32 * 26.0, 140.0),
                        egui::Vec2::splat(22.0),
                    );
                    self.avatars.paint(
                        &painter,
                        rect,
                        *c,
                        Face::Happy,
                        None,
                        Source::Auto,
                        egui::Color32::WHITE,
                    );
                }
                for (i, ic) in [
                    Icon::Play,
                    Icon::Pause,
                    Icon::Back10,
                    Icon::Forward10,
                    Icon::Volume,
                    Icon::Mute,
                    Icon::Subtitles,
                    Icon::Sync,
                    Icon::React,
                    Icon::Chat,
                    Icon::Fullscreen,
                    Icon::ExitFullscreen,
                    Icon::Settings,
                    Icon::History,
                    Icon::Close,
                    Icon::Send,
                    Icon::Plus,
                    Icon::Film,
                    Icon::Leave,
                    Icon::Check,
                    Icon::Copy,
                ]
                .iter()
                .enumerate()
                {
                    icons::paint(
                        &painter,
                        egui::Rect::from_min_size(
                            row.min + egui::vec2(16.0 + i as f32 * 25.0, 180.0),
                            egui::Vec2::splat(20.0),
                        ),
                        *ic,
                        color::WOOL,
                    );
                }

                // Dock.
                let dock = egui::Rect::from_center_size(
                    egui::pos2(
                        video.center().x - 190.0,
                        video.bottom() - space::EDGE - size::DOCK_H / 2.0,
                    ),
                    egui::vec2(560.0, size::DOCK_H),
                );
                glass::paint(&painter, dock, radius::XL, GlassKind::Control, backdrop);
                let mut dock_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(dock.shrink(10.0))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let yacine = Identity {
                    character: Character::Cat,
                    badge: Badge::Orange,
                    face: Face::Laugh,
                };
                let age = self.start.elapsed().as_secs_f32().min(1.0);
                widgets::play_button(
                    &mut dock_ui,
                    &mut self.avatars,
                    true,
                    backdrop,
                    1.0,
                    Some(Presser {
                        identity: &yacine,
                        name: "Yacine",
                        alpha: 1.0,
                        age_secs: age,
                    }),
                );
                for (ic, tip, acc, on) in [
                    (Icon::Back10, "Back 10 s", widgets::Accent::None, false),
                    (Icon::Forward10, "Ahead 10 s", widgets::Accent::None, false),
                    (Icon::Sync, "Sync now", widgets::Accent::Teal, false),
                    (Icon::Volume, "Mute", widgets::Accent::None, false),
                    (Icon::Subtitles, "Subtitles", widgets::Accent::None, false),
                    (Icon::React, "Reactions", widgets::Accent::Rose, true),
                    (Icon::Chat, "Chat", widgets::Accent::Wool, true),
                    (
                        Icon::Fullscreen,
                        "Full screen",
                        widgets::Accent::None,
                        false,
                    ),
                ] {
                    DockButton::new(ic, tip, backdrop)
                        .accent(acc, on)
                        .show(&mut dock_ui, &mut self.avatars);
                }

                // Tray above the reaction button.
                let tray_at = egui::Rect::from_min_size(
                    egui::pos2(dock.left() + 30.0, dock.top() - 150.0),
                    egui::vec2(380.0, 140.0),
                );
                let mut tray_ui = ui.new_child(egui::UiBuilder::new().max_rect(tray_at));
                reactions::tray(
                    &mut tray_ui,
                    &mut self.avatars,
                    Character::Llama,
                    backdrop,
                    1.0,
                );

                // Floating reactions and toasts.
                let lane = egui::Rect::from_min_max(
                    egui::pos2(dock.right() + 20.0, video.top() + 200.0),
                    egui::pos2(dock.right() + 220.0, dock.bottom()),
                );
                self.floats
                    .paint(&painter, lane, &mut self.avatars, &self.motion);
                if self.floats.is_empty() {
                    self.seeded = false;
                }
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(video.left() + 620.0, video.top() + 90.0),
                        egui::vec2(64.0, 64.0),
                    ),
                    radius::M,
                    color::AMBER,
                );
                let mut logo = lamma_design::logo::Logo::default();
                logo.paint(
                    ctx,
                    &painter,
                    egui::Rect::from_min_size(
                        egui::pos2(video.left() + 700.0, video.top() + 80.0),
                        egui::vec2(84.0, 84.0),
                    ),
                );
            });
        self.toasts.show(
            ctx,
            egui::pos2(
                ctx.screen_rect().center().x - 190.0,
                ctx.screen_rect().bottom() - 180.0,
            ),
            Backdrop::film(&self.blur, ctx.screen_rect()),
            &self.motion,
            &mut self.avatars,
        );
        ctx.request_repaint();
    }
}
