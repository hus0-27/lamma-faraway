//! Settings, and the page where you choose your character, colour and face.

use crate::ld::avatar::Source;
use crate::ld::icons::{self, Icon};
use crate::ld::identity::{Badge, Character, Face, Reaction};
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common::{self as common, Look};
use crate::{App, Page, settings};
use eframe::egui::{self, Align, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// How solid the sheets under Settings' words are: the doodles barely show through them.
const SHEET: f32 = 0.82;

/// How much of the night colour covers the blurred film under Settings.
const FILM_DIM: f32 = 0.84;

const SECTIONS: [(&str, &str, Color32); 7] = [
    ("Watching together", "How the room keeps every screen on the same frame.", color::TEAL),
    ("Chat & reactions", "What stays on screen, and what is kept.", color::WOOL),
    ("Playback", "Keys, and details about the picture.", color::AMBER),
    ("Sharing the film", "Sending your copy to friends who don't have it.", Color32::from_rgb(0x6C, 0xB6, 0xFF)),
    ("Look & feel", "How much the interface moves.", color::ROSE),
    ("Profile & history", "Who you are here, and what this computer remembers.", color::WOOL),
    ("Updates", "The Lamma you have, and newer ones.", color::GOOD),
];

impl App {
    /// Opened over a film, Settings is see-through: the film goes on playing, blurred and
    /// dimmed, under the page. Returns false when there is no film to show.
    fn film_under_settings(&mut self, ctx: &egui::Context) -> bool {
        if !self.player_showing() {
            return false;
        }
        let (Some(p), Some(blur)) = (&mut self.session.player, &mut self.blur) else { return false };
        let screen = ctx.screen_rect();
        let ppp = ctx.pixels_per_point();
        p.render([(screen.width() * ppp).round() as i32, (screen.height() * ppp).round() as i32]);
        blur.update(p.gl_texture(), p.size());
        let crate::ld::glass::Backdrop::Film { blurred, .. } = crate::ld::glass::Backdrop::film(blur, screen) else { return false };
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen, 0.0, color::NIGHT);
        painter.image(blurred, screen, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        // Frosted: the blurred film under a veil of night, then the doodles over the frost.
        painter.rect_filled(screen, 0.0, color::NIGHT.gamma_multiply(FILM_DIM));
        if !p.get_bool("pause") {
            ctx.request_repaint();
        }
        self.art.doodles(&painter, screen, 0.6);
        true
    }

    pub(crate) fn settings_screen(&mut self, ctx: &egui::Context) {
        if !self.film_under_settings(ctx) {
            // Away from a film: the night, with the doodles faint behind the page.
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(ctx.screen_rect(), 0.0, color::NIGHT);
            let fade = self.fade_in();
            self.art.doodles(&painter, ctx.screen_rect(), 0.65 * fade);
        }
        let ground = egui::Frame::new();
        egui::SidePanel::left("settings-nav").frame(ground.inner_margin(egui::Margin { left: 48, right: 12, top: 40, bottom: 28 })).exact_width(300.0).resizable(false).show_separator_line(false).show(ctx, |ui| {
            // A calm sheet under the words, so the doodles stay around them and not behind them.
            let sheet = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            // Close sits at the start, beside the menu it closes.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.add_space(-12.0);
                if common::icon_button(ui, Icon::Close, "Close settings (Esc)").clicked() {
                    self.page = Page::Main;
                }
                common::label(ui, "Settings", theme::semibold(text::HEADLINE), color::WOOL);
            });
            ui.add_space(14.0);
            for (i, (name, _, dot)) in SECTIONS.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, self.settings_section == i, *name));
                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                if self.settings_section == i {
                    ui.painter().rect_filled(rect, radius::M, color::NIGHT_2);
                    ui.painter().rect_stroke(rect, radius::M, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
                } else if hover > 0.0 {
                    ui.painter().rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
                }
                ui.painter().circle_filled(pos2(rect.left() + 22.0, rect.center().y), 4.5, *dot);
                ui.painter().text(pos2(rect.left() + 40.0, rect.center().y), egui::Align2::LEFT_CENTER, *name, theme::medium(16.0), color::WOOL);
                theme::focus_ring(ui.painter(), rect, radius::M, &response);
                if response.clicked() {
                    self.settings_section = i;
                }
            }
            let read = Rect::from_min_max(pos2(ui.max_rect().left() - 20.0, top - 18.0), pos2(ui.max_rect().right() + 4.0, ui.cursor().top() + 12.0));
            ui.painter().set(sheet, egui::epaint::RectShape::new(read, radius::PANEL, color::NIGHT.gamma_multiply(SHEET), Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.7)), StrokeKind::Inside));
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                common::label(ui, concat!("Lamma ", env!("CARGO_PKG_VERSION"), ", private build"), theme::body(text::SMALL), color::TEXT_3);
            });
        });
        let fade = self.fade_in();
        egui::CentralPanel::default().frame(ground.inner_margin(egui::Margin { left: 28, right: 48, top: 36, bottom: 28 })).show(ctx, |ui| {
            ui.multiply_opacity(fade);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let sheet = ui.painter().add(egui::Shape::Noop);
                let top = ui.cursor().top();
                let (name, about, _) = SECTIONS[self.settings_section];
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        common::label(ui, name, theme::semibold(text::HEADLINE), color::WOOL);
                        common::label(ui, about, theme::body(16.0), color::TEXT_2);
                    });
                });
                ui.add_space(18.0);
                common::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.settings_section {
                        0 => self.settings_together(ui),
                        1 => self.settings_chat(ui),
                        2 => self.settings_playback(ui),
                        3 => self.settings_sharing(ui),
                        4 => self.settings_look(ui),
                        5 => self.settings_profile(ui),
                        _ => self.settings_updates(ui),
                    }
                });
                if self.settings_section == 0 {
                    ui.add_space(10.0);
                    let note = if self.in_room() { "These apply to everyone in the room. The newest change wins." } else { "These are used for rooms you start. In a room, they apply to everyone." };
                    common::label(ui, note, theme::body(text::SMALL), color::TEXT_3);
                }
                let read = Rect::from_min_max(pos2(ui.max_rect().left() - 18.0, top - 16.0), pos2(ui.max_rect().right() + 18.0, ui.cursor().top() + 16.0));
                ui.painter().set(sheet, egui::epaint::RectShape::new(read, radius::PANEL, color::NIGHT.gamma_multiply(SHEET), Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.7)), StrokeKind::Inside));
            });
        });
    }

    fn settings_together(&mut self, ui: &mut Ui) {
        common::setting_row(ui, "Drift tolerance", "How far apart screens may get before the room shows a drift warning.", false, |ui| {
            if let Some(i) = common::segmented(ui, &["1 s", "2 s", "3 s"], Some(usize::from(self.room.margin.clamp(1, 3)) - 1)) {
                self.change_room(|r| r.margin = i as u8 + 1);
            }
        });
        common::setting_row(ui, "Who can play, pause and seek", "Sync always works for everyone. Nothing jumps on its own.", false, |ui| self.controller_choice(ui));
        common::setting_row(ui, "Countdown before start", "Played on every screen at once.", false, |ui| {
            let options = [3u8, 5, 0];
            if let Some(i) = common::segmented(ui, &["3 s", "5 s", "Off"], options.iter().position(|s| *s == self.room.countdown)) {
                self.change_room(|r| r.countdown = options[i]);
            }
        });
        common::setting_row(ui, "One character per person", "Off: characters may repeat, but never in the same colour.", true, |ui| {
            if common::toggle(ui, self.room.one_character, "One character per person") {
                let on = !self.room.one_character;
                self.change_room(|r| r.one_character = on);
            }
        });
    }

    fn settings_chat(&mut self, ui: &mut Ui) {
        common::setting_row(ui, "Save chat with the film", "For the whole room. On: opening the film again brings the chat back. Each person keeps their own copy.", false, |ui| {
            if common::toggle(ui, self.room.save_chat, "Save chat with the film") {
                let on = !self.room.save_chat;
                self.change_room(|r| r.save_chat = on);
            }
        });
        common::setting_row(ui, "Emojis", "Only for you. The six quick emojis in the chat and your reactions over the film: your character's faces, or Noto emoji. The other set stays one tap away in the chat.", false, |ui| {
            if let Some(i) = common::segmented(ui, &["My character", "Noto emoji"], Some(usize::from(self.prefs.emoji_noto))) {
                self.prefs.emoji_noto = i == 1;
                self.save_prefs();
            }
        });
        common::setting_row(ui, "Messages over the film", "Only for you. How long a line stays while the chat panel is closed.", false, |ui| {
            let options = [0u64, 4, 6, 10];
            if let Some(i) = common::segmented(ui, &["Off", "4 s", "6 s", "10 s"], options.iter().position(|s| *s == self.prefs.overlay_seconds)) {
                self.prefs.overlay_seconds = options[i];
                self.save_prefs();
            }
        });
        common::setting_row(ui, "Chat panel", "Only for you. Beside: the film makes room for it. Over: a glass panel floats on the film.", true, |ui| {
            if let Some(i) = common::segmented(ui, &["Beside the film", "Over the film"], Some(usize::from(self.prefs.chat_over_film))) {
                self.prefs.chat_over_film = i == 1;
                self.save_prefs();
            }
        });
    }

    fn settings_playback(&mut self, ui: &mut Ui) {
        common::setting_row(ui, "Keyboard shortcuts", "Space, arrows, and one key for each control. Press ? any time.", false, |ui| {
            if common::button(ui, "Show the list", None, Look::Plain, true).clicked() {
                self.show_keys = true;
            }
        });
        common::setting_row(ui, "File details over the film", "Codec, colours and decoding, for when a picture looks wrong (I).", true, |ui| {
            if common::toggle(ui, self.show_info, "File details over the film") {
                self.show_info = !self.show_info;
            }
        });
    }

    fn settings_sharing(&mut self, ui: &mut Ui) {
        common::setting_row(ui, "Friends can fetch the film from me", "Only people in your room, and only the film you have open, in its original quality.", false, |ui| {
            if !self.films_open() {
                if common::locked_toggle(ui, "Friends can fetch the film from me") {
                    self.say_locked();
                }
            } else if common::toggle(ui, self.prefs.share_file, "Friends can fetch the film from me") {
                self.prefs.share_file = !self.prefs.share_file;
                self.net.share.set_allowed(self.gives_films());
                self.save_prefs();
                self.send_presence();
            }
        });
        common::setting_row(ui, "Friends see when I'm online", "Only people you've watched with: whether your Lamma is open, the film in your room, and a way to ask you over. Off: you're hidden, and you don't see them either.", false, |ui| {
            if common::toggle(ui, self.prefs.show_online, "Friends see when I'm online") {
                self.prefs.show_online = !self.prefs.show_online;
                self.save_prefs();
                self.knock_now();
            }
        });
        // Our own relay: films pass through it when two computers can't connect directly.
        let built_in = lamma_core::net::BUILT_IN_RELAY.filter(|r| !r.is_empty());
        let note = match (self.prefs.relay.is_empty(), built_in) {
            (false, _) => "Your own relay is used first, then the free public ones. Changes apply the next time Lamma opens.".to_string(),
            (true, Some(url)) => format!("This copy of Lamma uses {url} first, then the free public ones. Type another address to use your own."),
            (true, None) => "When two computers can't connect directly, films go through a free public relay, which is slow. A relay of your own is much faster: see the setup guide in the project.".to_string(),
        };
        common::setting_row(ui, "Relay server", &note, false, |_| {});
        // The box shows the address without its token: once saved, a token stays out of sight.
        let draft = self.relay_draft.get_or_insert_with(|| lamma_core::net::relay_shown(&self.session.prefs.relay).to_string());
        let mut save = false;
        let mut check = false;
        ui.horizontal(|ui| {
            let field = ui.add(egui::TextEdit::singleline(draft).hint_text("https://relay.example.com").font(theme::mono(text::SMALL)).margin(vec2(12.0, 10.0)).desired_width((ui.available_width() - 190.0).max(160.0)).char_limit(200));
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
            }
            if common::button(ui, "Check", None, Look::Plain, !draft.trim().is_empty()).on_hover_text("Ask the relay whether it's up").clicked() {
                check = true;
            }
            if common::button(ui, "Save", None, Look::Amber, true).clicked() {
                save = true;
            }
        });
        if let Some((ok, words)) = &self.relay_check {
            common::label(ui, words, theme::body(text::SMALL), if *ok { color::GOOD } else { color::WARN });
        }
        ui.add_space(14.0);
        if check {
            let url = lamma_core::net::relay_to_keep(&self.relay_draft.clone().unwrap_or_default(), &self.session.prefs.relay);
            self.relay_check = Some(match lamma_core::net::check_relay(&url) {
                Ok(()) => (true, format!("{} answered. Save it to use it.", lamma_core::net::relay_shown(&url))),
                Err(error) => (false, error),
            });
        }
        if save {
            let url = lamma_core::net::relay_to_keep(&self.relay_draft.clone().unwrap_or_default(), &self.session.prefs.relay);
            if url.is_empty() || url.starts_with("https://") {
                let hidden = url.contains("?token=");
                self.relay_draft = Some(lamma_core::net::relay_shown(&url).to_string());
                self.session.prefs.relay = url;
                self.save_prefs();
                self.relay_check = Some((true, if hidden { "Saved, with its token kept out of sight. It's used the next time Lamma opens." } else { "Saved. It's used the next time Lamma opens." }.into()));
            } else {
                self.relay_check = Some((false, "A relay address starts with https://".into()));
            }
        }
        let folder = self.fetch_folder().display().to_string();
        let films = self.fetched_films();
        let total: u64 = films.iter().map(|f| f.1).sum();
        let note = if films.is_empty() { format!("{folder}\nNothing fetched yet.") } else { format!("{folder}\n{} film{} · {} · kept until you delete them", films.len(), if films.len() == 1 { "" } else { "s" }, crate::media::size_text(total)) };
        let deletable: Vec<std::path::PathBuf> = films.iter().filter(|f| !self.is_open_file(&f.0)).map(|f| f.0.clone()).collect();
        let mut delete: Option<Vec<std::path::PathBuf>> = None;
        common::setting_row(ui, "Films you fetch are saved in", &note, films.is_empty(), |ui| {
            if self.confirm_fetched == Some(None) {
                if common::button(ui, "Cancel", None, Look::Plain, true).clicked() {
                    self.confirm_fetched = None;
                }
                if common::button(ui, "Yes, delete all", None, Look::Danger, true).clicked() {
                    delete = Some(deletable.clone());
                }
            } else if !films.is_empty() && common::button(ui, "Delete all", None, Look::Danger, !deletable.is_empty()).on_hover_text("Deletes every fetched film except the one open now. Asks first.").clicked() {
                self.confirm_fetched = Some(None);
            }
        });
        for (i, (path, bytes, partial)) in films.iter().enumerate() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let open = self.is_open_file(path);
            let mut about = crate::media::size_text(*bytes);
            if *partial {
                about += " · not all of it arrived";
            }
            if open {
                about += " · open now";
            }
            common::setting_row(ui, &name, &about, i + 1 == films.len(), |ui| {
                if self.confirm_fetched.as_ref() == Some(&Some(path.clone())) {
                    if common::button(ui, "Cancel", None, Look::Plain, true).clicked() {
                        self.confirm_fetched = None;
                    }
                    if common::button(ui, "Yes, delete", None, Look::Danger, true).clicked() {
                        delete = Some(vec![path.clone()]);
                    }
                } else {
                    let response = common::button(ui, "Delete", None, Look::Plain, !open);
                    let response = if open { response.on_hover_text("This film is open. Leave it first to delete it.") } else { response };
                    if response.clicked() {
                        self.confirm_fetched = Some(Some(path.clone()));
                    }
                }
            });
        }
        if let Some(paths) = delete {
            self.confirm_fetched = None;
            let gone = self.delete_fetched(&paths);
            if gone > 0 {
                self.toasts.success(if gone == 1 { "Film deleted".to_string() } else { format!("{gone} films deleted") });
            } else {
                self.toasts.info("Nothing was deleted");
            }
        }
    }

    fn settings_look(&mut self, ui: &mut Ui) {
        common::setting_row(ui, "Size", "Makes everything, text included, smaller or larger.", false, |ui| {
            let sizes = [0.9_f32, 1.0, 1.15, 1.3];
            let chosen = sizes.iter().position(|s| (*s - self.prefs.ui_scale).abs() < 0.03);
            if let Some(i) = common::segmented(ui, &["Small", "Normal", "Large", "Larger"], chosen) {
                self.prefs.ui_scale = sizes[i];
                ui.ctx().set_zoom_factor(sizes[i]);
                self.save_prefs();
            }
        });
        common::setting_row(ui, "Reduce motion", "No sliding, rising or morphing; only short fades. System follows your computer's setting.", true, |ui| {
            let chosen = match self.prefs.reduce_motion {
                None => 0,
                Some(true) => 1,
                Some(false) => 2,
            };
            if let Some(i) = common::segmented(ui, &["System", "On", "Off"], Some(chosen)) {
                self.prefs.reduce_motion = [None, Some(true), Some(false)][i];
                self.motion = crate::ld::motion::Motion::detect().with_override(self.prefs.reduce_motion);
                self.save_prefs();
            }
        });
    }

    fn settings_profile(&mut self, ui: &mut Ui) {
        let me = self.my_identity();
        common::setting_row(ui, "Display name", "What friends see next to your character.", false, |ui| {
            self.name_field(ui, 220.0);
        });
        common::setting_row(ui, "Your character", &me.describe(), false, |ui| {
            if common::button(ui, "Change", None, Look::Plain, true).clicked() {
                self.page = Page::Identity;
            }
            let (face, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            let mut avatars = std::mem::take(&mut self.avatars);
            avatars.paint_identity(ui.painter(), face, &me);
            self.avatars = avatars;
        });
        common::setting_row(ui, "Watch history", "Kept only on this computer, with any saved chat and the friends you watched with. Friends never see it.", false, |ui| {
            if self.confirm_clear {
                if common::button(ui, "Cancel", None, Look::Plain, true).clicked() {
                    self.confirm_clear = false;
                }
                if common::button(ui, "Yes, erase all", None, Look::Danger, true).clicked() {
                    self.history.movies.clear();
                    self.friends.list.clear();
                    self.history_posters.clear();
                    self.chat_counts.clear();
                    self.confirm_clear = false;
                    if let Some(folder) = &self.data_folder {
                        let _ = self.history.save(folder);
                        let _ = self.friends.save(folder);
                        let _ = std::fs::remove_dir_all(folder.join("posters"));
                        settings::delete_all_chats(folder);
                    }
                    self.toasts.success("Watch history erased");
                }
            } else if common::button(ui, "Erase all", None, Look::Danger, !self.history.movies.is_empty()).clicked() {
                self.confirm_clear = true;
            }
        });
        ui.add_space(4.0);
        self.art.tmdb_credit(ui);
        ui.add_space(14.0);
        let line = ui.available_rect_before_wrap();
        ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, color::LINE));
        ui.add_space(12.0);
        common::setting_row(ui, "Emoji", "Noto Emoji 3D by Google, under its open licence (see assets/emoji/NOTICE.txt). Fonts: IBM Plex, SIL Open Font License.", true, |_| {});
    }

    /// The display name box; saved and sent to the room when you leave it.
    fn name_field(&mut self, ui: &mut Ui, width: f32) {
        let field = ui.add(egui::TextEdit::singleline(&mut self.name).font(theme::body(text::BODY)).margin(vec2(14.0, 12.0)).desired_width(width).char_limit(24));
        if field.lost_focus() {
            if self.name.trim().is_empty() {
                self.name = if self.prefs.name.is_empty() { "Me".to_string() } else { self.prefs.name.clone() };
            }
            self.prefs.name = self.name.clone();
            self.save_prefs();
            if self.in_room() {
                self.send_presence();
            }
        }
    }

    pub(crate) fn identity_screen(&mut self, ctx: &egui::Context) {
        // The canvas's doodles under the page: TVs, popcorn, tickets, stars, hearts, llamas.
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(ctx.screen_rect(), 0.0, color::NIGHT);
        let fade = self.fade_in();
        // The doodles wear your colour and its two neighbours in the row of colours, and glide
        // to the new three when you pick another.
        let all = crate::ld::identity::Badge::ALL;
        let at = all.iter().position(|b| *b == self.my_identity().badge).unwrap_or(0);
        let rgb = |b: crate::ld::identity::Badge| {
            let c = b.color();
            [f32::from(c.r()), f32::from(c.g()), f32::from(c.b())]
        };
        let want = [rgb(all[(at + all.len() - 1) % all.len()]), rgb(all[at]), rgb(all[(at + 1) % all.len()])];
        let step = if self.motion.reduced { 1.0 } else { 1.0 - (-ctx.input(|i| i.stable_dt).min(0.1) * 5.0).exp() };
        let mut now = self.doodle_tint.unwrap_or(want);
        let mut moving = false;
        for (have, to) in now.iter_mut().zip(want) {
            for (h, t) in have.iter_mut().zip(to) {
                moving |= (*h - t).abs() > 0.5;
                *h += (t - *h) * step;
            }
        }
        self.doodle_tint = Some(now);
        let drift = if self.motion.reduced { 0.0 } else { self.art_clock() * 0.012 };
        self.art.doodles_in_colour(&painter, ctx.screen_rect(), fade, now, drift);
        // Your colours break up into grain going down the page.
        self.art.fade_in_grain(&painter, ctx.screen_rect(), fade);
        if moving || !self.motion.reduced {
            ctx.request_repaint_after(std::time::Duration::from_millis(if moving { 16 } else { 50 }));
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            ui.multiply_opacity(fade);
            common::page(ui, 1280.0, |ui| self.identity(ui));
        });
    }

    fn identity(&mut self, ui: &mut Ui) {
        let mut avatars = std::mem::take(&mut self.avatars);
        let wish = self.prefs.identity;
        let shown = self.my_identity();
        let mut pick = wish;
        let mine = self.my_key();
        // Who else holds which character, for the picker.
        let holders: Vec<(Character, Badge, String, crate::Identity)> = self.members.iter().filter(|(id, m)| m.fresh() && **id != mine).map(|(id, m)| (self.identity_of(id).character, self.identity_of(id).badge, m.name.clone(), self.identity_of(id))).collect();
        let strict = self.room.one_character;

        if common::button(ui, "Back", Some(Icon::Leave), Look::Plain, true).clicked() {
            self.page = Page::Main;
        }
        ui.add_space(18.0);
        let total = ui.available_width();
        let left = (total * 0.52).max(560.0).min(total);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.allocate_ui_with_layout(vec2(left, 10.0), Layout::top_down(Align::Min), |ui| {
                common::card().show(ui, |ui| {
                    ui.set_width(left - 50.0);
                    common::label(ui, "Your identity", theme::semibold(text::HEADLINE), color::WOOL);
                    common::label(ui, "Character, colour and face together. In a room, nobody else can wear the same one.", theme::body(text::BODY), color::TEXT_2);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 24.0;
                        let (big, _) = ui.allocate_exact_size(Vec2::splat(140.0), Sense::hover());
                        avatars.paint_identity(ui.painter(), big, &shown);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            common::label(ui, "Display name", theme::medium(text::SMALL), color::TEXT_2);
                            self.name_field(ui, (ui.available_width() - 30.0).max(160.0));
                            common::label(ui, shown.describe(), theme::body(text::BODY), color::TEXT_2);
                            let (words, tint) = if shown.character == wish.character && shown.badge != wish.badge {
                                let taker = holders.iter().find(|h| h.1 == wish.badge).map_or("someone".to_string(), |h| h.2.clone());
                                (format!("{} is {taker}'s colour here, so the room shows you in {}.", wish.badge.label(), shown.badge.label().to_lowercase()), color::WARN)
                            } else if shown != wish {
                                let taker = holders.iter().find(|h| h.0 == wish.character).map_or("someone".to_string(), |h| h.2.clone());
                                (format!("{} is {taker}'s here, so the room shows you as {}.", wish.character.label(), shown.character.label()), color::WARN)
                            } else if self.in_room() {
                                (format!("Only you are {} · {} · {} here.", shown.character.label(), shown.badge.label(), shown.face.label()), color::TEAL)
                            } else {
                                ("Friends see this in every room you join.".to_string(), color::TEAL)
                            };
                            egui::Frame::new().fill(tint.gamma_multiply(0.14)).corner_radius(radius::S).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
                                ui.set_width((ui.available_width() - 24.0).max(140.0));
                                ui.add(egui::Label::new(egui::RichText::new(words).font(theme::medium(text::SMALL)).color(color::WOOL)).wrap());
                            });
                        });
                    });

                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        common::label(ui, "Character", theme::medium(16.0), color::WOOL);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| common::label(ui, "Taken characters show who has them", theme::body(text::SMALL), color::TEXT_3));
                    });
                    ui.add_space(4.0);
                    let cell = ((ui.available_width() - 9.0 * 6.0) / 10.0).clamp(40.0, 60.0);
                    for row in Character::ALL.chunks(10) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for character in row {
                                let holder = holders.iter().find(|h| h.0 == *character);
                                let blocked = strict && holder.is_some();
                                let (rect, response) = ui.allocate_exact_size(Vec2::splat(cell), if blocked { Sense::hover() } else { Sense::click() });
                                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, !blocked, wish.character == *character, character.label()));
                                let on = wish.character == *character;
                                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && !blocked, 0.12);
                                ui.painter().rect_filled(rect, radius::M, if on { color::SMOKE_2 } else { color::SMOKE });
                                ui.painter().rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
                                if on {
                                    ui.painter().rect_stroke(rect, radius::M, Stroke::new(2.0_f32, color::WOOL), StrokeKind::Inside);
                                }
                                avatars.paint(ui.painter(), rect.shrink(6.0), *character, Face::Happy, None, Source::Drawn, Color32::WHITE.gamma_multiply(if blocked { 0.3 } else { 1.0 }));
                                if let Some(h) = holder {
                                    avatars.paint_identity(ui.painter(), Rect::from_min_size(rect.right_bottom() - Vec2::splat(22.0), Vec2::splat(20.0)), &h.3);
                                }
                                theme::focus_ring(ui.painter(), rect, radius::M, &response);
                                let tip = match holder {
                                    Some(h) => format!("{} · {} has it", character.label(), h.2),
                                    None => character.label().to_string(),
                                };
                                if response.on_hover_text(tip).clicked() {
                                    pick.character = *character;
                                }
                            }
                        });
                    }

                    ui.add_space(14.0);
                    common::label(ui, "Colour", theme::medium(16.0), color::WOOL);
                    ui.add_space(4.0);
                    // Each colour belongs to one person in a room: a friend's colour shows their face.
                    let colours_left = holders.len() + 1 <= Badge::ALL.len();
                    let n = Badge::ALL.len() as f32;
                    let cell = ((ui.available_width() - (n - 1.0) * 8.0) / n).clamp(38.0, 48.0);
                    let r = cell / 2.0 - 3.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                        for badge in Badge::ALL {
                            let holder = holders.iter().find(|h| h.1 == *badge);
                            let blocked = colours_left && holder.is_some();
                            let (rect, response) = ui.allocate_exact_size(Vec2::splat(cell), if blocked { Sense::hover() } else { Sense::click() });
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, !blocked, wish.badge == *badge, badge.label()));
                            let c = rect.center();
                            let dim = if blocked { 0.35 } else { 1.0 };
                            ui.painter().circle_filled(c, r, badge.color().gamma_multiply(dim));
                            ui.painter().circle_filled(c - vec2(r * 0.29, r * 0.33), r * 0.33, Color32::from_white_alpha((70.0 * dim) as u8));
                            if wish.badge == *badge {
                                ui.painter().circle_stroke(c, r + 2.0, Stroke::new(2.5_f32, color::WOOL));
                            }
                            if let Some(h) = holder {
                                avatars.paint_identity(ui.painter(), Rect::from_center_size(c + vec2(r * 0.6, r * 0.6), Vec2::splat(r)), &h.3);
                            }
                            if response.has_focus() {
                                ui.painter().circle_stroke(c, r + 5.0, Stroke::new(2.0_f32, color::AMBER));
                            }
                            let tip = match holder {
                                Some(h) => format!("{} · {}'s colour here", badge.label(), h.2),
                                None => badge.label().to_string(),
                            };
                            if response.on_hover_text(tip).clicked() && !blocked {
                                pick.badge = *badge;
                            }
                        }
                    });

                    ui.add_space(14.0);
                    common::label(ui, "Profile face", theme::medium(16.0), color::WOOL);
                    ui.add_space(4.0);
                    let faces: Vec<Face> = Face::ALL.iter().copied().filter(|f| *f != Face::Blank).collect();
                    let cell = ((ui.available_width() - (faces.len() as f32 - 1.0) * 8.0) / faces.len() as f32).clamp(58.0, 84.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for face in &faces {
                            let (rect, response) = ui.allocate_exact_size(vec2(cell, 82.0), Sense::click());
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, wish.face == *face, face.label()));
                            let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                            ui.painter().rect_filled(rect, radius::M, color::SMOKE);
                            ui.painter().rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover));
                            if wish.face == *face {
                                ui.painter().rect_stroke(rect, radius::M, Stroke::new(2.0_f32, color::AMBER), StrokeKind::Inside);
                            }
                            avatars.paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 10.0), Vec2::splat(44.0)), wish.character, *face, None, Source::Auto, Color32::WHITE);
                            ui.painter().text(pos2(rect.center().x, rect.bottom() - 14.0), egui::Align2::CENTER_CENTER, face.label(), theme::body(text::CAPTION), color::TEXT_2);
                            theme::focus_ring(ui.painter(), rect, radius::M, &response);
                            if response.clicked() {
                                pick.face = *face;
                            }
                        }
                    });

                    ui.add_space(16.0);
                    let line = ui.available_rect_before_wrap();
                    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, color::LINE));
                    ui.add_space(12.0);
                    common::setting_row(ui, "One character per person", "A rule for the whole room. Off: only the full set must differ.", true, |ui| {
                        if common::toggle(ui, strict, "One character per person") {
                            self.change_room(|r| r.one_character = !strict);
                        }
                    });
                });
            });

            ui.vertical(|ui| {
                common::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    common::label(ui, if self.in_room() { "In this room" } else { "In your next room" }, theme::medium(16.0), color::WOOL);
                    ui.add_space(6.0);
                    let mut person = |ui: &mut Ui, who: &crate::Identity, name: &str, tag: &str, tint: Color32| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (face, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                            avatars.paint_identity(ui.painter(), face, who);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add_space(4.0);
                                common::label(ui, name, theme::medium(17.0), color::WOOL);
                                common::label(ui, format!("{} · {} · {}", who.character.label(), who.badge.label(), who.face.label()), theme::mono(text::SMALL), color::TEXT_2);
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let words = ui.painter().layout_no_wrap(tag.to_owned(), theme::medium(text::SMALL), color::WOOL);
                                let (pill, _) = ui.allocate_exact_size(words.size() + vec2(22.0, 10.0), Sense::hover());
                                ui.painter().rect_filled(pill, radius::XS, tint);
                                ui.painter().galley(pill.center() - words.size() / 2.0, words, color::WOOL);
                            });
                        });
                        ui.add_space(6.0);
                    };
                    let my_name = self.name.clone();
                    person(ui, &shown, &my_name, "You", color::TEAL.gamma_multiply(0.25));
                    for (_, _, name, identity) in &holders {
                        person(ui, identity, name, "Taken", color::SMOKE_2);
                    }
                });
                ui.add_space(16.0);
                common::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        common::label(ui, "Your reactions", theme::medium(16.0), color::WOOL);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| common::label(ui, "Only in the reaction tray", theme::body(text::SMALL), color::TEXT_2));
                    });
                    ui.add_space(6.0);
                    let cell = ((ui.available_width() - 3.0 * 10.0) / 4.0).max(70.0);
                    for row in Reaction::ALL.chunks(4) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for reaction in row {
                                let (rect, _) = ui.allocate_exact_size(vec2(cell, 96.0), Sense::hover());
                                ui.painter().rect_filled(rect, radius::M, color::SMOKE);
                                avatars.paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 12.0), Vec2::splat(54.0)), wish.character, *reaction, None, Source::Art, Color32::WHITE);
                                ui.painter().text(pos2(rect.center().x, rect.bottom() - 14.0), egui::Align2::CENTER_CENTER, reaction.label(), theme::medium(text::SMALL), color::WOOL);
                            }
                        });
                        ui.add_space(2.0);
                    }
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(egui::RichText::new("Profile faces are for your picture and seat. Reactions are a separate set of twelve, only for reacting to the film.").font(theme::body(text::SMALL)).color(color::TEXT_2)).wrap());
                });
            });
        });
        self.avatars = avatars;
        self.set_identity(pick);
        let _ = icons::paint;
    }
}
