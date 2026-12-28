//! Watch lists on Home: suggestions shared with friends (pasted titles, reels' links, IMDb
//! pages), a vote from each person, trailers, and who has a copy.

use crate::ld::avatar::Source;
use crate::ld::icons::Icon;
use crate::ld::theme;
use crate::ld::tokens::{color, radius, text};
use crate::ui_common::{self as common, Look};
use crate::ui_tonight::{Pill, pill, pill_at};
use crate::App;
use eframe::egui::{self, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use lamma_core::lists::{Entry, Standing, Vote, WatchList};
use lamma_core::history;
use lamma_core::tonight::words;

/// What a press on the lists asks for, done after drawing.
enum Want {
    Tab(String),
    NewList,
    Find(String, String),
    Pick(usize),
    NoMatch,
    Vote(String, String, Vote),
    Open(String, String),
    Trailer(String),
    StartRoom(String),
    Tonight(String, String),
    Rename(String, String),
    Leave(String),
}

/// The watch-list screens' own state, kept on the app.
#[derive(Default)]
pub struct ListsUi {
    /// Home shows the watch lists; otherwise the library.
    pub showing: bool,
    pub tab: Option<String>,
    pub paste: String,
    /// The entry open in the detail sheet: (list, entry).
    pub open: Option<(String, String)>,
    pub making: Option<NewList>,
    pub show_done: bool,
    /// The list whose name is being changed, and the new name so far.
    pub renaming: Option<(String, String)>,
    pub posters: std::collections::HashMap<String, egui::TextureHandle>,
}

pub struct NewList {
    pub name: String,
    pub with: Vec<String>,
}

impl App {
    pub(crate) fn list_poster(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.lists_ui.posters.get(path) {
            return Some(t.clone());
        }
        let folder = self.session.data_folder.clone()?;
        let file = history::poster_file(&folder, path);
        let Ok(bytes) = std::fs::read(&file) else {
            self.want_list_poster(path);
            return None;
        };
        let picture = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let pixels = egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture);
        let texture = ctx.load_texture(format!("list{path}"), pixels, egui::TextureOptions::LINEAR);
        self.lists_ui.posters.insert(path.to_string(), texture.clone());
        Some(texture)
    }

    /// Where a film on a list is on this computer, if it is.
    fn local_copy(&self, entry: &Entry) -> Option<String> {
        let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        self.history
            .movies
            .iter()
            .filter(|m| norm(&m.title) == norm(&entry.title) && (m.year.is_empty() || entry.year.is_empty() || m.year == entry.year))
            .map(|m| m.path.clone())
            .find(|p| std::path::Path::new(p).exists())
    }

    /// "Library" or "Watch lists": one switch over the lower half of Home, so the two never
    /// share the page. The words beside it say whose the chosen one is.
    pub(crate) fn shelf_switch(&mut self, ui: &mut Ui) {
        const TALL: f32 = 52.0;
        let waiting: usize = self.lists.all.iter().filter(|l| l.includes(&self.me)).map(|l| to_vote(l, &self.me)).sum();
        let font = theme::semibold(17.0);
        let names = [("Library", Icon::Library), ("Watch lists", Icon::Film)];
        let widths = names.map(|(words, _)| ui.painter().layout_no_wrap(words.to_owned(), font.clone(), color::WOOL).size().x + 66.0);
        let widths = [widths[0], widths[1] + if waiting > 0 { 30.0 } else { 0.0 }];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let (rect, _) = ui.allocate_exact_size(vec2(widths[0] + widths[1] + 10.0, TALL), Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(rect, radius::L, color::NIGHT_2);
            p.rect_stroke(rect, radius::L, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
            let first = Rect::from_min_size(rect.min + Vec2::splat(5.0), vec2(widths[0], TALL - 10.0));
            let second = Rect::from_min_size(first.right_top(), vec2(widths[1], TALL - 10.0));
            // The light part slides to the chosen side.
            let t = ui.ctx().animate_bool_with_time(Id::new("shelf-switch"), self.lists_ui.showing, if self.motion.reduced { 0.0 } else { 0.18 });
            let t = crate::ld::motion::ease_out_cubic(t);
            let lit = Rect::from_min_max(first.min + (second.min - first.min) * t, first.max + (second.max - first.max) * t);
            p.rect_filled(lit, radius::M, color::WOOL);
            for (i, (cell, (words, icon))) in [first, second].into_iter().zip(names).enumerate() {
                let on = self.lists_ui.showing == (i == 1);
                let response = ui.interact(cell, Id::new(("shelf", i)), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, words));
                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered() && !on, 0.12);
                p.rect_filled(cell, radius::M, color::WHITE_08.gamma_multiply(hover));
                let tone = color::TEXT_2.lerp_to_gamma(color::INK, if i == 1 { t } else { 1.0 - t }).lerp_to_gamma(color::WOOL, hover);
                crate::ld::icons::paint(&p, Rect::from_center_size(pos2(cell.left() + 27.0, cell.center().y), Vec2::splat(20.0)), icon, tone);
                p.text(pos2(cell.left() + 46.0, cell.center().y), egui::Align2::LEFT_CENTER, words, font.clone(), tone);
                if i == 1 && waiting > 0 {
                    let c = pos2(cell.right() - 24.0, cell.center().y);
                    p.circle_filled(c, 11.0, color::AMBER);
                    p.text(c, egui::Align2::CENTER_CENTER, waiting.min(99).to_string(), theme::mono_medium(12.0), color::INK);
                }
                theme::focus_ring(&p, cell, radius::M, &response);
                let tip = match (i, waiting) {
                    (0, _) => "What you watched on this computer".to_string(),
                    (_, 0) => "What you and your friends want to watch".to_string(),
                    (_, 1) => "1 film waits for your vote".to_string(),
                    (_, n) => format!("{n} films wait for your vote"),
                };
                if response.on_hover_text(tip).clicked() && !on {
                    self.lists_ui.showing = i == 1;
                    // The rows below arrive again.
                    self.screen_since = std::time::Instant::now() - std::time::Duration::from_millis(220);
                }
            }
            let words = if self.lists_ui.showing { "What to watch next. Each list is shared with the friends in it." } else { "What you watched. Only on this computer, friends never see it." };
            common::label(ui, words, theme::body(text::SMALL), color::TEXT_2);
        });
        ui.add_space(16.0);
    }

    /// The Watch lists part of Home.
    pub(crate) fn lists_section(&mut self, ui: &mut Ui) {
        let shown: Vec<WatchList> = self.lists.all.iter().filter(|l| l.includes(&self.me)).cloned().collect();
        if self.lists_ui.tab.as_ref().is_none_or(|t| !shown.iter().any(|l| l.id == *t)) {
            self.lists_ui.tab = shown.first().map(|l| l.id.clone());
        }
        let mut want: Option<Want> = None;
        let mut avatars = std::mem::take(&mut self.avatars);
        let me = self.me.clone();

        // The lists as tabs, what can be done with the open one, and a new one.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for list in &shown {
                let on = self.lists_ui.tab.as_deref() == Some(list.id.as_str());
                let pending = to_vote(list, &self.me);
                let tab = list_tab(ui, &mut avatars, list, on, pending);
                if tab.clicked() {
                    want = Some(Want::Tab(list.id.clone()));
                }
                // Rename it or leave it: a right-click on any tab, or the dots beside the open one.
                tab.context_menu(|ui| {
                    if let Some(chosen) = list_menu(ui, &mut self.lists_ui.renaming, list, &me) {
                        want = Some(chosen);
                        ui.close_menu();
                    }
                });
                if on {
                    let id = Id::new("list-menu");
                    let dots = dots_button(ui, "Rename or leave this list");
                    if dots.clicked() {
                        self.lists_ui.renaming = None;
                        ui.memory_mut(|m| m.toggle_popup(id));
                    }
                    egui::popup::popup_below_widget(ui, id, &dots, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                        ui.set_min_width(250.0);
                        if let Some(chosen) = list_menu(ui, &mut self.lists_ui.renaming, list, &me) {
                            want = Some(chosen);
                            ui.memory_mut(|m| m.close_popup());
                        }
                    });
                }
            }
            if new_list_button(ui).clicked() {
                want = Some(Want::NewList);
            }
        });
        ui.add_space(14.0);

        let Some(list) = self.lists_ui.tab.as_ref().and_then(|t| shown.iter().find(|l| l.id == *t)).cloned() else {
            common::label(ui, "Make a list with friends: the films and series you send each other land here, so nothing gets lost in the chat.", theme::body(text::BODY), color::TEXT_2);
            ui.add_space(30.0);
            self.avatars = avatars;
            if let Some(Want::NewList) = want {
                self.lists_ui.making = Some(NewList { name: String::new(), with: Vec::new() });
            }
            return;
        };

        // Paste a title or a link.
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 130.0).max(200.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.lists_ui.paste)
                    .id(Id::new("list-paste"))
                    .hint_text("Paste a title, a YouTube link, or an IMDb page…")
                    .font(theme::body(text::BODY))
                    .margin(vec2(14.0, 11.0))
                    .desired_width(width),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (common::button(ui, "Find", Some(crate::ld::icons::Icon::Search), Look::Amber, !self.lists_ui.paste.trim().is_empty()).clicked() || enter) && !self.lists_ui.paste.trim().is_empty() {
                want = Some(Want::Find(list.id.clone(), self.lists_ui.paste.clone()));
            }
        });

        // What the paste could be: choose.
        if let Some(m) = self.matching.as_ref().filter(|m| m.list == list.id) {
            ui.add_space(10.0);
            match &m.found {
                None => {
                    common::label(ui, format!("Looking for \"{}\"…", short(&m.asked, 60)), theme::body(text::SMALL), color::TEXT_2);
                }
                Some(Err(error)) => {
                    ui.horizontal(|ui| {
                        common::label(ui, error, theme::body(text::SMALL), color::WARN);
                        if common::button(ui, "Close", None, Look::Plain, true).clicked() {
                            want = Some(Want::NoMatch);
                        }
                    });
                }
                Some(Ok(found)) if found.is_empty() => {
                    ui.horizontal(|ui| {
                        common::label(ui, format!("Nothing matches \"{}\". Try the film's name.", short(&m.asked, 50)), theme::body(text::SMALL), color::WARN);
                        if common::button(ui, "Close", None, Look::Plain, true).clicked() {
                            want = Some(Want::NoMatch);
                        }
                    });
                }
                Some(Ok(found)) => {
                    let found = found.clone();
                    ui.horizontal(|ui| {
                        common::label(ui, "Which one is it?", theme::medium(text::BODY), color::WOOL);
                        if common::button(ui, "None of these", None, Look::Plain, true).clicked() {
                            want = Some(Want::NoMatch);
                        }
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::horizontal().id_salt("matches").auto_shrink([false, true]).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for (i, f) in found.iter().enumerate() {
                                let poster = f.poster.clone().and_then(|p| self.list_poster(ui.ctx(), &p));
                                let (rect, response) = ui.allocate_exact_size(vec2(236.0, 92.0), Sense::click());
                                let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                                let p = ui.painter();
                                p.rect_filled(rect, radius::PANEL, color::NIGHT_2);
                                p.rect_filled(rect, radius::PANEL, color::WHITE_08.gamma_multiply(hover));
                                p.rect_stroke(rect, radius::PANEL, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER, hover)), StrokeKind::Inside);
                                let art = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(48.0, 72.0));
                                poster_art(p, art, poster.as_ref());
                                let x = art.right() + 12.0;
                                let title = common::elided(p, &f.title, theme::semibold(14.0), color::WOOL, rect.right() - x - 10.0);
                                p.galley(pos2(x, rect.top() + 14.0), title, color::WOOL);
                                let kind = if f.series { "Series" } else { "Film" };
                                let line = [kind.to_string(), f.year.clone(), if f.rating > 0.0 { format!("★ {:.1}", f.rating) } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                                p.text(pos2(x, rect.top() + 38.0), egui::Align2::LEFT_TOP, line, theme::mono(11.5), color::TEXT_2);
                                p.text(pos2(x, rect.bottom() - 26.0), egui::Align2::LEFT_TOP, "Add to the list", theme::medium(text::SMALL), color::AMBER.gamma_multiply(0.6 + 0.4 * hover));
                                if response.on_hover_text(short(&f.overview, 300)).clicked() {
                                    want = Some(Want::Pick(i));
                                }
                            }
                        });
                    });
                }
            }
        }
        ui.add_space(14.0);

        // The entries: ready first, then the ones still being voted on.
        let entries: Vec<Entry> = list.shown().into_iter().cloned().collect();
        let ready: Vec<&Entry> = entries.iter().filter(|e| list.standing(e) == Standing::Ready).collect();
        let voting: Vec<&Entry> = entries.iter().filter(|e| list.standing(e) == Standing::Voting).collect();
        let done: Vec<&Entry> = entries.iter().filter(|e| matches!(list.standing(e), Standing::Watched | Standing::Dropped)).collect();
        if entries.is_empty() {
            let who: Vec<String> = list.people().filter(|p| p.id != self.me).map(|p| p.name.clone()).collect();
            let words = if who.is_empty() { "Nothing here yet. Paste a title or a link above.".to_string() } else { format!("Nothing here yet. Paste a title or a reel's link above; {} sees it too.", who.join(" and ")) };
            common::label(ui, words, theme::body(text::BODY), color::TEXT_2);
        }
        for (heading, group) in [("Everyone's in", &ready), ("Still deciding", &voting)] {
            if group.is_empty() {
                continue;
            }
            common::label(ui, format!("{heading} · {}", group.len()), theme::medium(text::SMALL), color::TEXT_2);
            ui.add_space(6.0);
            self.entry_row(ui, &mut avatars, &list, group, &mut want);
            ui.add_space(14.0);
        }
        if !done.is_empty() {
            let words = format!("{} watched or dropped", done.len());
            if common::button(ui, if self.lists_ui.show_done { "Hide them".to_string() } else { words }.as_str(), None, Look::Plain, true).clicked() {
                self.lists_ui.show_done = !self.lists_ui.show_done;
            }
            if self.lists_ui.show_done {
                ui.add_space(6.0);
                self.entry_row(ui, &mut avatars, &list, &done, &mut want);
            }
        }
        ui.add_space(30.0);
        self.avatars = avatars;

        match want {
            Some(Want::Tab(id)) => {
                self.lists_ui.tab = Some(id);
                self.matching = None;
            }
            Some(Want::NewList) => self.lists_ui.making = Some(NewList { name: String::new(), with: Vec::new() }),
            Some(Want::Find(list, text)) => {
                self.find_for_list(&list, &text);
                self.lists_ui.paste.clear();
            }
            Some(Want::Pick(i)) => {
                if let Some(m) = self.matching.take() {
                    if let Some(Ok(found)) = &m.found {
                        if let Some(f) = found.get(i) {
                            let source = m.source.clone().or_else(|| (!m.asked.starts_with("http")).then(|| m.asked.clone()));
                            self.add_to_list(&m.list, f, source);
                        }
                    }
                }
            }
            Some(Want::NoMatch) => self.matching = None,
            Some(Want::Vote(l, e, v)) => self.vote(&l, &e, v),
            Some(Want::Open(l, e)) => self.lists_ui.open = Some((l, e)),
            Some(Want::Trailer(key)) => ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://www.youtube.com/watch?v={key}"))),
            Some(Want::StartRoom(path)) => self.resume_together(&path, 0.0),
            Some(Want::Tonight(l, e)) => self.set_tonight(&l, &e),
            Some(Want::Rename(id, name)) => {
                self.lists_ui.renaming = None;
                if !name.trim().is_empty() {
                    self.rename_list(&id, &name);
                }
            }
            Some(Want::Leave(id)) => {
                self.lists_ui.renaming = None;
                self.leave_list(&id);
            }
            None => {}
        }
    }

    fn entry_row(&mut self, ui: &mut Ui, avatars: &mut crate::ld::avatar::AvatarKit, list: &WatchList, group: &[&Entry], want: &mut Option<Want>) {
        egui::ScrollArea::horizontal().id_salt(("entries", &list.id, group.first().map(|e| e.id.clone()))).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for entry in group {
                    let poster = entry.poster.clone().and_then(|p| self.list_poster(ui.ctx(), &p));
                    let local = self.local_copy(entry);
                    let (rect, response) = ui.allocate_exact_size(vec2(170.0, 342.0), Sense::click());
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
                    let p = ui.painter().clone();
                    let art = Rect::from_min_size(rect.min, vec2(170.0, 240.0)).translate(vec2(0.0, -3.0 * hover));
                    poster_art(&p, art, poster.as_ref());
                    let standing = list.standing(entry);
                    if standing == Standing::Watched {
                        p.rect_filled(art, radius::M, Color32::from_black_alpha(140));
                        p.text(art.center(), egui::Align2::CENTER_CENTER, "Watched", theme::semibold(16.0), color::WOOL);
                    }
                    // Faces of who's in (bright) and who dropped it (faded), on the poster.
                    let mut x = art.left() + 8.0;
                    for person in list.people() {
                        let Some(vote) = entry.vote_of(&person.id) else { continue };
                        let face = Rect::from_min_size(pos2(x, art.bottom() - 34.0), Vec2::splat(26.0));
                        p.circle_filled(face.center(), 14.5, color::NIGHT.gamma_multiply(0.9));
                        let tint = if vote == Vote::In { Color32::WHITE } else { Color32::from_gray(90) };
                        avatars.paint(&p, face, person.identity.character, person.identity.face, None, Source::Auto, tint);
                        x += 22.0;
                    }
                    let title = common::elided(&p, &entry.title, theme::semibold(15.0), color::WOOL, rect.width());
                    p.galley(pos2(rect.left(), art.bottom() + 10.0), title, color::WOOL);
                    let length = match (entry.series, entry.length) {
                        (_, 0) => String::new(),
                        (true, n) => format!("{n} season{}", if n == 1 { "" } else { "s" }),
                        (false, n) => format!("{} h {:02}", n / 60, n % 60),
                    };
                    let line = [entry.year.clone(), length].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                    p.text(pos2(rect.left(), art.bottom() + 32.0), egui::Align2::LEFT_TOP, line, theme::mono(11.5), color::TEXT_2);
                    // Who has it.
                    let holders: Vec<String> = list.holders(&entry.id).into_iter().filter(|h| h.id != self.me).map(|h| h.name.clone()).collect();
                    let have = if local.is_some() { "You have it".to_string() } else if !holders.is_empty() { format!("{} has it", holders.join(", ")) } else { String::new() };
                    if !have.is_empty() {
                        p.text(pos2(rect.left(), art.bottom() + 50.0), egui::Align2::LEFT_TOP, have, theme::medium(11.5), color::TEAL);
                    }
                    // Everyone's in: it can be tonight. A vote is changed in the details.
                    let tonight = standing == Standing::Ready && list.people().count() > 1;
                    if tonight {
                        let button = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 34.0), vec2(rect.width(), 34.0));
                        let set = self.evening_of(&list.id, &entry.id).map(words::heading);
                        let look = if set.is_some() { Pill::Smoke } else { Pill::Amber };
                        let pressed = if self.films_open() { pill_at(ui, button, &entry.id, set.as_deref().unwrap_or(words::TONIGHT), Some(Icon::Moon), look, 14.0) } else { common::locked(ui, button, &entry.id, words::TONIGHT) };
                        if pressed.clicked() {
                            *want = Some(Want::Tonight(list.id.clone(), entry.id.clone()));
                        }
                    }
                    // Your vote.
                    let mine = entry.vote_of(&self.me);
                    let row = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 30.0), vec2(rect.width(), 30.0));
                    let half = (row.width() - 6.0) / 2.0;
                    for (i, (words, vote)) in [("I'm in", Vote::In), ("Drop", Vote::Drop)].into_iter().enumerate().take(if tonight { 0 } else { 2 }) {
                        let b = Rect::from_min_size(row.min + vec2(i as f32 * (half + 6.0), 0.0), vec2(half, 30.0));
                        let r = ui.interact(b, Id::new(("vote", &list.id, &entry.id, i)), Sense::click());
                        let on = mine == Some(vote);
                        let lit = ui.ctx().animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1);
                        let fill = if on { if vote == Vote::In { color::AMBER } else { color::WHITE_16 } } else { color::WHITE_08 };
                        p.rect_filled(b, radius::PILL, fill);
                        p.rect_filled(b, radius::PILL, color::WHITE_08.gamma_multiply(lit));
                        p.text(b.center(), egui::Align2::CENTER_CENTER, words, theme::medium(text::SMALL), if on && vote == Vote::In { color::INK } else { color::WOOL });
                        if r.clicked() {
                            *want = Some(Want::Vote(list.id.clone(), entry.id.clone(), vote));
                        }
                    }
                    // Hover: trailer and start, on the poster.
                    if hover > 0.01 {
                        let mut y = art.top() + 8.0;
                        if let Some(key) = &entry.trailer {
                            let b = Rect::from_min_size(pos2(art.right() - 84.0, y), vec2(76.0, 28.0));
                            let r = ui.interact(b, Id::new(("trailer", &entry.id)), Sense::click());
                            p.rect_filled(b, radius::PILL, Color32::from_black_alpha((190.0 * hover) as u8));
                            p.text(b.center(), egui::Align2::CENTER_CENTER, "▶ Trailer", theme::medium(text::SMALL), color::WOOL.gamma_multiply(hover));
                            if r.clicked() {
                                *want = Some(Want::Trailer(key.clone()));
                            }
                            y += 34.0;
                        }
                        if let Some(path) = &local {
                            let b = Rect::from_min_size(pos2(art.right() - 84.0, y), vec2(76.0, 28.0));
                            let r = ui.interact(b, Id::new(("start", &entry.id)), Sense::click()).on_hover_text("Start a room with your copy");
                            p.rect_filled(b, radius::PILL, color::AMBER.gamma_multiply(hover));
                            p.text(b.center(), egui::Align2::CENTER_CENTER, "Watch", theme::semibold(text::SMALL), color::INK.gamma_multiply(hover));
                            if r.clicked() {
                                *want = Some(Want::StartRoom(path.clone()));
                            }
                        }
                    }
                    if response.on_hover_text("Details, trailer, and moving it to another list").clicked() && want.is_none() {
                        *want = Some(Want::Open(list.id.clone(), entry.id.clone()));
                    }
                }
            });
        });
    }

    /// The sheets that sit over Home: a new list, and an entry's details.
    pub(crate) fn lists_sheets(&mut self, ctx: &egui::Context) {
        if self.lists_ui.making.is_some() {
            self.new_list_sheet(ctx);
        }
        if self.lists_ui.open.is_some() {
            self.entry_sheet(ctx);
        }
    }

    fn new_list_sheet(&mut self, ctx: &egui::Context) {
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut cancel = false;
        let mut create = false;
        let friends: Vec<(String, String, crate::Identity)> = self.friends.iter().map(|f| (f.id.clone(), f.name.clone(), f.identity)).collect();
        let mut avatars = std::mem::take(&mut self.avatars);
        let tall = 250.0 + 44.0 * (friends.len().clamp(1, 5) as f32);
        sheet(ctx, "new-list", vec2(460.0, tall), &mut close, |ui| {
            let Some(making) = self.lists_ui.making.as_mut() else { return };
            common::label(ui, "New watch list", theme::semibold(20.0), color::WOOL);
            ui.add_space(14.0);
            ui.add(egui::TextEdit::singleline(&mut making.name).hint_text("Name, like \"Friday nights\"").font(theme::body(text::BODY)).margin(vec2(14.0, 11.0)).desired_width(f32::INFINITY).char_limit(40));
            ui.add_space(14.0);
            common::label(ui, if friends.is_empty() { "Friends appear here once you've watched together." } else { "With" }, theme::body(text::SMALL), color::TEXT_2);
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for (id, name, identity) in &friends {
                    let on = making.with.contains(id);
                    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                    let hover = ui.ctx().animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1);
                    ui.painter().rect_filled(rect, radius::M, color::WHITE_08.gamma_multiply(hover + if on { 0.6 } else { 0.0 }));
                    let face = Rect::from_min_size(rect.min + vec2(8.0, 6.0), Vec2::splat(32.0));
                    avatars.paint(ui.painter(), face, identity.character, identity.face, Some(identity.badge), Source::Auto, Color32::WHITE);
                    ui.painter().text(pos2(face.right() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, name, theme::medium(text::BODY), color::WOOL);
                    if on {
                        crate::ld::icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), Vec2::splat(18.0)), crate::ld::icons::Icon::Check, color::AMBER);
                    }
                    if r.clicked() {
                        if on {
                            making.with.retain(|x| x != id);
                        } else {
                            making.with.push(id.clone());
                        }
                    }
                }
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if common::button(ui, "Make the list", Some(crate::ld::icons::Icon::Plus), Look::Amber, true).clicked() {
                    create = true;
                }
                if common::button(ui, "Cancel", None, Look::Plain, true).clicked() {
                    cancel = true;
                }
            });
        });
        self.avatars = avatars;
        if create {
            if let Some(making) = self.lists_ui.making.take() {
                let id = self.new_list(&making.name, &making.with);
                self.lists_ui.tab = Some(id);
            }
        } else if close || cancel {
            self.lists_ui.making = None;
        }
    }

    fn entry_sheet(&mut self, ctx: &egui::Context) {
        let Some((list_id, entry_id)) = self.lists_ui.open.clone() else { return };
        let Some(list) = self.lists.all.iter().find(|l| l.id == list_id).cloned() else {
            self.lists_ui.open = None;
            return;
        };
        let Some(entry) = list.entries.iter().find(|e| e.id == entry_id).cloned() else {
            self.lists_ui.open = None;
            return;
        };
        let others: Vec<(String, String)> = self.lists.all.iter().filter(|l| l.id != list_id && l.includes(&self.me)).map(|l| (l.id.clone(), l.name.clone())).collect();
        let poster = entry.poster.clone().and_then(|p| self.list_poster(ctx, &p));
        let local = self.local_copy(&entry);
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        enum Act {
            Vote(Vote),
            Trailer(String),
            Source(String),
            Watched,
            Remove,
            Move(String, bool),
            Start(String),
            Tonight,
        }
        let mut act = None;
        let mut avatars = std::mem::take(&mut self.avatars);
        let me = self.me.clone();
        let ready = list.standing(&entry) == Standing::Ready && list.people().count() > 1;
        sheet(ctx, "entry", vec2(640.0, 444.0), &mut close, |ui| {
            ui.horizontal_top(|ui| {
                let (art, _) = ui.allocate_exact_size(vec2(180.0, 270.0), Sense::hover());
                poster_art(ui.painter(), art, poster.as_ref());
                ui.add_space(18.0);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    common::label(ui, &entry.title, theme::semibold(24.0), color::WOOL);
                    let length = match (entry.series, entry.length) {
                        (_, 0) => String::new(),
                        (true, n) => format!("{n} season{}", if n == 1 { "" } else { "s" }),
                        (false, n) => format!("{} h {:02}", n / 60, n % 60),
                    };
                    let facts = [if entry.series { "Series".to_string() } else { "Film".to_string() }, entry.year.clone(), length, if entry.rating > 0.0 { format!("★ {:.1}", entry.rating) } else { String::new() }, entry.genres.join(", ")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                    common::label(ui, facts, theme::mono(text::SMALL), color::TEXT_2);
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                        ui.label(egui::RichText::new(&entry.overview).font(theme::body(text::BODY)).color(color::WOOL));
                    });
                    ui.add_space(10.0);
                    let adder = list.members.iter().find(|p| p.id == entry.added_by).map_or("Someone".to_string(), |p| if p.id == me { "You".to_string() } else { p.name.clone() });
                    common::label(ui, format!("{adder} added it {}", crate::ui_friends::when(entry.added_at)), theme::body(text::SMALL), color::TEXT_3);
                    if let Some(source) = &entry.source {
                        let words = if source.starts_with("http") { format!("From {}", short(source, 48)) } else { format!("Found by \"{}\"", short(source, 48)) };
                        if source.starts_with("http") {
                            let r = ui.add(egui::Label::new(egui::RichText::new(words).font(theme::body(text::SMALL)).color(color::TEXT_2).underline()).sense(Sense::click()));
                            if r.on_hover_text("Open where it came from").clicked() {
                                act = Some(Act::Source(source.clone()));
                            }
                        } else {
                            common::label(ui, words, theme::body(text::SMALL), color::TEXT_2);
                        }
                    }
                    ui.add_space(8.0);
                    // Everyone's vote.
                    ui.horizontal_wrapped(|ui| {
                        for person in list.people() {
                            let vote = entry.vote_of(&person.id);
                            let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                            let tint = match vote {
                                Some(Vote::In) => Color32::WHITE,
                                Some(Vote::Drop) => Color32::from_gray(80),
                                None => Color32::from_gray(150),
                            };
                            avatars.paint(ui.painter(), rect, person.identity.character, person.identity.face, None, Source::Auto, tint);
                            let words = match vote {
                                Some(Vote::In) => "in",
                                Some(Vote::Drop) => "dropped it",
                                None => "hasn't voted",
                            };
                            common::label(ui, format!("{} {words}", if person.id == me { "You" } else { &person.name }), theme::body(text::SMALL), color::TEXT_2);
                            ui.add_space(6.0);
                        }
                    });
                });
            });
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let mine = entry.vote_of(&me);
                let tonight = |ui: &mut Ui| if self.films_open() { pill(ui, words::TONIGHT, Some(Icon::Moon), Pill::Amber, 44.0) } else { common::locked_button(ui, words::TONIGHT) };
                if ready && tonight(ui).clicked() {
                    act = Some(Act::Tonight);
                }
                if common::button(ui, "I'm in", Some(crate::ld::icons::Icon::Check), if mine == Some(Vote::In) { Look::Amber } else { Look::Plain }, true).clicked() {
                    act = Some(Act::Vote(Vote::In));
                }
                if common::button(ui, "Drop", Some(crate::ld::icons::Icon::Close), Look::Plain, true).clicked() {
                    act = Some(Act::Vote(Vote::Drop));
                }
                if let Some(key) = &entry.trailer {
                    if common::button(ui, "Trailer", Some(crate::ld::icons::Icon::Play), Look::Plain, true).on_hover_text("Opens on YouTube").clicked() {
                        act = Some(Act::Trailer(key.clone()));
                    }
                }
                if let Some(path) = &local {
                    if common::button(ui, "Watch it now", Some(crate::ld::icons::Icon::Film), Look::Amber, true).on_hover_text("Start a room with your copy").clicked() {
                        act = Some(Act::Start(path.clone()));
                    }
                }
                if common::button(ui, if entry.watched_at > 0 { "Not watched" } else { "Watched" }, None, Look::Plain, true).clicked() {
                    act = Some(Act::Watched);
                }
                for (id, name) in &others {
                    if common::button(ui, &format!("Move to {name}"), None, Look::Plain, true).on_hover_text("Right-click to copy instead").clicked() {
                        act = Some(Act::Move(id.clone(), false));
                    }
                }
                if common::button(ui, "Remove", None, Look::Danger, true).on_hover_text("Takes it off the list for everyone").clicked() {
                    act = Some(Act::Remove);
                }
            });
        });
        self.avatars = avatars;
        match act {
            Some(Act::Vote(v)) => self.vote(&list_id, &entry_id, v),
            Some(Act::Trailer(key)) => ctx.open_url(egui::OpenUrl::new_tab(format!("https://www.youtube.com/watch?v={key}"))),
            Some(Act::Source(url)) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Some(Act::Watched) => self.mark_watched(&list_id, &entry_id),
            Some(Act::Remove) => {
                self.remove_from_list(&list_id, &entry_id);
                close = true;
            }
            Some(Act::Move(to, keep)) => {
                self.move_entry(&list_id, &entry_id, &to, keep);
                close = true;
            }
            Some(Act::Start(path)) => {
                self.resume_together(&path, 0.0);
                close = true;
            }
            Some(Act::Tonight) => {
                self.set_tonight(&list_id, &entry_id);
                close = true;
            }
            None => {}
        }
        if close {
            self.lists_ui.open = None;
        }
    }
}

