//! Home: start a room, join one, and the private watch history.

use crate::ld::icons::{self, Icon};
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common::{self as common, Look};
use crate::ui_lobby::runtime;
use crate::{App, Link, Page, clock, history, media, settings, shows};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

fn weekday(unix_seconds: i64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds, 0).map(|t| t.with_timezone(&chrono::Local).format("%a %-d %b").to_string()).unwrap_or_default()
}

/// How wide, in pixels, the library keeps its posters.
const POSTER_W: u32 = 216;

fn here_path(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

fn greeting() -> &'static str {
    use chrono::Timelike;
    match chrono::Local::now().hour() {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

impl App {
    pub(crate) fn home_screen(&mut self, ctx: &egui::Context) {
        let fade = self.fade_in();
        egui::CentralPanel::default().frame(common::ground()).show(ctx, |ui| {
            ui.multiply_opacity(fade);
            common::page(ui, 1160.0, |ui| self.home(ui));
        });
        self.lists_sheets(ctx);
        self.tonight_windows(ctx);
    }

    fn home(&mut self, ui: &mut Ui) {
        let mut avatars = std::mem::take(&mut self.avatars);
        let me = self.my_identity();
        let connecting = matches!(self.link, Link::Connecting);
        let mut start = false;
        let mut join = false;
        let mut rejoin = false;
        let mut resume_open = false;

        // Load a couple of saved posters per frame, so a long list opens at once.
        if let Some(folder) = &self.session.data_folder {
            let missing: Vec<String> = self.history.movies.iter().filter_map(|m| m.poster.clone()).filter(|p| !self.history_posters.contains_key(p)).take(2).collect();
            for path in missing {
                let texture = std::fs::read(history::poster_file(folder, &path)).ok().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|picture| {
                    // Shown 54 points wide: a copy of 216 pixels is sharp on any screen. The full
                    // poster took 2 MB of memory for each film ever watched.
                    let picture = if picture.width() > POSTER_W { picture.resize(POSTER_W, u32::MAX, image::imageops::FilterType::Triangle) } else { picture };
                    let rgba = picture.to_rgba8();
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
                    ui.ctx().load_texture(format!("history{path}"), pixels, egui::TextureOptions::LINEAR)
                });
                self.history_posters.insert(path, texture);
                ui.ctx().request_repaint();
            }
        }

        if self.chat_counts.is_empty() && !self.history.movies.is_empty() {
            if let Some(folder) = &self.session.data_folder {
                self.session.chat_counts = self.history.movies.iter().map(|m| (m.fingerprint.clone(), settings::load_chat(folder, &m.fingerprint).len())).collect();
                self.moment_counts = self.history.movies.iter().map(|m| (m.fingerprint.clone(), settings::load_moments(folder, &m.fingerprint).len())).collect();
            }
        }

        // --- Header ---
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            // While the app is opening, the big mark is still walking here.
            self.home_logo = Some(mark);
            if !self.starting() {
                self.logo.paint(ui.ctx(), ui.painter(), mark);
            }
            common::label(ui, "Lamma", theme::semibold(22.0), color::WOOL);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                // Your character and name open the identity page.
                let name = ui.painter().layout_no_wrap(crate::ld::bidi::visual(&self.name).into_owned(), theme::medium(text::BUTTON), color::WOOL);
                let (rect, response) = ui.allocate_exact_size(vec2(name.size().x + 88.0, 44.0), Sense::click());
                // Under the pointer the tag warms up, your character hops, and a small
                // arrow says it leads somewhere.
                let reduced = self.motion.reduced;
                let on = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered() || response.has_focus(), if reduced { 0.08 } else { 0.22 });
                let press = ui.ctx().animate_bool_with_time(response.id.with("press"), response.is_pointer_button_down_on(), 0.08);
                let tag = rect.shrink(1.2 * press);
                let painter = ui.painter();
                painter.rect_filled(tag.expand(3.0 * on), CornerRadius::same(radius::M.nw + 3), color::AMBER.gamma_multiply(0.06 * on));
                painter.rect_filled(tag, radius::M, color::NIGHT_2.lerp_to_gamma(color::SMOKE, 0.7 * on));
                painter.rect_stroke(tag, radius::M, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER.gamma_multiply(0.55), on)), StrokeKind::Inside);
                let hop = if reduced { 0.0 } else { crate::ld::motion::ease_out_back(on) };
                let face = Rect::from_center_size(pos2(tag.left() + 24.0, tag.center().y - 2.0 * hop), Vec2::splat(32.0 * (1.0 + 0.12 * hop)));
                painter.circle_filled(face.center(), 18.0 + 2.0 * on, color::AMBER.gamma_multiply(0.16 * on));
                avatars.paint_identity(painter, face, &me);
                let tone = color::TEXT_2.lerp_to_gamma(color::WOOL, 0.6 + 0.4 * on);
                painter.galley(pos2(tag.left() + 50.0 + 2.0 * on, tag.center().y - name.size().y / 2.0), name, tone);
                let ax = tag.right() - 16.0 - 4.0 * (1.0 - on);
                let cy = tag.center().y;
                painter.line(vec![pos2(ax - 3.5, cy - 5.0), pos2(ax + 1.5, cy), pos2(ax - 3.5, cy + 5.0)], Stroke::new(1.8_f32, color::TEXT_3.lerp_to_gamma(color::AMBER, on).gamma_multiply(0.45 + 0.55 * on)));
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                theme::focus_ring(ui.painter(), rect, radius::M, &response);
                if response.on_hover_text("Your name, character and colour").clicked() {
                    self.page = Page::Identity;
                }
                if common::settings_button(ui, self.motion.reduced).clicked() {
                    self.page = Page::Settings;
                }
            });
        });
        ui.add_space(22.0);
        common::label(ui, format!("{}, {}", greeting(), self.name), theme::semibold(text::DISPLAY), color::WOOL);
        ui.add_space(22.0);

        // --- A new version, when there is one ---
        self.update_card(ui);

        // --- Tonight, when it is set ---
        // Hand the characters' pictures back before the sections below ask for them. Without
        // them each section started from nothing on every frame: a new thread to unpack a
        // character's sheet, dozens of times a second, for as long as the library was open.
        // It began with the first friend in the list, so right after leaving a first film.
        self.avatars = avatars;
        self.evening_cards(ui);

        // --- Start or join ---
        let half = (ui.available_width() - 20.0) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            let warm = egui::Frame::new().fill(color::AMBER.gamma_multiply(0.09)).stroke(Stroke::new(1.0_f32, color::AMBER.gamma_multiply(0.45))).corner_radius(radius::PANEL).inner_margin(egui::Margin::same(24));
            warm.show(ui, |ui| ui.vertical(|ui| {
                ui.set_width(half - 50.0);
                ui.set_min_height(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    ui.painter().rect_filled(tile, radius::S, color::AMBER_SOFT);
                    icons::paint(ui.painter(), Rect::from_center_size(tile.center(), Vec2::splat(20.0)), Icon::Play, color::AMBER);
                    common::label(ui, "Start a room", theme::semibold(22.0), color::WOOL);
                });
                ui.add_space(10.0);
                let (zone, response) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), if connecting { Sense::hover() } else { Sense::click() });
                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() || connecting, 0.12);
                ui.painter().rect_filled(zone, radius::M, color::AMBER.gamma_multiply(0.08 * hover));
                // The dashed edge brightens under the pointer and breathes while the room opens.
                let breath = if connecting { 0.5 + 0.5 * (self.art_clock() * 5.0).sin() } else { hover };
                common::dashed(ui.painter(), zone, 14.0, Stroke::new(1.0_f32 + hover * 0.5, color::AMBER.gamma_multiply(0.55 + 0.45 * breath)));
                if connecting {
                    ui.ctx().request_repaint();
                }
                let (line, note) = match (&self.file, connecting) {
                    (_, true) => ("Opening the room…".to_string(), "One moment".to_string()),
                    (Some(f), false) => (format!("Start a room with {}", self.movie.as_ref().map_or_else(|| media::title_from_name(&f.name), |m| m.title.clone())), "It is the film you have open".to_string()),
                    (None, false) => ("Drop a film here, or browse".to_string(), if self.films_open() { "MKV, MP4 · friends without it receive it from you" } else { "MKV, MP4 · everyone opens their own copy" }.to_string()),
                };
                let line = ui.painter().layout(line, theme::medium(text::BODY), color::WARN, zone.width() - 24.0);
                ui.painter().galley(pos2(zone.center().x - line.size().x / 2.0, zone.center().y - 22.0), line, color::WARN);
                ui.painter().text(zone.center() + vec2(0.0, 16.0), egui::Align2::CENTER_CENTER, note, theme::body(text::SMALL), color::TEXT_2);
                theme::focus_ring(ui.painter(), zone, radius::M, &response);
                start = response.clicked();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    if self.file.is_some() && ui.add(egui::Button::new(egui::RichText::new("Pick another film").color(color::TEXT_2)).frame(false)).clicked() {
                        resume_open = true;
                    }
                });
            }));
            common::card().show(ui, |ui| ui.vertical(|ui| {
                ui.set_width(half - 50.0);
                ui.set_min_height(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    ui.painter().rect_filled(tile, radius::S, color::SMOKE);
                    icons::paint(ui.painter(), Rect::from_center_size(tile.center(), Vec2::splat(20.0)), Icon::Leave, color::WOOL);
                    common::label(ui, "Join a room", theme::semibold(22.0), color::WOOL);
                });
                ui.add_space(12.0);
                common::label(ui, "Room code from a friend", theme::body(text::SMALL), color::TEXT_2);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let width = ui.available_width() - 96.0;
                    let code = ui.add_enabled(!connecting, egui::TextEdit::singleline(&mut self.join_code).hint_text("Paste the invite code").font(theme::mono(text::BODY)).margin(vec2(14.0, 13.0)).desired_width(width - 28.0));
                    let entered = code.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    join = common::button(ui, "Join", None, Look::Wool, !connecting && !self.join_code.trim().is_empty()).clicked() || entered;
                });
                // The last room, to come straight back to.
                if let Some(last) = self.prefs.last_room.clone().filter(|_| !connecting) {
                    ui.add_space(10.0);
                    let when = weekday(last.at);
                    let with = if last.with.is_empty() { String::new() } else { format!(" · with {}", last.with.join(", ")) };
                    let title = if last.title.is_empty() { "Your last room".to_string() } else { last.title.clone() };
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, radius::M, color::TEAL.gamma_multiply(0.1 + 0.08 * hover));
                    ui.painter().rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::TEAL.gamma_multiply(0.45 + 0.4 * hover)), StrokeKind::Inside);
                    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(20.0)), Icon::Sync, color::TEAL);
                    let line = ui.painter().layout_no_wrap(format!("Rejoin {title}"), theme::medium(text::BODY), color::WOOL);
                    let note = ui.painter().layout_no_wrap(format!("{when}{with}"), theme::body(text::SMALL), color::TEXT_2);
                    let clip = ui.painter().with_clip_rect(rect.shrink2(vec2(50.0, 0.0)));
                    clip.galley(pos2(rect.left() + 50.0, rect.top() + 9.0), line, color::WOOL);
                    clip.galley(pos2(rect.left() + 50.0, rect.top() + 31.0), note, color::TEXT_2);
                    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 22.0 + 3.0 * hover, rect.center().y), Vec2::splat(18.0)), Icon::Send, color::WOOL);
                    theme::focus_ring(ui.painter(), rect, radius::M, &response);
                    rejoin = response.on_hover_text("Back to the same room. Whoever is already there finds you; the others can rejoin too.").clicked();
                }
                ui.add_space(6.0);
                if connecting {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(16.0).color(color::TEXT_2));
                        common::label(ui, "Connecting…", theme::body(text::SMALL), color::TEXT_2);
                    });
                } else if let Some(error) = &self.net_error {
                    ui.add(egui::Label::new(egui::RichText::new(error).font(theme::body(text::SMALL)).color(color::BAD)).wrap());
                }
            }));
        });
        ui.add_space(30.0);
        self.friends_section(ui);
        // One place for both, and only one of them on the page: what was watched here, or what
        // friends want to watch next.
        self.shelf_switch(ui);
        if self.lists_ui.showing {
            self.lists_section(ui);
        } else {
            self.library(ui, connecting);
        }

        if start && self.file.is_none() {
            // Choosing the film starts the room with it.
            self.open_dialog();
        } else if start {
            self.create_room();
        }
        if resume_open {
            self.open_dialog();
        }
        if join {
            self.pending_host = None;
            self.join_room();
        }
        if rejoin {
            self.rejoin_room();
        }
    }

    /// What was watched on this computer: films, series and anime.
    fn library(&mut self, ui: &mut Ui, connecting: bool) {
        // For "Next: S1 E5" on a show's card: look once for the file after the last one finished.
        let wanted: Vec<(String, String)> = self.history.movies.iter().filter(|m| m.episode.is_some() && m.finished() && !self.next_cache.contains_key(&m.fingerprint)).map(|m| (m.fingerprint.clone(), m.path.clone())).collect();
        for (fingerprint, path) in wanted {
            let next = shows::next_after(std::path::Path::new(&path)).map(|(p, e)| (p.to_string_lossy().into_owned(), e.season_or_one(), e.episode));
            self.next_cache.insert(fingerprint, next);
        }
        // The library: films and shows together, newest first. A show is one entry, and it is
        // an anime if any of its episodes was recognised as one.
        let mut toggle_show: Option<String> = None;
        let mut pick_season: Option<u32> = None;
        enum Shelf<'a> {
            Film(&'a history::Movie),
            Show(String, Vec<&'a history::Movie>),
        }
        impl Shelf<'_> {
            /// 0 film, 1 series, 2 anime.
            fn kind(&self) -> usize {
                match self {
                    Shelf::Film(_) => 0,
                    Shelf::Show(_, entries) => 1 + usize::from(entries.iter().any(|m| m.episode.as_ref().is_some_and(|e| e.anime))),
                }
            }
        }
        let mut shelf: Vec<Shelf> = Vec::new();
        for movie in &self.session.history.movies {
            let Some(ep) = &movie.episode else {
                shelf.push(Shelf::Film(movie));
                continue;
            };
            let id = shows::normal(&ep.show_title);
            let found = shelf.iter_mut().find_map(|item| match item {
                Shelf::Show(other, entries) if *other == id => Some(entries),
                _ => None,
            });
            match found {
                Some(entries) => entries.push(movie),
                None => shelf.push(Shelf::Show(id, vec![movie])),
            }
        }
        let count = |tab: usize| shelf.iter().filter(|item| item.kind() == tab).count();
        let names = [format!("Films  {}", count(0)), format!("Series  {}", count(1)), format!("Anime  {}", count(2))];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if let Some(tab) = common::segmented(ui, &[names[0].as_str(), names[1].as_str(), names[2].as_str()], self.library_tab) {
                // Pressing a shelf filters to it; pressing it again shows everything.
                self.library_tab = if self.library_tab == Some(tab) { None } else { Some(tab) };
                self.screen_since = std::time::Instant::now();
            }
        });
        ui.add_space(12.0);
        let chosen = self.library_tab;
        if !shelf.iter().any(|item| chosen.is_none_or(|tab| tab == item.kind())) {
            let words = match chosen {
                None => "Nothing yet. What you watch with friends gathers here: films, series and anime.",
                Some(0) => "No films yet. Films you watch will appear here.",
                Some(1) => "No series yet. Open an episode (a file named like \"Show S01E01\") and the whole show gathers here, season by season.",
                Some(_) => "No anime yet. Open an episode (a file named like \"Show - 01\") and the whole show gathers here. An anime film goes with the films.",
            };
            common::label(ui, words, theme::body(text::BODY), color::TEXT_3);
        }
        let mut resume: Option<(String, f64)> = None;
        
        let mut remove: Option<String> = None;
        let row_w = ui.available_width();
        let entered = self.screen_since.elapsed().as_secs_f32();
        let shown = shelf.iter().filter(|item| chosen.is_none_or(|tab| tab == item.kind()));
        for (index, item) in shown.enumerate() {
            let (id, entries) = match item {
                Shelf::Show(id, entries) => (id, entries),
                Shelf::Film(movie) => {
            let movie = *movie;
            let Some(latest) = movie.latest() else { continue };
            let (slot, row_response) = ui.allocate_exact_size(vec2(row_w, 88.0), Sense::click());
            // Rows arrive one after another as the page opens.
            let arrive = if self.motion.reduced { 1.0 } else { crate::ld::motion::ease_out_cubic(((entered - 0.05 * index.min(8) as f32) / 0.35).clamp(0.0, 1.0)) };
            if arrive < 1.0 {
                ui.ctx().request_repaint();
            }
            let rect = slot.translate(vec2(0.0, (1.0 - arrive) * 14.0));
            let mut painter = ui.painter().clone();
            painter.set_opacity(arrive);
            let painter = &painter;
            let hover = ui.ctx().animate_bool_with_time(row_response.id.with("h"), row_response.hovered(), 0.14);
            painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
            let thumb = Rect::from_center_size(rect.min + vec2(39.0, 44.0 - 2.0 * hover), vec2(54.0, 72.0) * (1.0 + 0.06 * hover));
            if hover > 0.0 {
                painter.add(egui::epaint::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha((110.0 * hover) as u8) }.as_shape(thumb, radius::S));
            }
            painter.rect_filled(thumb, radius::S, color::SMOKE);
            match movie.poster.as_ref().and_then(|p| self.history_posters.get(p)) {
                Some(Some(texture)) => {
                    painter.add(egui::epaint::RectShape::filled(thumb, radius::S, Color32::WHITE).with_texture(texture.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
                }
                None if movie.poster.is_some() => common::shimmer(painter, thumb, radius::S, self.art.seconds(), self.motion.reduced),
                _ => icons::paint(painter, Rect::from_center_size(thumb.center(), Vec2::splat(20.0)), Icon::Film, color::TEXT_3),
            }
            // How far you got, as a thin amber line under the poster.
            if movie.duration > 0.0 && !movie.finished() {
                let line = Rect::from_min_size(pos2(thumb.left(), thumb.bottom() + 4.0), vec2(thumb.width(), 3.0));
                painter.rect_filled(line, 1.5, color::WHITE_16);
                painter.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * (latest.position / movie.duration).clamp(0.0, 1.0) as f32, 3.0)), 1.5, color::AMBER);
            }
            let thumb = Rect::from_min_size(rect.min + vec2(12.0, 8.0), vec2(54.0, 72.0));
            let x = thumb.right() + 20.0;
            let column = rect.left() + row_w * 0.42 - x;
            let title = common::elided(painter, &movie.title, theme::medium(17.0), color::WOOL, column);
            painter.galley(pos2(x, rect.center().y - 22.0), title, color::WOOL);
            let mut facts = vec!["Film".to_string()];
            if !movie.year.is_empty() {
                facts.push(movie.year.clone());
            }
            if movie.duration > 0.0 {
                facts.push(runtime((movie.duration / 60.0).round() as u32));
            }
            if let Some(count) = self.chat_counts.get(&movie.fingerprint).filter(|c| **c > 0) {
                facts.push(if *count == 1 { "1 chat line".to_string() } else { format!("{count} chat lines") });
            }
            if let Some(count) = self.moment_counts.get(&movie.fingerprint).filter(|c| **c > 0) {
                facts.push(if *count == 1 { "1 moment".to_string() } else { format!("{count} moments") });
            }
            let facts = common::elided(painter, &facts.join(" · "), theme::mono(text::SMALL), color::TEXT_3, column);
            painter.galley(pos2(x, rect.center().y + 12.0 - facts.size().y / 2.0), facts, color::TEXT_3);
            painter.text(pos2(rect.left() + row_w * 0.44, rect.center().y), egui::Align2::LEFT_CENTER, weekday(latest.last), theme::body(text::BODY), color::TEXT_2);
            let company = if latest.with.is_empty() { "alone".to_string() } else { format!("with {}", latest.with.join(", ")) };
            let company = painter.layout(company, theme::body(text::SMALL), color::TEXT_2, f32::INFINITY);
            painter.with_clip_rect(Rect::from_min_max(pos2(rect.left() + row_w * 0.57, rect.top()), pos2(rect.right() - 260.0, rect.bottom()))).galley(pos2(rect.left() + row_w * 0.57, rect.center().y - company.size().y / 2.0), company, color::TEXT_2);

            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
            row.spacing_mut().item_spacing.x = 8.0;
            if common::icon_button(&mut row, Icon::Close, "Remove from history").clicked() {
                remove = Some(movie.fingerprint.clone());
            }
            // Resume together: the film opens at your spot and a room starts with it.
            let here = std::path::Path::new(&movie.path).exists();
            let (words, look) = if movie.finished() { ("Watch again".to_string(), Look::Plain) } else { (format!("Resume {}", clock(latest.position)), Look::Amber) };
            let tip = if here { movie.path.clone() } else { format!("The file is no longer at {}", movie.path) };
            let button = common::button(&mut row, &words, None, look, here).on_hover_text(&tip).on_disabled_hover_text(&tip);
            // The whole row resumes too.
            if (button.clicked() || row_response.clicked()) && here {
                resume = Some((movie.path.clone(), if movie.finished() { 0.0 } else { (latest.position - 5.0).max(0.0) }));
            }
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.6)));
                    continue;
                }
            };
            // --- A series or an anime: one row for the show, opening into its seasons and episodes ---
            let anime = item.kind() == 2;
            {
                let newest = entries[0];
                let (Some(ep), Some(latest)) = (newest.episode.as_ref(), newest.latest()) else { continue };
                let known = self.shows.shows.get(&ep.show);
                let open = self.open_show.as_ref().filter(|o| o.0 == *id);
                let (slot, row_response) = ui.allocate_exact_size(vec2(row_w, 88.0), Sense::click());
                let arrive = if self.motion.reduced { 1.0 } else { crate::ld::motion::ease_out_cubic(((entered - 0.05 * index.min(8) as f32) / 0.35).clamp(0.0, 1.0)) };
                if arrive < 1.0 {
                    ui.ctx().request_repaint();
                }
                let rect = slot.translate(vec2(0.0, (1.0 - arrive) * 14.0));
                let mut painter = ui.painter().clone();
                painter.set_opacity(arrive);
                let hover = ui.ctx().animate_bool_with_time(row_response.id.with("h"), row_response.hovered(), 0.14);
                let opened = ui.ctx().animate_bool_with_time(row_response.id.with("open"), open.is_some(), 0.18);
                painter.rect_filled(rect, radius::M, color::NIGHT_2.gamma_multiply(opened).lerp_to_gamma(color::SMOKE, 0.5 * hover * (1.0 - opened)));
                painter.rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover * (1.0 - opened)));
                let thumb = Rect::from_center_size(rect.min + vec2(39.0, 44.0 - 2.0 * hover), vec2(54.0, 72.0) * (1.0 + 0.06 * hover));
                painter.rect_filled(thumb, radius::S, color::SMOKE);
                match newest.poster.as_ref().and_then(|p| self.history_posters.get(p)) {
                    Some(Some(texture)) => {
                        painter.add(egui::epaint::RectShape::filled(thumb, radius::S, Color32::WHITE).with_texture(texture.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
                    }
                    None if newest.poster.is_some() => common::shimmer(&painter, thumb, radius::S, self.art.seconds(), self.motion.reduced),
                    _ => icons::paint(&painter, Rect::from_center_size(thumb.center(), Vec2::splat(22.0)), Icon::Film, color::TEXT_3),
                }
                let x = rect.left() + 86.0;
                let column = rect.left() + row_w * 0.42 - x;
                let title = common::elided(&painter, &ep.show_title, theme::medium(17.0), color::WOOL, column);
                painter.galley(pos2(x, rect.center().y - 22.0), title, color::WOOL);
                let seasons_seen: std::collections::BTreeSet<u32> = entries.iter().filter_map(|m| m.episode.as_ref()).map(|e| e.season).collect();
                let total: usize = known.map_or(0, |k| seasons_seen.iter().filter_map(|n| k.seasons.get(n)).map(Vec::len).sum());
                let done = entries.iter().filter(|m| m.finished()).count();
                let mut facts = vec![if anime { "Anime".to_string() } else { "Series".to_string() }, if total > 0 { format!("{done} of {total} episodes watched") } else if entries.len() == 1 { "1 episode".to_string() } else { format!("{} episodes", entries.len()) }];
                if seasons_seen.len() > 1 {
                    facts.push(format!("{} seasons", seasons_seen.len()));
                }
                let facts = common::elided(&painter, &facts.join(" · "), theme::mono(text::SMALL), color::TEXT_3, column);
                painter.galley(pos2(x, rect.center().y + 12.0 - facts.size().y / 2.0), facts, color::TEXT_3);
                painter.text(pos2(rect.left() + row_w * 0.44, rect.center().y), egui::Align2::LEFT_CENTER, weekday(latest.last), theme::body(text::BODY), color::TEXT_2);
                let company = if latest.with.is_empty() { String::new() } else { format!("with {}", latest.with.join(", ")) };
                let company = painter.layout(company, theme::body(text::SMALL), color::TEXT_2, f32::INFINITY);
                painter.with_clip_rect(Rect::from_min_max(pos2(rect.left() + row_w * 0.57, rect.top()), pos2(rect.right() - 300.0, rect.bottom()))).galley(pos2(rect.left() + row_w * 0.57, rect.center().y - company.size().y / 2.0), company, color::TEXT_2);
                if total > 0 {
                    // The season so far, as a line under the poster.
                    let line = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 84.0), vec2(54.0, 3.0));
                    painter.rect_filled(line, 1.5, color::WHITE_16);
                    painter.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * (done as f32 / total as f32).min(1.0), 3.0)), 1.5, color::TEAL);
                }

                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                row.spacing_mut().item_spacing.x = 8.0;
                // The arrow turns as the show opens.
                let (arrow, _) = row.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                let turn = 1.0 - 2.0 * opened;
                let c = arrow.center();
                row.painter().line(vec![c + vec2(-6.0, -3.0 * turn), c + vec2(0.0, 3.0 * turn), c + vec2(6.0, -3.0 * turn)], Stroke::new(1.8_f32, color::TEXT_2.lerp_to_gamma(color::WOOL, hover)));
                // Continue: the episode you stopped in, or the one after the last you finished.
                let next = if newest.finished() {
                    self.next_cache.get(&newest.fingerprint).cloned().flatten().map(|(path, season, episode)| (format!("Next: S{season} E{episode}"), path, 0.0))
                } else {
                    here_path(&newest.path).then(|| (format!("Resume S{} E{} · {}", ep.season, ep.episode, clock(latest.position)), newest.path.clone(), (latest.position - 5.0).max(0.0)))
                };
                match next {
                    Some((words, path, spot)) => {
                        if common::button(&mut row, &words, None, Look::Amber, !connecting).on_hover_text("Opens a room with this episode. Friends who join start here with you.").clicked() {
                            resume = Some((path, spot));
                        }
                    }
                    None => {
                        common::label(&mut row, if newest.finished() { "Up to date here" } else { "File moved" }, theme::body(text::SMALL), color::TEXT_3);
                    }
                }
                if row_response.clicked() {
                    toggle_show = Some(id.clone());
                }
                if row_response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                let Some((_, season, files)) = open else {
                    ui.painter().hline(slot.x_range(), slot.bottom(), Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.6)));
                    continue;
                };
                // Seasons, then the chosen season's episodes.
                let mut seasons = seasons_seen.clone();
                seasons.extend(known.iter().flat_map(|k| k.seasons.keys().copied()));
                seasons.extend(files.keys().map(|k| k.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(86.0);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for n in &seasons {
                        let label = format!("Season {n}");
                        if common::button(ui, &label, None, if n == season { Look::Wool } else { Look::Plain }, true).clicked() {
                            pick_season = Some(*n);
                        }
                    }
                });
                ui.add_space(6.0);
                let listed = known.and_then(|k| k.seasons.get(season));
                let mut numbers: std::collections::BTreeSet<u32> = listed.into_iter().flatten().map(|e| e.number).collect();
                numbers.extend(entries.iter().filter_map(|m| m.episode.as_ref()).filter(|e| e.season == *season).map(|e| e.episode));
                numbers.extend(files.keys().filter(|k| k.0 == *season).map(|k| k.1));
                for number in numbers {
                    let watched = entries.iter().find(|m| m.episode.as_ref().is_some_and(|e| (e.season, e.episode) == (*season, number)));
                    let info = listed.and_then(|l| l.iter().find(|e| e.number == number));
                    let file = files.get(&(*season, number));
                    let (line, line_response) = ui.allocate_exact_size(vec2(row_w, 54.0), Sense::hover());
                    let lit = ui.ctx().animate_bool_with_time(line_response.id.with("h"), line_response.hovered(), 0.12);
                    let painter = ui.painter();
                    painter.rect_filled(Rect::from_min_max(pos2(line.left() + 74.0, line.top() + 2.0), pos2(line.right(), line.bottom() - 2.0)), radius::S, color::WHITE_08.gamma_multiply(lit));
                    let cy = line.center().y;
                    let x = line.left() + 86.0;
                    let finished = watched.is_some_and(|m| m.finished());
                    painter.text(pos2(x, cy), egui::Align2::LEFT_CENTER, format!("E{number:02}"), theme::mono_medium(13.0), if watched.is_some() { color::AMBER } else { color::TEXT_3 });
                    let name = watched.and_then(|m| m.episode.as_ref()).map(|e| e.name.clone()).filter(|n| !n.is_empty()).or_else(|| info.map(|e| e.name.clone())).unwrap_or_else(|| format!("Episode {number}"));
                    let name = painter.layout(name, theme::medium(15.5), color::WOOL, f32::INFINITY);
                    painter.with_clip_rect(Rect::from_min_max(pos2(x, line.top()), pos2(line.left() + row_w * 0.47, line.bottom()))).galley(pos2(x + 50.0, cy - name.size().y / 2.0), name, if watched.is_some() { color::WOOL } else { color::TEXT_2 });
                    let sx = line.left() + row_w * 0.49;
                    match watched.and_then(|m| Some((m, m.latest()?))) {
                        Some(_) if finished => {
                            icons::paint(painter, Rect::from_center_size(pos2(sx + 7.0, cy), Vec2::splat(14.0)), Icon::Check, color::TEAL);
                            painter.text(pos2(sx + 22.0, cy), egui::Align2::LEFT_CENTER, "Watched", theme::body(text::SMALL), color::TEAL);
                        }
                        Some((m, last)) => {
                            let bar = Rect::from_min_size(pos2(sx, cy - 1.5), vec2(90.0, 3.0));
                            painter.rect_filled(bar, 1.5, color::WHITE_16);
                            painter.rect_filled(Rect::from_min_size(bar.min, vec2(90.0 * (last.position / m.duration.max(1.0)).clamp(0.0, 1.0) as f32, 3.0)), 1.5, color::AMBER);
                            painter.text(pos2(sx + 100.0, cy), egui::Align2::LEFT_CENTER, clock(last.position), theme::mono(text::SMALL), color::TEXT_2);
                        }
                        None => {
                            let words = info.filter(|e| e.runtime > 0).map_or("Not watched".to_string(), |e| format!("{} min", e.runtime));
                            painter.text(pos2(sx, cy), egui::Align2::LEFT_CENTER, words, theme::body(text::SMALL), color::TEXT_3);
                        }
                    }
                    let mut buttons = ui.new_child(egui::UiBuilder::new().max_rect(line.shrink2(vec2(14.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                    buttons.spacing_mut().item_spacing.x = 8.0;
                    let path = watched.map(|m| m.path.clone()).filter(|p| here_path(p)).or_else(|| file.map(|p| p.to_string_lossy().into_owned()));
                    if let Some(m) = watched {
                        if common::icon_button(&mut buttons, Icon::Close, "Remove this episode from history").clicked() {
                            remove = Some(m.fingerprint.clone());
                        }
                    }
                    match path {
                        Some(path) => {
                            let spot = watched.filter(|m| !m.finished()).and_then(|m| m.latest()).map_or(0.0, |l| (l.position - 5.0).max(0.0));
                            let words = if watched.is_none() { "Play" } else if finished { "Watch again" } else { "Resume" };
                            if common::button(&mut buttons, words, None, if watched.is_some() && !finished { Look::Amber } else { Look::Plain }, true).clicked() {
                                resume = Some((path, spot));
                            }
                        }
                        None => {
                            common::label(&mut buttons, "Not on this computer", theme::body(text::SMALL), color::TEXT_3);
                        }
                    }
                }
                ui.add_space(14.0);
            }
        }
        ui.add_space(28.0);
        self.art.tmdb_credit(ui);

        if let Some(season) = pick_season {
            if let Some(open) = &mut self.open_show {
                open.1 = season;
            }
        }
        if let Some(id) = toggle_show {
            if self.open_show.as_ref().is_some_and(|o| o.0 == id) {
                self.open_show = None;
            } else {
                // Look once for this show's episode files beside the ones already watched.
                let entries: Vec<&history::Movie> = self.history.movies.iter().filter(|m| m.episode.as_ref().is_some_and(|e| shows::normal(&e.show_title) == id)).collect();
                let mut files = std::collections::BTreeMap::new();
                let mut folders: Vec<std::path::PathBuf> = Vec::new();
                for m in &entries {
                    let path = std::path::Path::new(&m.path);
                    let (Some(folder), Some(parsed)) = (path.parent(), shows::parse(path)) else { continue };
                    if !folders.iter().any(|f| f == folder) {
                        folders.push(folder.to_path_buf());
                        files.extend(shows::episodes_in(folder, &parsed.show));
                    }
                }
                let season = entries.first().and_then(|m| m.episode.as_ref()).map_or(1, |e| e.season);
                self.open_show = Some((id, season, files));
            }
        }

        if let Some(fingerprint) = &remove {
            self.history.remove(fingerprint);
            // Still open after leaving its room, it would be written down again at once.
            if self.file.as_ref().is_some_and(|f| f.fingerprint == *fingerprint) {
                self.watched = false;
            }
            if let Some(folder) = &self.data_folder {
                let _ = self.history.save(folder);
                settings::delete_chat(folder, fingerprint);
            }
        }
        // Nothing plays alone here: resuming opens a room at that spot.
        if let Some((path, position)) = resume.filter(|_| !connecting) {
            self.resume_together(&path, position);
        }
    }
}
