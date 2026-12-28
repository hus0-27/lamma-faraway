//! The room before the film: what we're watching, the room's settings, the
//! seats, and the ready button.

use crate::ld::icons::{self, Icon};
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common::{self as common, Look};
use crate::{Act, App, Link, Page, clock, media};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::time::{Duration, Instant};

/// Cards over the lobby's backdrop: Night 2, a little see-through.
const SURFACE: Color32 = Color32::from_rgba_premultiplied(19, 16, 24, 220);

pub(crate) fn runtime(minutes: u32) -> String {
    if minutes >= 60 { format!("{} h {:02} min", minutes / 60, minutes % 60) } else { format!("{minutes} min") }
}

impl App {
    /// Facts read from the open file, for the chips under the title.
    fn film_facts(&self) -> Vec<String> {
        let mut facts = Vec::new();
        if let Some(movie) = &self.movie {
            if !movie.year.is_empty() {
                facts.push(movie.year.clone());
            }
            if movie.runtime > 0 {
                facts.push(runtime(movie.runtime));
            }
        }
        let (Some(p), Some(file)) = (&self.player, &self.file) else { return facts };
        if self.movie.as_ref().is_none_or(|m| m.runtime == 0) && self.my_duration() > 0.0 {
            facts.push(runtime((self.my_duration() / 60.0).round() as u32));
        }
        if let (Ok(w), Ok(h)) = (p.mpv.get_property::<i64>("width"), p.mpv.get_property::<i64>("height")) {
            facts.push(format!("{w} × {h}"));
        }
        if let Some(codec) = p.get_string("video-format") {
            facts.push(codec.to_uppercase());
        }
        let audio = p.audio_tracks();
        if let Some(on) = audio.iter().find(|t| t.2) {
            facts.push(if audio.len() > 1 { format!("Audio {} · {} tracks", on.1, audio.len()) } else { format!("Audio {}", on.1) });
        }
        let subs = p.sub_tracks().len();
        if subs > 0 {
            facts.push(format!("Subtitles · {subs}"));
        }
        let kind = std::path::Path::new(&file.name).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
        facts.push(format!("{kind} · {}", media::size_text(file.size)).trim_start_matches(" · ").to_string());
        facts
    }