/// A sheet over everything, with a dark veil; a click on the veil closes it.
fn sheet(ctx: &egui::Context, id: &str, size: Vec2, close: &mut bool, body: impl FnOnce(&mut Ui)) {
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new((id, "veil"))).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (veil, response) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(veil, 0.0, Color32::from_black_alpha(160));
        if response.clicked() {
            *close = true;
        }
    });
    let size = vec2(size.x.min(screen.width() - 32.0), size.y.min(screen.height() - 32.0));
    let rect = Rect::from_center_size(screen.center(), size);
    egui::Area::new(Id::new((id, "sheet"))).order(egui::Order::Tooltip).fixed_pos(rect.min).show(ctx, |ui| {
        ui.painter().rect_filled(rect, CornerRadius::same(22), color::NIGHT_2);
        ui.painter().rect_stroke(rect, CornerRadius::same(22), Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(24.0)), |ui| {
            ui.set_clip_rect(rect.shrink(2.0));
            body(ui);
        });
    });
}

/// How many films on this list still wait for my vote.
fn to_vote(list: &WatchList, me: &str) -> usize {
    list.shown().iter().filter(|e| e.vote_of(me).is_none() && list.standing(e) == Standing::Voting).count()
}

/// Who is in the list, its name to change, and the way out of it.
fn list_menu(ui: &mut Ui, renaming: &mut Option<(String, String)>, list: &WatchList, me: &str) -> Option<Want> {
    let mut chosen = None;
    if renaming.as_ref().is_none_or(|(id, _)| *id != list.id) {
        *renaming = Some((list.id.clone(), list.name.clone()));
    }
    let (_, draft) = renaming.as_mut()?;
    ui.add_space(2.0);
    let others: Vec<String> = list.people().filter(|p| p.id != me).map(|p| p.name.clone()).collect();
    common::label(ui, if others.is_empty() { "Only you are in this list".to_string() } else { format!("With {}", others.join(", ")) }, theme::body(text::SMALL), color::TEXT_2);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let field = ui.add(egui::TextEdit::singleline(draft).font(theme::body(text::BODY)).margin(vec2(10.0, 7.0)).desired_width(160.0).char_limit(40));
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button("Rename").clicked() || enter {
            chosen = Some(Want::Rename(list.id.clone(), draft.clone()));
        }
    });
    ui.add_space(4.0);
    if ui.button(egui::RichText::new("Leave this list").color(color::BAD)).on_hover_text("It disappears here; your friends keep it").clicked() {
        chosen = Some(Want::Leave(list.id.clone()));
    }
    chosen
}

