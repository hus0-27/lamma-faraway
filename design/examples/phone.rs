//! `cargo run --release --example phone` (upright) or `-- sideways`: the phone watching
//! screens built from `lamma_design::mobile`, over a test film, at phone size.

use eframe::egui;
use eframe::glow::{self, HasContext as _};
use lamma_design::{
    avatar::{AvatarKit, Source},
    glass::{self, Backdrop, GlassBlur, GlassKind},
    icons::{self, Icon},
    identity::{Badge, Character, Face, Identity, Reaction},
    mobile::{insets::Insets, layout, tokens as mt, widgets as mw},
    motion::Motion,
    reactions::Floating,
    theme,
    tokens::{color, radius},
};

fn main() -> eframe::Result {
    let sideways = std::env::args().any(|a| a == "sideways");
    let size = if sideways {
        [780.0, 360.0]
    } else {
        [360.0, 780.0]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Lamma phone",
        options,
        Box::new(move |cc| Ok(Box::new(Phone::new(cc, sideways)))),
    )
}

struct Phone {
    film: glow::Texture,
    film_id: Option<egui::TextureId>,
    blur: GlassBlur,
    avatars: AvatarKit,
    floats: Floating,
    sideways: bool,
    seeded: bool,
}

fn test_film(w: usize, h: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut c = [
                40.0 + 200.0 * fy,
                50.0 + 60.0 * (1.0 - fy),
                120.0 + 80.0 * fx,
            ];
            let d = ((fx - 0.7).powi(2) + ((fy - 0.45) * 0.56).powi(2)).sqrt();
            if d < 0.08 {
                c = [255.0, 236.0, 190.0];
            }
            if fy > 0.7 {
                c = [30.0 + 40.0 * fx, 20.0, 40.0];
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

const ME: Identity = Identity {
    character: Character::Llama,
    badge: Badge::Orange,
    face: Face::Happy,
};
const YACINE: Identity = Identity {
    character: Character::Cat,
    badge: Badge::Orange,
    face: Face::Laugh,
};
const RANIA: Identity = Identity {
    character: Character::Cloud,
    badge: Badge::Blue,
    face: Face::Wow,
};
const AMINE: Identity = Identity {
    character: Character::Penguin,
    badge: Badge::Green,
    face: Face::Sleepy,
};

impl Phone {
    fn new(cc: &eframe::CreationContext<'_>, sideways: bool) -> Self {
        theme::install(&cc.egui_ctx);
        let gl = cc.gl.clone().expect("glow");
        let (w, h) = (1280usize, 720usize);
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
        let blur = GlassBlur::new(gl).expect("blur");
        Self {
            film,
            film_id: None,
            blur,
            avatars: AvatarKit::new(),
            floats: Floating::new(),
            sideways,
            seeded: false,
        }
    }
}

fn uv() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

impl eframe::App for Phone {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.film_id.is_none() {
            self.film_id = Some(frame.register_native_glow_texture(self.film));
            self.blur.texture_id = Some(frame.register_native_glow_texture(self.blur.output()));
            self.avatars.preload(ctx);
        }
        self.blur.update(self.film, [1280, 720]);
        if !self.seeded {
            self.seeded = true;
            for (c, b, r) in [
                (Character::Cat, Badge::Orange, Reaction::Hype),
                (Character::Cloud, Badge::Blue, Reaction::Adore),
                (Character::Llama, Badge::Orange, Reaction::Lol),
            ] {
                let _ = b;
                self.floats.push("", c, None, r); // floating reactions: the face alone, no disc
            }
        }
        let motion = Motion::default();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(color::NIGHT))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let p = ui.painter().clone();
                if self.sideways {
                    let l = layout::sideways(screen, Insets::sideways_default());
                    p.image(self.film_id.unwrap(), l.film, uv(), egui::Color32::WHITE);
                    let bd = Backdrop::film(&self.blur, l.film);
                    glass::paint(&p, l.room_pill, radius::XL, GlassKind::Control, bd);
                    mw::faces(
                        &p,
                        &mut self.avatars,
                        l.room_pill.left_center() + egui::vec2(10.0, -14.0),
                        28.0,
                        &[ME, YACINE, RANIA, AMINE],
                        Some(0),
                    );
                    p.text(
                        l.room_pill.left_center() + egui::vec2(110.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "38 ms · 0.4 s",
                        theme::mono(11.0),
                        color::TEXT_2,
                    );
                    let sync = egui::Rect::from_min_max(
                        l.room_pill.right_top() + egui::vec2(-92.0, 5.0),
                        l.room_pill.right_bottom() - egui::vec2(6.0, 5.0),
                    );
                    let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(sync));
                    mw::button(
                        &mut sui,
                        "Sync",
                        Some(Icon::Sync),
                        mw::Kind::Sync,
                        Some(sync.width()),
                        true,
                    );
                    p.text(
                        l.top_bar.left_center() + egui::vec2(56.0, -8.0),
                        egui::Align2::LEFT_CENTER,
                        "Harbour Lights",
                        theme::semibold(16.0),
                        color::WOOL,
                    );
                    p.text(
                        l.top_bar.left_center() + egui::vec2(56.0, 10.0),
                        egui::Align2::LEFT_CENTER,
                        "S1 · E5 · Glass Tower",
                        theme::body(12.0),
                        color::TEXT_2,
                    );
                    let back = egui::Rect::from_min_size(l.top_bar.min, egui::Vec2::splat(44.0));
                    glass::paint(&p, back, radius::PILL, GlassKind::Control, bd);
                    icons::paint(&p, back.shrink(11.0), Icon::Close, color::WOOL);
                    // seek
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(l.seek_row.left() + 50.0, l.seek_row.center().y - 2.0),
                            egui::pos2(l.seek_row.right() - 50.0, l.seek_row.center().y + 2.0),
                        ),
                        2.0,
                        color::WHITE_16,
                    );
                    let mut dui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(l.dock)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    dui.spacing_mut().item_spacing.x = 10.0;
                    mw::icon_button(&mut dui, Icon::Pause, Some(color::AMBER), None);
                    mw::icon_button(&mut dui, Icon::Back10, None, Some(bd));
                    mw::icon_button(&mut dui, Icon::Forward10, None, Some(bd));
                    mw::button(
                        &mut dui,
                        "Skip intro",
                        Some(Icon::SkipIntro),
                        mw::Kind::Secondary,
                        Some(140.0),
                        true,
                    );
                    dui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for i in [Icon::Fit, Icon::Chat, Icon::React, Icon::Subtitles] {
                            mw::icon_button(ui, i, None, Some(bd));
                        }
                    });
                    glass::paint(&p, l.lock, radius::PILL, GlassKind::Control, bd);
                    icons::paint(&p, l.lock.shrink(14.0), Icon::Lock, color::WOOL);
                    mw::seek_ripple(&p, l.right_zone, 20.0, 0.2, &motion);
                    self.floats
                        .paint(&p, l.float_lane, &mut self.avatars, &motion);
                } else {
                    let l = layout::upright(screen, Insets::phone_default());
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            screen.min,
                            egui::pos2(screen.right(), l.film.top()),
                        ),
                        0.0,
                        egui::Color32::BLACK,
                    );
                    p.image(self.film_id.unwrap(), l.film, uv(), egui::Color32::WHITE);
                    let bd = Backdrop::film(&self.blur, l.film);
                    let fc = l.film_controls;
                    p.rect_filled(l.film, 0.0, egui::Color32::from_black_alpha(60));
                    for (r, i) in [(fc.back10, Icon::Back10), (fc.forward10, Icon::Forward10)] {
                        glass::paint(&p, r, radius::PILL, GlassKind::Control, bd);
                        icons::paint(&p, r.shrink(12.0), i, color::WOOL);
                    }
                    p.circle_filled(fc.play.center(), mt::PLAY / 2.0, color::AMBER);
                    self.avatars.paint(
                        &p,
                        fc.play.shrink(10.0),
                        Character::Cat,
                        Face::Laugh,
                        None,
                        Source::Auto,
                        egui::Color32::WHITE,
                    );
                    glass::paint(&p, fc.skip_intro, radius::PILL, GlassKind::Text, bd);
                    p.text(
                        fc.skip_intro.center(),
                        egui::Align2::CENTER_CENTER,
                        "Skip intro",
                        theme::semibold(13.0),
                        color::WOOL,
                    );
                    let rail = egui::Rect::from_min_max(
                        egui::pos2(fc.seek_row.left() + 44.0, fc.seek_row.center().y - 2.0),
                        egui::pos2(fc.seek_row.right() - 80.0, fc.seek_row.center().y + 2.0),
                    );
                    p.rect_filled(rail, 2.0, color::WHITE_16);
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            rail.min,
                            egui::pos2(rail.left() + rail.width() * 0.66, rail.bottom()),
                        ),
                        2.0,
                        color::AMBER,
                    );
                    p.text(
                        fc.seek_row.left_center(),
                        egui::Align2::LEFT_CENTER,
                        "29:44",
                        theme::mono(11.0),
                        color::WOOL,
                    );
                    icons::paint(&p, fc.fullscreen.shrink(6.0), Icon::Fullscreen, color::WOOL);
                    self.floats
                        .paint(&p, fc.float_lane, &mut self.avatars, &motion);
                    // room strip
                    p.hline(
                        l.room_strip.x_range(),
                        l.room_strip.bottom(),
                        egui::Stroke::new(1.0_f32, color::SMOKE),
                    );
                    let f = mw::faces(
                        &p,
                        &mut self.avatars,
                        l.room_strip.left_center() + egui::vec2(16.0, -14.0),
                        28.0,
                        &[ME, YACINE, RANIA, AMINE],
                        Some(0),
                    );
                    p.text(
                        egui::pos2(f.right() + 10.0, l.room_strip.center().y - 8.0),
                        egui::Align2::LEFT_CENTER,
                        "Friday film night",
                        theme::semibold(14.0),
                        color::WOOL,
                    );
                    p.text(
                        egui::pos2(f.right() + 10.0, l.room_strip.center().y + 10.0),
                        egui::Align2::LEFT_CENTER,
                        "38 ms · 0.4 s",
                        theme::mono(11.0),
                        color::TEXT_2,
                    );
                    let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(l.sync_button));
                    mw::button(
                        &mut sui,
                        "Sync",
                        Some(Icon::Sync),
                        mw::Kind::Sync,
                        Some(l.sync_button.width()),
                        true,
                    );
                    // thread
                    let mut y = l.thread.top() + 12.0;
                    p.text(
                        egui::pos2(l.thread.left() + 16.0, y),
                        egui::Align2::LEFT_TOP,
                        "Harbour Lights",
                        theme::semibold(mt::text::TITLE),
                        color::WOOL,
                    );
                    p.text(
                        egui::pos2(l.thread.left() + 16.0, y + 22.0),
                        egui::Align2::LEFT_TOP,
                        "Season 1 · Episode 5 · Glass Tower",
                        theme::body(13.0),
                        color::TEXT_3,
                    );
                    y += 56.0;
                    for (id, n, m, t) in [
                        (YACINE, "Yacine", "no way he opens that door", "29:02"),
                        (RANIA, "Rania", "HE OPENED THE DOOR", "29:20"),
                        (ME, "Hussam", "called it", "29:23"),
                    ] {
                        self.avatars.paint_identity(
                            &p,
                            egui::Rect::from_min_size(
                                egui::pos2(l.thread.left() + 16.0, y),
                                egui::Vec2::splat(30.0),
                            ),
                            &id,
                        );
                        p.text(
                            egui::pos2(l.thread.left() + 56.0, y),
                            egui::Align2::LEFT_TOP,
                            n,
                            theme::semibold(14.0),
                            if n == "Hussam" {
                                color::AMBER
                            } else {
                                color::WOOL
                            },
                        );
                        p.text(
                            egui::pos2(l.thread.right() - 16.0, y),
                            egui::Align2::RIGHT_TOP,
                            t,
                            theme::mono(11.0),
                            color::TEXT_3,
                        );
                        p.text(
                            egui::pos2(l.thread.left() + 56.0, y + 20.0),
                            egui::Align2::LEFT_TOP,
                            m,
                            theme::body(mt::text::BODY),
                            color::WOOL,
                        );
                        y += 58.0;
                    }
                    // tray + composer
                    p.rect_filled(l.tray, 24.0, color::NIGHT_2);
                    p.rect_stroke(
                        l.tray,
                        24.0,
                        egui::Stroke::new(1.0_f32, color::LINE),
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        l.tray.left_top() + egui::vec2(16.0, 16.0),
                        egui::Align2::LEFT_TOP,
                        "Your reactions",
                        theme::semibold(14.0),
                        color::WOOL,
                    );
                    for (i, r) in Reaction::ALL.iter().enumerate() {
                        let cw = (l.tray.width() - 24.0) / 6.0;
                        let c = egui::Rect::from_min_size(
                            l.tray.left_top()
                                + egui::vec2(
                                    12.0 + (i % 6) as f32 * cw,
                                    44.0 + (i / 6) as f32 * 52.0,
                                ),
                            egui::vec2(cw, 48.0),
                        );
                        self.avatars.paint(
                            &p,
                            egui::Rect::from_center_size(c.center(), egui::Vec2::splat(42.0)),
                            Character::Llama,
                            *r,
                            None,
                            Source::Auto,
                            egui::Color32::WHITE,
                        );
                    }
                    p.rect_filled(l.composer, 0.0, color::NIGHT_2);
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(l.react_button));
                    mw::icon_button(&mut c, Icon::React, Some(color::ROSE), None);
                    p.rect_filled(l.message_box, radius::PILL, color::SMOKE);
                    p.text(
                        l.message_box.left_center() + egui::vec2(16.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "Message the room",
                        theme::body(mt::text::BODY),
                        color::TEXT_3,
                    );
                    let mut s = ui.new_child(egui::UiBuilder::new().max_rect(l.send_button));
                    mw::icon_button(&mut s, Icon::Send, Some(color::SMOKE), None);
                }
            });
        ctx.request_repaint();
    }
}