    /// Your copy of the film: the file, its state, Fetch and Change. Returns (choose, fetch).
    /// While getting films from friends is locked, Fetch is dimmed and only says so.
    fn copy_row(&mut self, ui: &mut Ui, offer: &Option<(crate::net::FileInfo, Vec<(String, String)>)>) -> (bool, bool) {
        let locked = self.locked_film();
        let mut choose = false;
        let mut fetch = false;
        let have = self.file.is_some();
        let zone = egui::Frame::new().fill(if have { Color32::from_rgba_unmultiplied(0x2A, 0x20, 0x16, 224) } else { SURFACE }).corner_radius(radius::XL).inner_margin(egui::Margin::same(16));
        let drawn = zone.show(ui, |ui| {
            ui.set_width(ui.available_width() - 32.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                ui.painter().rect_filled(tile, radius::M, color::AMBER_SOFT);
                icons::paint(ui.painter(), Rect::from_center_size(tile.center(), Vec2::splat(24.0)), Icon::Film, color::AMBER);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    choose = common::button(ui, if have { "Change film" } else { "Choose film" }, None, if have || offer.is_some() { Look::Plain } else { Look::Amber }, true).clicked();
                    if let (Some((info, from)), true) = (&offer, self.fetch.as_ref().is_none_or(|f| f.finished)) {
                        let names: Vec<&str> = from.iter().map(|(_, name)| name.as_str()).collect();
                        let words = format!("Fetch from {}", names.join(" and "));
                        if common::button(ui, &words, None, Look::Amber, true).on_hover_text(format!("Get the film from your friends ({}). It plays as it arrives, in the original quality.", media::size_text(info.size))).clicked() {
                            fetch = true;
                        }
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add_space(4.0);
                        match &self.file {
                            Some(f) => {
                                ui.add(egui::Label::new(egui::RichText::new(&f.name).font(theme::mono(text::BODY)).color(color::WOOL)).truncate());
                            }
                            None => {
                                common::label(ui, "You have no copy yet", theme::medium(text::BODY), color::WOOL);
                            }
                        }
                        let status = match (&self.file, self.fetch.as_ref().filter(|f| !f.finished)) {
                            (_, Some(f)) => {
                                let (done, total) = f.download.progress();
                                let from = f.providers.lock().unwrap().len();
                                let pace = match (from, f.download.speed()) {
                                    (0, _) => "waiting for a friend who has it".to_string(),
                                    (_, speed) => format!("{:.1} MB/s from {from} friend{}", (speed / 1e6).max(0.0) + 0.0, if from == 1 { "" } else { "s" }),
                                };
                                ui.ctx().request_repaint_after(Duration::from_millis(400));
                                format!("Fetching {} of {} · {pace} · {}", media::size_text(done), media::size_text(total), if f.download.playable() { "enough has arrived to start" } else { "you can be ready once the beginning arrives" })
                            }
                            (Some(f), None) => {
                                let length = if self.my_duration() > 0.0 { format!(" · {}", clock(self.my_duration())) } else { String::new() };
                                let giving: Vec<String> = self.sending_to.iter().filter_map(|id| self.members.get(id)).filter(|m| m.file.as_ref().is_some_and(|f| f.fetching.is_some())).map(|m| m.name.clone()).collect();
                                let giving = if giving.is_empty() { String::new() } else { format!(" · {} is getting it from you in original quality", giving.join(" and ")) };
                                format!("You have it{length} · {}{giving} · drop another film here to switch", media::size_text(f.size))
                            }
                            (None, None) if locked.is_some() => {
                                let names: Vec<&str> = locked.iter().flat_map(|(_, from)| from).map(|(_, name)| name.as_str()).collect();
                                format!("{} {} the film. To watch together, choose your own copy of it, or drop it here.", names.join(" and "), if names.len() == 1 { "has" } else { "have" })
                            }
                            (None, None) if offer.is_some() => "A friend can send it to you in original quality, or choose your own copy.".to_string(),
                            (None, None) => "Choose your copy, or drop a film here. Everyone plays their own file.".to_string(),
                        };
                        ui.add(egui::Label::new(egui::RichText::new(status).font(theme::body(text::SMALL)).color(color::TEXT_2)).wrap());
                        if let Some(f) = self.fetch.as_ref().filter(|f| !f.finished) {
                            let (done, total) = f.download.progress();
                            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                            ui.painter().rect_filled(bar, 2.0, color::WHITE_16);
                            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done as f32 / total.max(1) as f32, 4.0)), 2.0, color::AMBER);
                        }
                        if locked.is_some() {
                            ui.add_space(5.0);
                            fetch |= common::locked_button(ui, "Fetch from a friend").clicked();
                        }
                        if let Some(sub) = &self.subtitle {
                            common::label(ui, format!("Subtitles for everyone: {} (from {})", sub.name, sub.from), theme::body(text::SMALL), color::TEAL);
                        }
                    });
                });
            });
        });
        common::dashed(ui.painter(), drawn.response.rect, 20.0, Stroke::new(1.0_f32, if have { color::AMBER.gamma_multiply(0.7) } else { color::LINE }));
        (choose, fetch)
    }

    /// The poster: deep shadow, floating a little, lifting under the pointer, with a slow
    /// band of light sweeping across it now and then.
    fn paint_poster(&mut self, ui: &Ui, slot: Rect, response: &egui::Response) {
        let ctx = ui.ctx();
        let seconds = self.art_clock();
        let hover = ctx.animate_bool_with_time(response.id.with("h"), response.hovered(), 0.25);
        let float = if self.motion.reduced { 0.0 } else { (seconds * std::f32::consts::TAU / 6.0).sin() * 3.0 };
        let frame = Rect::from_center_size(slot.center() - vec2(0.0, float + 6.0 * hover), slot.size() * (1.0 + 0.02 * hover));
        self.poster_spot = Some(frame);
        let painter = ui.painter();
        let shadow = egui::epaint::Shadow { offset: [0, (24.0 + 10.0 * hover) as i8], blur: (60.0 + 16.0 * hover) as u8, spread: 0, color: Color32::from_black_alpha(150) };
        painter.add(shadow.as_shape(frame, radius::L));
        painter.rect_filled(frame, radius::L, color::NIGHT_2);
        match &self.poster {
            Some((_, texture)) => {
                painter.add(egui::epaint::RectShape::filled(frame, radius::L, Color32::WHITE).with_texture(texture.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
            }
            None => {
                // No poster: the film's initial over a warm dusk, like the canvas's placeholder.
                crate::art::gradient(painter, frame, &[(0.0, Color32::from_rgb(0x15, 0x12, 0x36)), (0.55, Color32::from_rgb(0x6B, 0x34, 0x78)), (0.8, Color32::from_rgb(0xEC, 0x7A, 0x4C)), (1.0, Color32::from_rgb(0xFF, 0xC2, 0x66))], false);
                icons::paint(painter, Rect::from_center_size(frame.center() - vec2(0.0, frame.height() * 0.12), Vec2::splat(44.0)), Icon::Film, color::WOOL.gamma_multiply(0.8));
                if self.looking_up.is_some_and(|at| at.elapsed().as_secs() < 12) {
                    // The poster is on its way: a soft light keeps passing over the place.
                    common::shimmer(painter, frame, radius::L, seconds, self.motion.reduced);
                }
            }
        }
        // The sweep: every 7 s, a soft diagonal band of light crosses the poster.
        let sweep = if self.motion.reduced { 2.0 } else { (seconds % 7.0) / 1.4 };
        if sweep < 1.0 {
            let x = frame.left() - frame.width() * 0.5 + sweep * frame.width() * 2.0;
            let band = |dx: f32, dy: f32| pos2(x + dx, frame.top() + dy);
            let mut mesh = egui::Mesh::default();
            let (w, h, lift) = (frame.width() * 0.22, frame.height(), frame.height() * 0.35);
            let light = Color32::from_white_alpha(38);
            for (dx, colour) in [(-w, Color32::TRANSPARENT), (0.0, light), (w, Color32::TRANSPARENT)] {
                mesh.colored_vertex(band(dx + lift, 0.0), colour);
                mesh.colored_vertex(band(dx - lift, h), colour);
            }
            for i in [0u32, 2] {
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 2, i + 3);
            }
            ui.painter().with_clip_rect(frame.shrink(1.0)).add(mesh);
        }
        painter.rect_stroke(frame, radius::L, Stroke::new(1.0_f32, Color32::from_white_alpha(36)), StrokeKind::Inside);
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    pub(crate) fn lobby_screen(&mut self, ctx: &egui::Context) {
        // The backdrop goes under every panel, the chat included.
        let still = self.backdrop.as_ref().map(|(_, texture)| texture.clone());
        let painter = ctx.layer_painter(egui::LayerId::background());
        let covered = self.greeting();
        self.art.lobby_backdrop(&painter, ctx.screen_rect(), still.as_ref(), covered, self.motion.reduced);
        self.chat_side_panel(ctx, self.chat_open, false);
        let fade = self.fade_in();
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            ui.multiply_opacity(fade);
            common::page(ui, 1400.0, |ui| {
                // A click beside the buttons closes the chat. Inside the page: one too long for the
                // window can be dragged, and that would take the clicks from anything under it.
                let ground = ui.interact(ui.clip_rect(), egui::Id::new("lobby-ground"), Sense::CLICK);
                self.lobby(ui);
                if ground.clicked() && self.press_free {
                    self.chat_open = false;
                }
            });
        });
        self.lobby_line(ctx, fade);
        self.film_going_back(ctx);
    }

    /// Leaving the film for the lobby: the picture shrinks back into the poster it came from.
    fn film_going_back(&mut self, ctx: &egui::Context) {
        let Some(since) = self.film_return else { return };
        let t = since.elapsed().as_secs_f32() / 0.55;
        let (Some(p), Some(to)) = (&self.player, self.poster_spot) else {
            self.film_return = None;
            return;
        };
        if t >= 1.0 {
            self.film_return = None;
            return;
        }
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        let aspect = p.get_f64("video-params/aspect").filter(|a| *a > 0.1).map_or(16.0 / 9.0, |a| a as f32);
        let from = Rect::from_center_size(screen.center(), if screen.width() / screen.height() > aspect { vec2(screen.height() * aspect, screen.height()) } else { vec2(screen.width(), screen.width() / aspect) });
        let e = crate::ld::motion::ease_out_cubic(t);
        let shown = Rect::from_min_max(from.min + (to.min - from.min) * e, from.max + (to.max - from.max) * e);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("film-back")));
        let alpha = 1.0 - ((t - 0.6) / 0.4).clamp(0.0, 1.0);
        painter.rect_filled(screen, 0.0, Color32::BLACK.gamma_multiply(0.85 * (1.0 - e)));
        let uv = crate::ui_player::cover_uv(shown.size(), aspect);
        painter.add(egui::epaint::RectShape::filled(shown, egui::CornerRadius::same((f32::from(radius::L.nw) * e) as u8), Color32::WHITE.gamma_multiply(alpha)).with_texture(p.texture_id, uv));
    }

    /// Along the bottom edge of the window: how far into the film the room is, with the
    /// moments pinned to it and a tick for every saved chat line.
    fn lobby_line(&mut self, ctx: &egui::Context, fade: f32) {
        let duration = self.my_duration();
        if self.file.is_none() || duration <= 0.0 {
            return;
        }
        let mine = self.pending_seek.or(self.my_position()).unwrap_or(0.0);
        let position = self.start_at.unwrap_or_else(|| self.members.values().filter(|m| m.fresh()).filter_map(|m| m.position).fold(mine, f64::max)).clamp(0.0, duration);
        let screen = ctx.screen_rect();
        let x_of = |seconds: f64| screen.left() + screen.width() * (seconds / duration).clamp(0.0, 1.0) as f32;
        let strip = Rect::from_min_max(pos2(screen.left(), screen.bottom() - 22.0), screen.max);
        let area = egui::Area::new(egui::Id::new("lobby-line")).order(egui::Order::Middle).fixed_pos(strip.min).constrain(false);
        area.show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(strip.size(), Sense::hover());
            let near = ctx.animate_bool_with_time(response.id.with("h"), response.hovered(), 0.14);
            let painter = ui.painter();
            let thick = 3.0 + 2.0 * near;
            let line = Rect::from_min_max(pos2(screen.left(), screen.bottom() - thick), screen.max);
            painter.rect_filled(line, 0.0, color::WHITE_16.gamma_multiply(fade));
            let end = x_of(position);
            // A film still arriving: each fetcher's colour fills the line as their copy comes in.
            let fills = self.fetch_fills();
            if !fills.is_empty() {
                let thick = 5.0 + 2.0 * near;
                common::fetch_fills(painter, screen.left(), screen.right(), screen.bottom() - thick / 2.0, thick, &fills, self.started.elapsed().as_secs_f32(), fade, self.motion.reduced);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            painter.rect_filled(Rect::from_min_max(line.min, pos2(end, line.bottom())), 0.0, color::AMBER.gamma_multiply(fade));
            // A tick for each saved chat line, then the moments above them.
            for message in self.messages.iter().take(400) {
                let x = x_of(message.movie_time);
                painter.rect_filled(Rect::from_min_max(pos2(x - 0.75, line.top() - 5.0), pos2(x + 0.75, line.top() - 1.0)), 0.0, color::WOOL.gamma_multiply(0.5 * fade));
            }
            for moment in &self.moments {
                let c = pos2(x_of(moment.at), line.top() - 7.0 - 1.5 * near);
                painter.circle_filled(c, 5.0 + near, color::NIGHT.gamma_multiply(fade));
                painter.circle_filled(c, 3.5 + near, color::AMBER.gamma_multiply(fade));
            }
            // Where each person last left the film: their face on the line.
            let mut avatars = std::mem::take(&mut self.avatars);
            for place in &self.last_places {
                let x = x_of(place.at);
                // Beads on the line itself, so they keep clear of the page above.
                let side = 15.0 + 7.0 * near;
                let face = Rect::from_center_size(pos2(x, screen.bottom() - 9.0 - 3.0 * near), Vec2::splat(side));
                painter.circle_filled(face.center(), side / 2.0 + 1.5, color::NIGHT.gamma_multiply(fade));
                avatars.paint(painter, face, place.identity.character, place.identity.face, None, crate::ld::avatar::Source::Auto, Color32::WHITE.gamma_multiply(fade));
            }
            self.avatars = avatars;
            if position > 1.0 {
                // Where the room stopped: a bright head on the line, and the time beside it.
                painter.circle_filled(pos2(end, line.center().y), 4.0 + 1.5 * near, color::AMBER.gamma_multiply(fade));
                let words = painter.layout_no_wrap(clock(position), theme::mono_medium(11.5), color::AMBER);
                let x = (end + 9.0).min(screen.right() - words.size().x - 8.0);
                painter.galley(pos2(x, line.top() - words.size().y - 3.0), words, color::AMBER.gamma_multiply(fade));
            }
            let mut words = if position > 1.0 { format!("The room is at {} of {}", clock(position), clock(duration)) } else { format!("From the start · {}", clock(duration)) };
            if !self.moments.is_empty() {
                words += &format!(" · {} pinned moment{}", self.moments.len(), if self.moments.len() == 1 { "" } else { "s" });
            }
            if !self.messages.is_empty() {
                words += &format!(" · {} chat line{}", self.messages.len(), if self.messages.len() == 1 { "" } else { "s" });
            }
            for place in &self.last_places {
                let who = if place.id == self.me { "You".to_string() } else { place.who.clone() };
                words += &format!("\n{who} left at {}", clock(place.at));
            }
            response.on_hover_text_at_pointer(words);
        });
    }

    fn lobby(&mut self, ui: &mut Ui) {
        let mut avatars = std::mem::take(&mut self.avatars);
        let mut act = None;
        let mut choose = false;
        let mut add_subtitle = false;
        let mut add_skips = false;
        let mut leave = false;
        let mut copy = false;
        let mut copy_seat = false;
        let mut toggle_chat = false;
        let mut choose_start = None;
        let mut invite_friend: Option<String> = None;
        let me = self.my_identity();
        let offer = self.fetchable();
        // Someone with connection trouble keeps their seat (greyed): they have not left.
        let others: Vec<(String, crate::Identity)> = self.members.iter().map(|(id, _)| (id.clone(), self.identity_of(id))).collect();
        let in_progress = others.iter().any(|(id, _)| self.members[id].watching);
        let not_ready: Vec<String> = others.iter().map(|(id, _)| &self.members[id]).filter(|m| !m.watching && !(m.ready && m.file.is_some())).map(|m| m.name.clone()).collect();
        let enough = self.fetch.as_ref().is_none_or(|f| f.finished || f.download.playable());
        let can_ready = self.file.is_some() && enough;
        let width = ui.available_width();
        // On a short window the lobby tightens up so the seats stay in view.
        let compact = ui.ctx().screen_rect().height() < 880.0;
        let gap = if compact { 18.0 } else { 28.0 };

        // --- Top row ---
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            leave = common::leave_button(ui, self.motion.reduced).clicked();
            if let Link::InRoom { invite } = &self.link {
                let copied_at = self.copied_at(0);
                let code: String = invite.chars().take(4).chain("…".chars()).chain(invite.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev()).collect::<String>().to_uppercase();
                let words = ui.painter().layout_no_wrap(code, theme::mono_medium(text::BODY), color::WOOL);
                let action = ui.painter().layout_no_wrap("Copy invite".to_owned(), theme::medium(text::BUTTON), color::AMBER);
                let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + action.size().x + 44.0, 44.0), Sense::click());
                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                ui.painter().rect_filled(rect, radius::M, SURFACE);
                ui.painter().rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
                ui.painter().rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
                // While "Copied" shows, the code and "Copy invite" step aside.
                let mut quiet = ui.painter().clone();
                quiet.set_opacity(1.0 - common::copied_amount(copied_at));
                quiet.galley(pos2(rect.left() + 16.0, rect.center().y - words.size().y / 2.0), words.clone(), color::WOOL);
                quiet.galley(pos2(rect.left() + 28.0 + words.size().x, rect.center().y - action.size().y / 2.0), action, color::AMBER);
                common::copied_slide(ui.painter(), rect, radius::M, copied_at, "Copied");
                theme::focus_ring(ui.painter(), rect, radius::M, &response);
                copy = response.on_hover_text("Copy a link to this room. Friends open it, or paste it into Join").clicked();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // The wordmark gives way first when the row gets tight.
                if ui.available_width() > 250.0 {
                    common::label(ui, "Lamma", theme::semibold(18.0), color::WOOL);
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    self.logo.paint(ui.ctx(), ui.painter(), mark);
                    ui.add_space(12.0);
                }
                let chat = common::toggle_icon_button(ui, Icon::Chat, self.chat_open, "Chat (C)");
                if self.unread > 0 && !self.chat_open {
                    let badge = chat.rect.right_top() + vec2(-3.0, 3.0);
                    ui.painter().circle_filled(badge, 10.0, color::AMBER);
                    ui.painter().text(badge, egui::Align2::CENTER_CENTER, self.unread.min(99).to_string(), theme::mono_medium(11.0), color::INK);
                }
                toggle_chat = chat.clicked();
                if common::settings_button(ui, self.motion.reduced).clicked() {
                    self.page = Page::Settings;
                }
            });
        });
        ui.add_space(gap);

        // --- The film, and the room's settings ---
        // Side by side on a wide window; on a narrow one (a small window, or the chat open) the
        // room's settings go under the film so nothing has to squeeze.
        let narrow = width < 860.0;
        let side = if narrow { width } else { 380.0_f32.min(width * 0.42) };
        let main = if narrow { width } else { width - side - 32.0 };
        // Beside a tall poster there is room for your copy too; on a narrow window it goes below.
        let poster_w = if main < 560.0 { 150.0 } else if compact { 210.0 } else { 260.0 };
        let copy_beside = main - poster_w - 28.0 >= 470.0;
        ui.with_layout(if narrow { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Min) }, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.allocate_ui_with_layout(vec2(main, 10.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(main);
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let shown = self.file.as_ref().map(|f| f.name.clone()).or_else(|| others.iter().find_map(|(id, _)| self.members[id].file.as_ref().map(|f| f.name.clone())));
                let title = self.movie.as_ref().map(|m| m.title.clone()).or_else(|| self.episode.as_ref().map(|e| e.show.clone())).or_else(|| shown.as_deref().map(media::title_from_name));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 28.0;
                    let poster = if main < 560.0 { vec2(150.0, 225.0) } else if compact { vec2(210.0, 315.0) } else { vec2(260.0, 390.0) };

                    let (slot, response) = ui.allocate_exact_size(poster, Sense::hover());
                    self.paint_poster(ui, slot, &response);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        match &title {
                            Some(title) => common::clipped(ui, title, theme::semibold(if main < 560.0 { text::HEADLINE } else if compact { 50.0 } else { 60.0 }), color::WOOL, 2),
                            None => common::label(ui, "No film chosen yet", theme::semibold(text::HEADLINE), color::TEXT_3),
                        };
                        if let Some(line) = self.episode_line() {
                            common::clipped(ui, &line, theme::semibold(20.0), color::AMBER, 1);
                        }
                        let facts = self.film_facts();
                        if !facts.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                for fact in &facts {
                                    common::chip(ui, fact);
                                }
                            });
                        }
                        if let Some(movie) = &self.movie {
                            common::clipped(ui, &movie.overview, theme::body(16.0), color::TEXT_2, 4).on_hover_text(&movie.overview);
                        } else if self.looking_up.is_some_and(|at| at.elapsed().as_secs() < 12) {
                            // The details are on their way: their shapes wait in their places.
                            let seconds = self.art_clock();
                            let reduced = self.motion.reduced;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for w in [56.0, 64.0, 82.0] {
                                    let (chip, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                                    common::shimmer(ui.painter(), chip, radius::XS, seconds, reduced);
                                }
                            });
                            for w in [0.92_f32, 0.84, 0.6] {
                                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width() * w, 13.0), Sense::hover());
                                common::shimmer(ui.painter(), line, 6.5, seconds, reduced);
                            }
                        } else if self.file.is_some() {
                            common::label(ui, "Read from the file.", theme::body(text::SMALL), color::TEXT_3);
                        }
                        ui.add_space(6.0);

                        if copy_beside {
                            let (c, f) = self.copy_row(ui, &offer);
                            choose |= c;
                            if f {
                                act = Some(Act::Fetch);
                            }
                        }
                    });
                });
                if !copy_beside {
                    ui.add_space(gap - 4.0);
                    let (c, f) = self.copy_row(ui, &offer);
                    choose |= c;
                    if f {
                        act = Some(Act::Fetch);
                    }
                }
            });
            ui.add_space(if narrow { gap } else { 32.0 });
            ui.allocate_ui_with_layout(vec2(side, 10.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                common::card().fill(SURFACE).show(ui, |ui| {
                    ui.set_width(side - 50.0);
                    (add_subtitle, add_skips) = self.room_card(ui);
                });
            });
        });
        ui.add_space(gap);

        // --- Seats ---
        let ready_count = others.iter().filter(|(id, _)| self.members[id].ready).count() + usize::from(self.ready);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            common::label(ui, "Seats", theme::semibold(18.0), color::WOOL);
            common::label(ui, format!("{ready_count} of {} ready", others.len() + 1), theme::mono(text::SMALL), color::TEXT_2);
            common::label(ui, if in_progress { "The film is already playing. Join when you like." } else { "Tap your seat when you're set." }, theme::body(text::SMALL), color::TEXT_3);
            // Coming back to a film: start from the earliest place anyone left, so nobody
            // misses a thing.
            if let (Some(point), false) = (self.continue_point(), in_progress) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let chosen = self.start_at.is_some_and(|at| (at - point).abs() < 0.5);
                    let leavers: Vec<crate::Identity> = {
                        let mut places = self.last_places.clone();
                        places.sort_by(|a, b| a.at.total_cmp(&b.at));
                        places.iter().take(4).map(|p| p.identity).collect()
                    };
                    let first = self.last_places.iter().min_by(|a, b| a.at.total_cmp(&b.at)).map(|p| if p.id == self.me { "you".to_string() } else { p.who.clone() }).unwrap_or_default();
                    let words = if chosen { format!("Continuing from {}", clock(point)) } else { format!("Continue from where we left · {}", clock(point)) };
                    let response = continue_pill(ui, &mut avatars, &leavers, &words, chosen, self.motion.reduced);
                    let tip = if chosen { "Press to start from the beginning instead".to_string() } else { format!("Start from {}, where {first} left. Everyone's last place is on the line below.", clock(point)) };
                    if response.on_hover_text(tip).clicked() {
                        choose_start = Some(if chosen { 0.0 } else { point });
                    }
                });
            }
        });
        ui.add_space(6.0);
        {
            // The ready button sits at the right; the seats scroll in what is left.
            let (band, _) = ui.allocate_exact_size(vec2(width, 190.0), Sense::hover());
            {
                let (title, sub, tint) = match (in_progress, self.ready) {
                    (true, _) => ("Join the film", "it is already playing".to_string(), color::AMBER),
                    (false, false) if self.file.is_none() => ("I'm ready", "choose a film first".to_string(), color::LINE),
                    (false, false) if !enough => ("I'm ready", "once the beginning arrives".to_string(), color::LINE),
                    (false, false) if others.is_empty() => ("I'm ready", "starts when a friend joins".to_string(), color::WHITE_16),
                    (false, false) => ("I'm ready", "tap when you are set".to_string(), color::WHITE_16),
                    (false, true) if others.is_empty() => ("Ready", "waiting for a friend to join".to_string(), color::TEAL),
                    (false, true) if not_ready.is_empty() => ("Ready", "starting together".to_string(), color::TEAL),
                    (false, true) => ("Ready", format!("waiting for {}", not_ready.join(", ")), color::TEAL),
                };
                let rect = Rect::from_min_size(pos2(band.right() - 182.0, band.top() + 5.0), Vec2::splat(180.0));
                let response = ui.interact(rect, ui.id().with("ready"), if can_ready { Sense::click() } else { Sense::hover() });
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, can_ready, title));
                let seats_total = others.len() + 1;
                ready_button(ui, &response, ReadyLook {
                    title,
                    sub,
                    tint,
                    can: can_ready,
                    mine: self.ready,
                    playing: in_progress,
                    ready: ready_count,
                    seats: seats_total,
                    reduced: self.motion.reduced,
                });
                if response.clicked() {
                    act = Some(if in_progress { Act::JoinMovie } else { Act::ToggleReady });
                }

                // The ready button's glow reaches past its circle; the seats stop short of it and scroll.
                let seats = Rect::from_min_max(band.min, pos2(band.right() - 236.0, band.bottom()));
                let mut seats_ui = ui.new_child(egui::UiBuilder::new().max_rect(seats).layout(Layout::left_to_right(Align::Min)));
                {
                    let ui = &mut seats_ui;
                    egui::ScrollArea::horizontal().auto_shrink([false, false]).max_height(190.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            // You.
                            let status = if self.ready { ("Ready".to_string(), color::TEAL) } else if !can_ready { ("No film yet".to_string(), color::TEXT_3) } else { ("Tap when set".to_string(), color::TEXT_2) };
                            let arriving = self.arriving();
                            let mine = seat(ui, &mut avatars, &me, &self.name, status, self.ready, None, can_ready && !in_progress, self.screen_since, self.motion.reduced, self.room_host.as_ref() == Some(&self.me), !arriving, false);
                            self.seat_spots.insert(self.me.clone(), Rect::from_center_size(mine.rect.center() - vec2(0.0, 30.0), Vec2::splat(80.0)));
                            if mine.clicked() {
                                act = Some(Act::ToggleReady);
                            }
                            for (id, identity) in &others {
                                let m = &self.session.members[id];
                                let troubled = !m.fresh();
                                let (words, tint) = if troubled { ("Connection trouble".to_string(), color::WARN) } else if m.watching { ("Watching".to_string(), color::TEAL) } else if m.ready && m.file.is_some() { ("Ready".to_string(), color::TEAL) } else { self.copy_check(m.file.as_ref()) };
                                let theirs = seat(ui, &mut avatars, identity, &m.name, (words, tint), (m.ready || m.watching) && !troubled, if troubled { None } else { m.rtt }, false, m.joined, self.motion.reduced, self.room_host.as_ref() == Some(id), !arriving, troubled);
                                self.seat_spots.insert(id.clone(), Rect::from_center_size(theirs.rect.center() - vec2(0.0, 30.0), Vec2::splat(80.0)));
                                theirs.on_hover_text(format!("{}: {}", m.name, self.copy_check(m.file.as_ref()).0));
                            }
                            // An empty seat copies the invite; friends whose Lamma is open sit at its
                            // foot, and pressing one asks them over.
                            let online: Vec<(String, String, crate::Identity)> = self.friends.iter().filter(|f| self.friend_now(&f.id).is_some()).take(4).map(|f| (f.id.clone(), f.name.clone(), f.identity)).collect();
                            let lift = if online.is_empty() { 0.0 } else { 16.0 };
                            let (rect, response) = ui.allocate_exact_size(vec2(160.0, 190.0), Sense::click());
                            let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                            ui.painter().rect_filled(rect, radius::PANEL, Color32::from_rgba_unmultiplied(0x16, 0x13, 0x1C, (120.0 + 80.0 * hover) as u8));
                            common::dashed(ui.painter(), rect, 26.0, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::TEXT_3, hover)));
                            let ring = rect.center() - vec2(0.0, 26.0 + lift + 3.0 * hover);
                            common::dashed(ui.painter(), Rect::from_center_size(ring, Vec2::splat(56.0 + 4.0 * hover)), 28.0 + 2.0 * hover, Stroke::new(1.0_f32, color::TEXT_3.lerp_to_gamma(color::WOOL, hover)));
                            icons::paint(ui.painter(), Rect::from_center_size(ring, Vec2::splat(20.0)), Icon::Plus, color::WOOL);
                            let mut quiet = ui.painter().clone();
                            quiet.set_opacity(1.0 - common::copied_amount(self.copied_at(1)));
                            quiet.text(rect.center() + vec2(0.0, 36.0 - lift), egui::Align2::CENTER_CENTER, "Invite a friend", theme::medium(text::BODY), color::TEXT_2.lerp_to_gamma(color::WOOL, hover));
                            common::copied_slide(ui.painter(), rect, radius::PANEL, self.copied_at(1), "Invite copied");
                            theme::focus_ring(ui.painter(), rect, radius::PANEL, &response);
                            let span = online.len() as f32 * 34.0 - 6.0;
                            for (i, (id, name, identity)) in online.iter().enumerate() {
                                let face = Rect::from_min_size(pos2(rect.center().x - span / 2.0 + 34.0 * i as f32, rect.bottom() - 44.0), Vec2::splat(28.0));
                                let ask = ui.interact(face.expand(2.0), ui.id().with(("ask-friend", id)), Sense::click());
                                let lit = ui.ctx().animate_bool_with_time(ask.id.with("h"), ask.hovered(), 0.12);
                                let shown = face.translate(vec2(0.0, -3.0 * lit)).expand(2.0 * lit);
                                avatars.paint(ui.painter(), shown, identity.character, identity.face, Some(identity.badge), crate::ld::avatar::Source::Auto, Color32::WHITE);
                                crate::ui_friends::online_dot(ui.painter(), shown, Color32::from_rgb(0x16, 0x13, 0x1C));
                                if ask.on_hover_text(format!("Ask {name} over: their Lamma is open")).clicked() {
                                    invite_friend = Some(id.clone());
                                }
                            }
                            copy_seat |= response.on_hover_text("Copy the invite to send to a friend").clicked();
                        });
                    });
                }
            }
        }
        self.avatars = avatars;

        if leave {
            self.leave_room();
        }
        if copy {
            self.copy_invite(0);
        }
        if copy_seat {
            self.copy_invite(1);
        }
        if toggle_chat {
            self.toggle_chat();
        }
        if let Some(at) = choose_start {
            self.choose_start(at);
        }
        if let Some(id) = invite_friend {
            self.invite_friend(&id);
        }
        if choose {
            self.open_dialog();
        }
        if add_subtitle {
            self.subtitle_dialog();
        }
        if add_skips {
            self.skips_dialog();
        }
        if let Some(act) = act {
            self.act(act);
        }
        ui.add_space(gap);
        self.art.tmdb_credit(ui);
        let _ = (Instant::now, Duration::ZERO);
    }

    /// The room's settings in the lobby. Returns which of "add subtitles" and "add a skip
    /// file" were pressed.
    fn room_card(&mut self, ui: &mut Ui) -> (bool, bool) {
        let mut add_subtitle = false;
        let mut add_skips = false;
        ui.horizontal(|ui| {
            common::label(ui, "Room settings", theme::semibold(18.0), color::WOOL);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| common::label(ui, "applies to everyone", theme::body(text::SMALL), color::TEXT_3));
        });
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        let heading = |ui: &mut Ui, words: &str| {
            ui.add_space(8.0);
            common::label(ui, words, theme::body(text::SMALL), color::TEXT_2);
        };

        // Drift and countdown side by side, so the seats stay on screen.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.vertical(|ui| {
                heading(ui, "Drift tolerance");
                if let Some(i) = common::segmented(ui, &["1 s", "2 s", "3 s"], Some(usize::from(self.room.margin.clamp(1, 3)) - 1)) {
                    self.change_room(|r| r.margin = i as u8 + 1);
                }
            });
            ui.vertical(|ui| {
                heading(ui, "Countdown");
                let options = [3u8, 5, 0];
                if let Some(i) = common::segmented(ui, &["3 s", "5 s", "Off"], options.iter().position(|s| *s == self.room.countdown)) {
                    self.change_room(|r| r.countdown = options[i]);
                }
            });
        });
        heading(ui, "Who can play, pause and seek");
        self.controller_choice(ui);

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                common::label(ui, "Save this session", theme::medium(text::BODY), color::WOOL);
                common::label(ui, "Keep the chat with the film", theme::body(text::SMALL), color::TEXT_2);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if common::toggle(ui, self.room.save_chat, "Save this session") {
                    let on = !self.room.save_chat;
                    self.change_room(|r| r.save_chat = on);
                }
            });
        });
        ui.add_space(10.0);
        // Two dashed buttons side by side: subtitles, and a skip file for scenes to pass over.
        let row = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover()).0;
        let half = (row.width() - 10.0) / 2.0;
        for (i, (words, tip)) in [("+ Subtitles for everyone", "Add a subtitle file (.srt, .ass, .vtt) for the whole room"), ("+ Skip file", "Scenes to skip, marked by other people: .mcf (MovieContentFilter) or .skp (VideoSkip)")].into_iter().enumerate() {
            let rect = Rect::from_min_size(row.min + vec2(i as f32 * (half + 10.0), 0.0), vec2(half, 44.0));
            let response = ui.interact(rect, ui.id().with(("room-file", i)), Sense::click()).on_hover_text(tip);
            common::dashed(ui.painter(), rect, 14.0, Stroke::new(1.0_f32, color::TEXT_3));
            let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
            ui.painter().rect_filled(rect, CornerRadius::same(14), color::WHITE_08.gamma_multiply(hover));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, words, theme::medium(text::SMALL), color::WOOL);
            theme::focus_ring(ui.painter(), rect, radius::M, &response);
            if response.clicked() {
                if i == 0 {
                    add_subtitle = true;
                } else {
                    add_skips = true;
                }
            }
        }
        // The skip file the room has, and what it skips (for everyone).
        if let Some(list) = self.skips.clone() {
            ui.add_space(10.0);
            let counts = list.counts();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, kind) in lamma_core::skips::Kind::ALL.into_iter().enumerate() {
                    if counts[i] == 0 {
                        continue;
                    }
                    let on = self.skip_filter.kinds[i];
                    let words = format!("{} · {}", kind.label(), counts[i]);
                    let tip = format!("{} scenes marked in {}. Press to {} them.", counts[i], list.name, if on { "stop skipping" } else { "skip" });
                    if toggle_chip(ui, &words, on).on_hover_text(tip).clicked() {
                        self.change_skip_filter(|f| f.kinds[i] = !on);
                    }
                }
            });
            ui.horizontal(|ui| {
                let level = usize::from(self.skip_filter.from_level.clamp(1, 3)) - 1;
                if let Some(i) = common::segmented(ui, &["All", "Medium+", "Strong"], Some(level)) {
                    self.change_skip_filter(|f| f.from_level = i as u8 + 1);
                }
                // The file may be timed for another copy of the film: shift it to match.
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let words = if self.skip_filter.shift == 0.0 { "Timing".to_string() } else { format!("{:+.0} s", self.skip_filter.shift) };
                    let response = toggle_chip(ui, &words, self.skip_filter.shift != 0.0).on_hover_text("If the file was made for another copy of the film, move its scenes earlier or later");
                    let id = ui.id().with("skip-timing");
                    if response.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(id));
                    }
                    egui::popup::popup_below_widget(ui, id, &response, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                        ui.set_min_width(170.0);
                        ui.horizontal(|ui| {
                            if ui.button("−1 s").clicked() {
                                self.change_skip_filter(|f| f.shift -= 1.0);
                            }
                            common::label(ui, format!("{:+.0} s", self.skip_filter.shift), theme::mono(text::SMALL), color::WOOL);
                            if ui.button("+1 s").clicked() {
                                self.change_skip_filter(|f| f.shift += 1.0);
                            }
                            if ui.button("Reset").clicked() {
                                self.change_skip_filter(|f| f.shift = 0.0);
                            }
                        });
                    });
                });
            });
        }
        (add_subtitle, add_skips)
    }

    /// Everyone, only me, or (shown, not choosable) only someone else.
    pub(crate) fn controller_choice(&mut self, ui: &mut Ui) {
        let everyone = self.room.controller.is_none();
        let only_me = !everyone && (!self.in_room() || self.room.controller.as_deref() == Some(self.me.as_str()));
        let other = (!everyone && !only_me).then(|| self.room.controller.as_ref().and_then(|id| self.members.get(id)).map_or("Only someone else".to_string(), |m| format!("Only {}", m.name)));
        let mut labels = vec!["Everyone", "Only me"];
        if let Some(other) = &other {
            labels.push(other);
        }
        let chosen = if everyone { 0 } else if only_me { 1 } else { 2 };
        if let Some(i) = common::segmented(ui, &labels, Some(chosen)).filter(|i| *i < 2) {
            let me = self.me.clone();
            // Alone, there is no room id yet; remember the wish for the next room.
            self.change_room(|r| r.controller = (i == 1).then(|| if me.is_empty() { "me".to_string() } else { me }));
        }
    }
}