/// "New list", as tall as the tabs beside it.
fn new_list_button(ui: &mut Ui) -> egui::Response {
    let words = ui.painter().layout_no_wrap("New list".to_owned(), theme::medium(text::SMALL), color::WOOL);
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 52.0, 36.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New list"));
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    let p = ui.painter();
    p.rect_filled(rect, radius::PILL, color::WHITE_08.gamma_multiply(hover));
    p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
    crate::ld::icons::paint(p, Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), Vec2::splat(16.0)), Icon::Plus, color::WOOL);
    p.galley(pos2(rect.left() + 36.0, rect.center().y - words.size().y / 2.0), words, color::WOOL);
    theme::focus_ring(p, rect, radius::PILL, &response);
    response
}

/// Three dots in a circle, as tall as the tabs beside it.
fn dots_button(ui: &mut Ui, tip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, radius::PILL, color::WHITE_08.gamma_multiply(0.5 + hover));
    crate::ld::icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), Icon::More, color::WOOL);
    theme::focus_ring(ui.painter(), rect, radius::PILL, &response);
    response.on_hover_text(tip)
}

/// A poster, or a quiet placeholder while it loads.
pub(crate) fn poster_art(painter: &egui::Painter, rect: Rect, texture: Option<&egui::TextureHandle>) {
    match texture {
        Some(t) => {
            painter.add(egui::epaint::RectShape::filled(rect, radius::M, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
        None => {
            painter.rect_filled(rect, radius::M, color::WHITE_08);
            crate::ld::icons::paint(painter, Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height()) * 0.3)), crate::ld::icons::Icon::Film, color::TEXT_3);
        }
    }
}

/// One tab: the list's name, its people's faces, and how many wait for your vote.
fn list_tab(ui: &mut Ui, avatars: &mut crate::ld::avatar::AvatarKit, list: &WatchList, on: bool, pending: usize) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(list.name.clone(), theme::medium(text::SMALL), color::WOOL);
    let faces = list.people().count().min(3) as f32;
    let width = 14.0 + faces * 14.0 + 10.0 + galley.size().x + if pending > 0 { 28.0 } else { 0.0 } + 14.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    let p = ui.painter();
    p.rect_filled(rect, radius::PILL, if on { color::WHITE_16 } else { color::WHITE_08.gamma_multiply(0.5 + hover) });
    if on {
        p.rect_stroke(rect, radius::PILL, Stroke::new(1.0_f32, color::WOOL.gamma_multiply(0.5)), StrokeKind::Inside);
    }
    let mut x = rect.left() + 12.0;
    for person in list.people().take(3) {
        let face = Rect::from_min_size(pos2(x, rect.center().y - 11.0), Vec2::splat(22.0));
        avatars.paint(p, face, person.identity.character, person.identity.face, None, Source::Auto, Color32::WHITE);
        x += 14.0;
    }
    x += 18.0;
    p.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley.clone(), color::WOOL);
    if pending > 0 {
        let c = pos2(x + galley.size().x + 16.0, rect.center().y);
        p.circle_filled(c, 9.0, color::AMBER);
        p.text(c, egui::Align2::CENTER_CENTER, pending.min(99).to_string(), theme::mono_medium(10.5), color::INK);
    }
    theme::focus_ring(p, rect, radius::PILL, &response);
    response.on_hover_text(format!("{} · {}", list.name, list.people().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")))
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n.saturating_sub(1)).collect::<String>() + "…" } else { s.to_string() }
}