/// One seat in the lobby: face in a ring, name, and how they stand.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
/// What the ready button shows.
struct ReadyLook {
    title: &'static str,
    sub: String,
    tint: Color32,
    can: bool,
    mine: bool,
    playing: bool,
    ready: usize,
    seats: usize,
    reduced: bool,
}

/// Points along a circle from `from` to `to` (radians, 0 at the top, clockwise).
fn arc(center: egui::Pos2, r: f32, from: f32, to: f32) -> Vec<egui::Pos2> {
    let steps = (((to - from).abs() * r / 4.0).ceil() as usize).max(2);
    (0..=steps).map(|i| {
        let a = from + (to - from) * i as f32 / steps as f32;
        center + vec2(a.sin(), -a.cos()) * r
    }).collect()
}

/// A smooth glow inside a circle of radius `r` around `edge_center`: `color` at `hot`,
/// fading to nothing at the rim. One mesh, so there are no bands.
fn radial(painter: &egui::Painter, hot: egui::Pos2, edge_center: egui::Pos2, r: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let rings = 10;
    let sides = 64;
    for ring in 0..=rings {
        let f = ring as f32 / rings as f32;
        let centre = hot + (edge_center - hot) * f;
        let fade = 1.0 - f * f;
        for k in 0..sides {
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(centre + vec2(a.cos(), a.sin()) * r * f, color.gamma_multiply(fade));
        }
    }
    for ring in 0..rings {
        for k in 0..sides {
            let (i0, i1) = (ring * sides + k, ring * sides + (k + 1) % sides);
            let (o0, o1) = (i0 + sides, i1 + sides);
            mesh.add_triangle(i0 as u32, o0 as u32, o1 as u32);
            mesh.add_triangle(i0 as u32, o1 as u32, i1 as u32);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The big round ready button: it breathes while it waits for you, springs under the
/// pointer, bursts when you tap it, and its ring fills seat by seat as everyone gets ready.
fn ready_button(ui: &mut Ui, response: &egui::Response, look: ReadyLook) {
    use crate::ld::motion::{ease_out_back, ease_out_cubic, paint_sparkle};
    use std::f32::consts::TAU;
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let now = ctx.input(|i| i.time) as f32;
    let id = response.id;
    let lit = look.mine || look.playing;
    let a = if look.can { 1.0 } else { 0.5 };
    let hover = ctx.animate_bool_with_time(id.with("h"), response.hovered() && look.can, 0.16);
    let press = ctx.animate_bool_with_time(id.with("p"), response.is_pointer_button_down_on() && look.can, 0.07);
    let on = ctx.animate_bool_with_time(id.with("on"), lit, if look.reduced { 0.1 } else { 0.35 });

    // When your own "ready" changes, remember when: the burst and the tick play from there.
    let changed_at: f32 = ctx.data_mut(|d| {
        let (was, at) = d.get_temp::<(bool, f32)>(id.with("since")).unwrap_or((look.mine, -10.0));
        let at = if was != look.mine { now } else { at };
        d.insert_temp(id.with("since"), (look.mine, at));
        at
    });
    let since = now - changed_at;

    let c = response.rect.center();
    let spring = if look.reduced { 1.0 } else { 1.0 + 0.035 * ease_out_back(hover) - 0.05 * press + 0.06 * (1.0 - ease_out_cubic((since / 0.45).min(1.0))) * f32::from(look.mine) };
    let r = 82.0 * spring;
    let accent = if look.playing { color::AMBER } else if lit { color::TEAL } else { color::AMBER };

    // Waiting for you: soft rings drift out of the button, inviting a tap.
    if look.can && !lit && !look.reduced {
        for k in 0..2 {
            let t = ((now / 2.6 + k as f32 * 0.5) % 1.0).max(0.0);
            let rr = r + 4.0 + 26.0 * ease_out_cubic(t);
            painter.circle_stroke(c, rr, Stroke::new(1.5_f32, accent.gamma_multiply(0.32 * (1.0 - t) * (0.6 + 0.4 * hover))));
        }
    }
    // Glow behind, stronger when lit or hovered.
    for (k, grow) in [22.0_f32, 12.0, 5.0].into_iter().enumerate() {
        let strength = (0.04 + 0.05 * on + 0.04 * hover) * (k as f32 + 1.0) / 3.0;
        painter.circle_filled(c, r + grow, accent.gamma_multiply(strength * a));
    }
    // The face of the button: night, warming toward the accent from the centre out.
    painter.circle_filled(c, r, color::NIGHT_2);
    let warmth = if look.can { 0.16 + 0.10 * hover + 0.18 * on } else { 0.04 };
    radial(&painter, c - vec2(0.0, 12.0), c, r, accent.gamma_multiply(warmth));
    painter.circle_filled(c, r, color::WHITE_08.gamma_multiply(0.6 * hover));
    // A thin highlight on the top edge, like the glass elsewhere.
    painter.line(arc(c, r - 1.5, -0.9, 0.9), Stroke::new(1.0_f32, egui::Color32::from_white_alpha((40.0 * a) as u8)));

    // The ring: one arc per seat, filled for each friend who is ready.
    let ring = r + 9.0;
    let seats = look.seats.max(1);
    let gap = if seats > 1 { 0.16 } else { 0.0 };
    let span = TAU / seats as f32;
    let filled = ctx.animate_value_with_time(id.with("filled"), look.ready as f32, if look.reduced { 0.05 } else { 0.5 });
    for i in 0..seats {
        let from = i as f32 * span + gap / 2.0;
        let to = from + span - gap;
        painter.line(arc(c, ring, from, to), Stroke::new(3.0_f32, color::WHITE_08.gamma_multiply(a * 1.6)));
        let part = (filled - i as f32).clamp(0.0, 1.0);
        if part > 0.0 {
            painter.line(arc(c, ring, from, from + (to - from) * part), Stroke::new(3.5_f32, color::TEAL.gamma_multiply(a)));
        }
    }
    // Ready and waiting for others: a bright comet circles the ring.
    if look.mine && look.ready < seats && !look.reduced {
        let head = now * 1.8 % TAU;
        for k in 0..14 {
            let t = k as f32 / 14.0;
            painter.circle_filled(c + vec2((head - t * 0.9).sin(), -(head - t * 0.9).cos()) * ring, 2.6 * (1.0 - t), color::TEAL.gamma_multiply(1.0 - t));
        }
    }
    painter.circle_stroke(c, r, Stroke::new(if lit { 2.0_f32 } else { 1.2 }, look.tint.gamma_multiply(a)));

    // Icon: a tick that draws itself when you get ready; a play sign while the film runs.
    let icon_c = c - vec2(0.0, 30.0 + 3.0 * ease_out_back(hover).min(1.2));
    if look.playing {
        icons::paint(&painter, Rect::from_center_size(icon_c, Vec2::splat(30.0)), Icon::Play, color::WOOL);
    } else {
        let pts = [vec2(-10.0, 0.5), vec2(-3.5, 7.0), vec2(10.5, -7.5)];
        let draw = if look.mine && !look.reduced { ease_out_cubic(((since - 0.05) / 0.35).clamp(0.0, 1.0)) } else { 1.0 };
        let (l1, l2) = ((pts[1] - pts[0]).length(), (pts[2] - pts[1]).length());
        let len = draw * (l1 + l2);
        let mut line = vec![icon_c + pts[0]];
        if len <= l1 {
            line.push(icon_c + pts[0] + (pts[1] - pts[0]) * (len / l1));
        } else {
            line.push(icon_c + pts[1]);
            line.push(icon_c + pts[1] + (pts[2] - pts[1]) * ((len - l1) / l2));
        }
        let tick = if look.mine { color::TEAL.lerp_to_gamma(color::WOOL, 0.35) } else { color::WOOL.gamma_multiply(a) };
        if look.mine {
            painter.circle_filled(icon_c, 19.0, color::TEAL.gamma_multiply(0.22));
        }
        painter.line(line, Stroke::new(3.0_f32, tick));
    }
    painter.text(c + vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, look.title, theme::semibold(text::TITLE * spring.min(1.04)), color::WOOL.gamma_multiply(a));
    let mut job = egui::text::LayoutJob::simple(look.sub, theme::body(13.0), color::TEXT_2.gamma_multiply(a), 118.0);
    job.halign = egui::Align::Center;
    let sub = painter.layout_job(job);
    painter.galley(pos2(c.x, c.y + 25.0), sub, color::TEXT_2);

    // The burst: a ripple and a ring of sparkles when you become ready.
    if look.mine && since < 0.9 && !look.reduced {
        let t = since / 0.9;
        painter.circle_stroke(c, r + 40.0 * ease_out_cubic(t), Stroke::new(3.0 * (1.0 - t), color::TEAL.gamma_multiply(1.0 - t)));
        for k in 0..10 {
            let angle = k as f32 / 10.0 * TAU + 0.3;
            let dist = r + 10.0 + 42.0 * ease_out_cubic(t);
            let at = c + vec2(angle.sin(), -angle.cos()) * dist;
            let tone = if k % 2 == 0 { color::TEAL } else { color::AMBER };
            paint_sparkle(&painter, at, 6.0 * (1.0 - t), angle + t * 2.0, tone.gamma_multiply(1.0 - t * t));
        }
    }
    if response.has_focus() {
        painter.circle_stroke(c, ring + 6.0, Stroke::new(2.0_f32, color::AMBER));
    }
    if response.hovered() && look.can {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !look.reduced && (look.can || look.mine) {
        ctx.request_repaint();
    }
}

#[allow(clippy::too_many_arguments)]
fn seat(ui: &mut Ui, avatars: &mut crate::ld::avatar::AvatarKit, identity: &crate::Identity, name: &str, status: (String, Color32), ready: bool, ping: Option<f32>, clickable: bool, arrived: Instant, reduced: bool, host: bool, face_shown: bool, troubled: bool) -> egui::Response {
    let (slot, response) = ui.allocate_exact_size(vec2(160.0, 190.0), if clickable { Sense::click() } else { Sense::hover() });
    // A new arrival slides up into their seat, and their character pops in after.
    let age = arrived.elapsed().as_secs_f32();
    let rise = crate::ld::motion::ease_out_cubic(age / 0.42);
    let pop = crate::ld::motion::ease_out_back(((age - 0.12) / 0.4).clamp(0.0, 1.0));
    let (rise, pop) = if reduced { (1.0, 1.0) } else { (rise, pop) };
    if rise < 1.0 || pop < 1.0 {
        ui.ctx().request_repaint();
    }
    let rect = slot.translate(vec2(0.0, (1.0 - rise) * 40.0));
    let mut painter = ui.painter().clone();
    painter.set_opacity(rise);
    let painter = &painter;
    let lit = ui.ctx().animate_bool_with_time(response.id.with("ready"), ready, 0.25);
    let edge = color::WHITE_16.lerp_to_gamma(color::TEAL.gamma_multiply(0.7), lit);
    painter.rect_filled(rect, radius::PANEL, SURFACE);
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && clickable, 0.12);
    painter.rect_filled(rect, radius::PANEL, color::WHITE_08.gamma_multiply(hover));
    painter.rect_stroke(rect, radius::PANEL, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    let centre = rect.center() - vec2(0.0, 30.0 + 3.0 * hover);
    let face = Rect::from_center_size(centre, Vec2::splat(80.0 * (0.4 + 0.6 * pop)));
    if !face_shown {
        // Still walking here from the middle of the screen.
        return response;
    }
    if troubled {
        // Greyed, with the bad-network sign: they dropped but have not left.
        avatars.paint(painter, face, identity.character, identity.face, Some(identity.badge), crate::ld::avatar::Source::Auto, Color32::from_gray(110));
        icons::bad_network(painter, face.right_bottom() - Vec2::splat(9.0), 12.0, 1.0);
    } else {
        avatars.paint_identity(painter, face, identity);
    }
    if host {
        // Whoever started the room wears the crown.
        common::crown(painter, face, pop.clamp(0.0, 1.0));
    }
    // The ring fills in teal as they get ready.
    painter.circle_stroke(centre, 46.0, Stroke::new(3.0_f32, color::LINE));
    if lit > 0.0 {
        let points: Vec<egui::Pos2> = (0..=48).map(|i| centre + 46.0 * Vec2::angled(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * lit * i as f32 / 48.0)).collect();
        painter.add(egui::Shape::line(points, Stroke::new(3.0_f32, color::TEAL)));
    }
    let name_galley = painter.layout(crate::ld::bidi::visual(name).into_owned(), theme::medium(16.0), color::WOOL, 136.0);
    painter.with_clip_rect(rect.shrink(8.0)).galley(pos2(rect.center().x - name_galley.size().x.min(136.0) / 2.0, rect.center().y + 30.0), name_galley, color::WOOL);
    let words = painter.layout(status.0, theme::medium(text::SMALL), status.1, 140.0);
    painter.with_clip_rect(rect.shrink(6.0)).galley(pos2(rect.center().x - words.size().x / 2.0, rect.center().y + 56.0), words, status.1);
    if let Some(ms) = ping {
        painter.text(rect.right_top() + vec2(-14.0, 14.0), egui::Align2::RIGHT_TOP, format!("{ms:.0} ms"), theme::mono(text::CAPTION), color::TEXT_3);
    }
    theme::focus_ring(painter, rect, radius::PANEL, &response);
    response
}

/// "Continue from where we left": a pill with the faces of whoever left, earliest first.
fn continue_pill(ui: &mut Ui, avatars: &mut crate::ld::avatar::AvatarKit, faces: &[crate::Identity], words: &str, chosen: bool, reduced: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::medium(text::SMALL), color::WOOL);
    let faces_w = if faces.is_empty() { 0.0 } else { 22.0 + 14.0 * (faces.len() - 1) as f32 + 8.0 };
    let size = vec2(14.0 + faces_w + galley.size().x + 16.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words));
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), if reduced { 0.0 } else { 0.12 });
    let lit = ui.ctx().animate_bool_with_time(response.id.with("on"), chosen, if reduced { 0.0 } else { 0.2 });
    let painter = ui.painter();
    let fill = color::NIGHT_2.lerp_to_gamma(color::AMBER_SOFT, lit);
    painter.rect_filled(rect, radius::PILL, fill);
    painter.rect_filled(rect, radius::PILL, color::WHITE_08.gamma_multiply(hover));
    painter.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER.gamma_multiply(0.7), lit)), egui::StrokeKind::Inside);
    let mut x = rect.left() + 14.0;
    for (i, identity) in faces.iter().enumerate() {
        let face = Rect::from_center_size(pos2(x + 11.0 + 14.0 * i as f32, rect.center().y), Vec2::splat(22.0));
        painter.circle_filled(face.center(), 12.5, fill);
        avatars.paint(painter, face, identity.character, identity.face, None, crate::ld::avatar::Source::Auto, Color32::WHITE);
    }
    x += faces_w;
    painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color::WOOL.lerp_to_gamma(color::AMBER, lit));
    theme::focus_ring(painter, rect, radius::PILL, &response);
    response
}

/// A small rounded chip that is on or off (amber when on).
fn toggle_chip(ui: &mut Ui, words: &str, on: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), theme::medium(text::SMALL), color::WOOL);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(24.0, 14.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, words));
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    let lit = ui.ctx().animate_bool_with_time(response.id.with("on"), on, 0.15);
    let fill = color::WHITE_08.lerp_to_gamma(color::AMBER_SOFT, lit);
    ui.painter().rect_filled(rect, radius::PILL, fill);
    ui.painter().rect_filled(rect, radius::PILL, color::WHITE_08.gamma_multiply(hover * 0.6));
    ui.painter().rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER.gamma_multiply(0.7), lit)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color::TEXT_2.lerp_to_gamma(color::AMBER, lit));
    theme::focus_ring(ui.painter(), rect, radius::PILL, &response);
    response
}
