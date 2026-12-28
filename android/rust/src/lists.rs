//! Watch lists with friends: on Home, the sheets for finding a film, voting on one and making
//! a list, and whatever another app shares with Lamma (a link, a title).

use crate::glide::Glide;
use crate::app::{App, Ask};
use crate::field::Writing;
use crate::home::{broken, line, names};
use crate::room::{Over, top};
use egui::epaint::RectShape;
use egui::{Align2, Color32, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::history;
use lamma_core::lists::{Entry, Standing, Vote, WatchList};
use lamma_core::tmdb::Found;
use lamma_core::tonight::words;
use lamma_design::avatar::Source;
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::sheet::Floor;
use lamma_design::mobile::shelf::Shelf;
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, EDGE, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color, tokens::radius};

const POSTER: Vec2 = vec2(124.0, 186.0);

#[derive(Default)]
pub struct Lists {
    /// The list on Home.
    tab: Option<String>,
    pub tabs: Shelf,
    pub films: Shelf,
    /// What is typed or was shared, to look up.
    words: String,
    /// Looking something up since the sheet opened.
    asked: bool,
    /// Shared before there was any list to put it on.
    waiting: bool,
    /// A new list's name and friends; also the name being changed.
    name: String,
    with: Vec<String>,
    /// The film in the sheet: its list, itself, and our copy of it with its size.
    entry: Option<(String, String, Option<(String, u64)>)>,
    /// Choosing where it goes, and whether it also stays.
    moving: Option<bool>,
}

/// What to look up in words shared by another app: the link when there is one ("Look at this!
/// https://…"), otherwise all of them.
fn worth_finding(shared: &str) -> &str {
    let link = [shared.find("https://"), shared.find("http://")].into_iter().flatten().min();
    link.map_or(shared.trim(), |at| shared[at..].split_whitespace().next().unwrap_or_default())
}

/// "tiktok.com" in "https://www.tiktok.com/@someone/video/1"; nothing for anything but a link.
fn site(source: &str) -> Option<&str> {
    let rest = source.strip_prefix("https://").or_else(|| source.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    Some(host.strip_prefix("www.").unwrap_or(host)).filter(|h| !h.is_empty())
}

/// "Film · 2019 · 2 h 11 · ★ 8.1".
fn facts(series: bool, year: &str, length: u32, rating: f32) -> String {
    let length = match (series, length) {
        (_, 0) => String::new(),
        (true, 1) => "1 season".into(),
        (true, n) => format!("{n} seasons"),
        (false, n) => crate::lobby::runtime(n),
    };
    let rating = if rating > 0.0 { format!("★ {rating:.1}") } else { String::new() };
    [if series { "Series" } else { "Film" }, year, &length, &rating].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// What a card says under the title, and how it stands out.
fn note(list: &WatchList, entry: &Entry, me: &str) -> (String, Color32) {
    match list.standing(entry) {
        Standing::Watched => ("Watched".into(), color::TEXT_3),
        Standing::Dropped => ("Dropped".into(), color::TEXT_3),
        Standing::Ready if list.people().count() > 1 => ("Everyone's in".into(), color::TEAL),
        Standing::Voting if entry.vote_of(me).is_none() => ("Your vote?".into(), color::AMBER),
        _ => (if entry.year.is_empty() { facts(entry.series, "", 0, 0.0) } else { entry.year.clone() }, color::TEXT_3),
    }
}

/// Ready first, then what is still being voted on; watched and dropped at the end.
fn in_order(list: &WatchList) -> Vec<Entry> {
    let mut entries: Vec<Entry> = list.shown().into_iter().cloned().collect();
    entries.sort_by_key(|e| match list.standing(e) {
        Standing::Ready => 0,
        Standing::Voting => 1,
        Standing::Watched | Standing::Dropped => 2,
    });
    entries
}

pub fn poster(p: &egui::Painter, at: Rect, picture: Option<&TextureHandle>, corner: u8) {
    match picture {
        Some(picture) => {
            p.add(RectShape::filled(at, corner, Color32::WHITE).with_texture(picture.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
        }
        None => {
            p.rect_filled(at, corner, color::SMOKE);
            icons::paint(p, Rect::from_center_size(at.center(), Vec2::splat(at.width() * 0.3)), Icon::Film, color::TEXT_3);
        }
    }
}

impl App {
    /// A list's poster; it is fetched once, and shows when it is here.
    pub fn list_poster(&mut self, ui: &Ui, path: Option<&String>) -> Option<TextureHandle> {
        let path = path?;
        if let Some(Some(picture)) = self.posters.get(path) {
            return Some(picture.clone());
        }
        let Ok(bytes) = std::fs::read(history::poster_file(&self.folder, path)) else {
            self.session.want_list_poster(path);
            return None;
        };
        let rgba = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
        let picture = ui.ctx().load_texture(format!("poster{path}"), pixels, egui::TextureOptions::LINEAR);
        self.posters.insert(path.clone(), Some(picture.clone()));
        Some(picture)
    }

    fn my_lists(&self) -> Vec<WatchList> {
        self.session.lists.all.iter().filter(|l| l.includes(&self.session.me)).cloned().collect()
    }

    /// The list showing on Home: the one chosen, or the first.
    fn current_list(&self) -> Option<WatchList> {
        let mine = self.my_lists();
        mine.iter().find(|l| Some(&l.id) == self.lists.tab.as_ref()).or(mine.first()).cloned()
    }

    /// Something another app shared. It opens the sheet that finds it, searching already.
    pub fn shared(&mut self, words: &str) {
        self.typing.close(&mut self.asks);
        self.join.open = false;
        let words = worth_finding(words).to_string();
        self.open_find(&words);
    }

    fn open_find(&mut self, words: &str) {
        self.lists.words = words.chars().take(600).collect();
        self.lists.asked = false;
        self.session.matching = None;
        match self.current_list() {
            None => self.open_new_list(true),
            Some(list) => {
                self.open_over(Over::Find);
                self.look_up(&list.id);
            }
        }
    }

    fn look_up(&mut self, list: &str) {
        if !self.lists.words.trim().is_empty() {
            let words = self.lists.words.clone();
            self.session.find_for_list(list, &words);
            self.lists.asked = self.session.matching.is_some();
        }
    }

    pub fn start_list(&mut self) {
        self.open_new_list(false);
    }

    fn open_new_list(&mut self, waiting: bool) {
        (self.lists.name, self.lists.with, self.lists.waiting) = (String::new(), Vec::new(), waiting);
        self.open_over(Over::NewList);
    }

    /// The lists on Home, drawn down from `y`. Returns where they end.
    pub fn lists_section(&mut self, ui: &mut Ui, page: Rect, y: f32) -> f32 {
        let mine = self.my_lists();
        if mine.is_empty() && self.session.friends.list.is_empty() {
            return y;
        }
        let p = ui.painter().clone();
        let (left, right) = (page.left() + EDGE, page.right() - EDGE);
        let title = widgets::heading(&p, pos2(left, y + 16.5), "Watch lists", text::TITLE, color::WOOL);
        let words = p.layout_no_wrap("New list".into(), theme::medium(text::SMALL), color::AMBER);
        let at = Rect::from_min_size(pos2(right - words.size().x, title.center().y + 1.0 - words.size().y / 2.0), words.size());
        if crate::lobby::tap(ui, at, "new-list", "New list") {
            self.start_list();
        }
        p.galley(at.min, words, color::AMBER);
        let mut y = y + 48.0;
        let Some(list) = self.current_list() else {
            let words = p.layout("The films you and your friends send each other land here, so nothing gets lost in the chat.".into(), theme::body(text::SMALL), color::TEXT_3, right - left);
            p.galley(pos2(left, y), words.clone(), color::TEXT_3);
            return y + words.size().y + 8.0;
        };

        // --- One chip for each list, when there is a choice ---
        if mine.len() > 1 {
            let widths: Vec<f32> = mine.iter().map(|l| p.layout_no_wrap(bidi::visual(&l.name).into_owned(), theme::medium(text::SMALL), color::WOOL).size().x.min(180.0) + 32.0).collect();
            let strip = Rect::from_min_max(pos2(page.left(), y), pos2(page.right(), y + TOUCH));
            let mut shelf = std::mem::take(&mut self.lists.tabs);
            shelf.show(ui, strip, EDGE * 2.0 + widths.iter().sum::<f32>() + 8.0 * (mine.len() - 1) as f32, |ui, start| {
                let mut x = start + EDGE;
                for (l, width) in mine.iter().zip(&widths) {
                    let on = l.id == list.id;
                    let hit = Rect::from_min_size(pos2(x, y), vec2(*width, TOUCH));
                    let resp = ui.interact(hit, ui.id().with(("list", &l.id)), Sense::click());
                    resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, &l.name));
                    let chip = Rect::from_center_size(hit.center(), vec2(*width, 38.0));
                    let (fill, tone) = if on { (color::WOOL, color::INK) } else { (color::SMOKE, color::TEXT_2) };
                    ui.painter().rect_filled(chip, radius::PILL, fill);
                    let name = line(ui.painter(), &l.name, theme::medium(text::SMALL), tone, 181.0);
                    ui.painter().galley(chip.center() - name.size() / 2.0, name, tone);
                    // Something there waits for your vote.
                    if !on && l.shown().iter().any(|e| l.standing(e) == Standing::Voting && e.vote_of(&self.session.me).is_none()) {
                        ui.painter().circle_filled(chip.right_top() + vec2(-6.0, 5.0), 4.5, color::AMBER);
                    }
                    if resp.clicked() {
                        self.lists.tab = Some(l.id.clone());
                    }
                    x += width + 8.0;
                }
            });
            self.lists.tabs = shelf;
            y += TOUCH + 4.0;
        }

        // --- Who is in it ---
        let others: Vec<String> = list.people().filter(|q| q.id != self.session.me).map(|q| q.name.clone()).collect();
        let who = if others.is_empty() { "Only you".to_string() } else { format!("With {}", names(&others)) };
        let who = if mine.len() > 1 { who } else { format!("{} · {who}", list.name) };
        let edit = p.layout_no_wrap("Edit".into(), theme::medium(13.0), color::TEXT_2);
        let at = Rect::from_min_size(pos2(right - edit.size().x, y + 12.0 - edit.size().y / 2.0), edit.size());
        if crate::lobby::tap(ui, at, "edit-list", "Edit this list") {
            self.lists.name = list.name.clone();
            self.lists.tab = Some(list.id.clone());
            self.open_over(Over::EditList);
        }
        p.galley(at.min, edit, color::TEXT_2);
        let who = line(&p, &who, theme::body(13.0), color::TEXT_3, at.left() - 12.0 - left);
        p.galley(pos2(left, y + 12.0 - who.size().y / 2.0), who, color::TEXT_3);
        y += 34.0;

        // --- Add ---
        let row = Rect::from_min_max(pos2(left, y), pos2(right, y + TOUCH));
        let resp = ui.interact(row, ui.id().with("list-add"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Add a film or series"));
        p.rect_filled(row, radius::PILL, if resp.is_pointer_button_down_on() { color::SMOKE } else { color::NIGHT_2 });
        p.rect_stroke(row, radius::PILL, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        icons::paint(&p, Rect::from_center_size(pos2(row.left() + 25.0, row.center().y), Vec2::splat(19.0)), Icon::Search, color::TEXT_2);
        let hint = line(&p, "Add a title or a link", theme::body(15.0), color::TEXT_3, row.width() - 66.0);
        p.galley(pos2(row.left() + 46.0, row.center().y - hint.size().y / 2.0), hint, color::TEXT_3);
        if resp.clicked() {
            self.open_find("");
            self.typing.open("find");
        }
        y = row.bottom() + 14.0;

        // --- The films ---
        let entries = in_order(&list);
        if entries.is_empty() {
            let words = p.layout("Nothing here yet. In YouTube or IMDb, press Share and choose Lamma.".into(), theme::body(text::SMALL), color::TEXT_3, right - left);
            p.galley(pos2(left, y), words.clone(), color::TEXT_3);
            return y + words.size().y + 8.0;
        }
        let strip = Rect::from_min_max(pos2(page.left(), y), pos2(page.right(), y + POSTER.y + 50.0));
        let step = POSTER.x + 12.0;
        let mut shelf = std::mem::take(&mut self.lists.films);
        shelf.show(ui, strip, EDGE * 2.0 + step * entries.len() as f32 - 12.0, |ui, start| {
            for (i, entry) in entries.iter().enumerate() {
                let art = Rect::from_min_size(pos2(start + EDGE + step * i as f32, y), POSTER);
                if art.left() > page.right() || art.right() < page.left() {
                    continue;
                }
                let (words, tone) = note(&list, entry, &self.session.me);
                let resp = ui.interact(Rect::from_min_size(art.min, vec2(POSTER.x, strip.height())), ui.id().with(("entry", &entry.id)), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}, {words}", entry.title)));
                let picture = self.list_poster(ui, entry.poster.as_ref());
                let p = ui.painter().clone();
                poster(&p, art, picture.as_ref(), 16);
                let over = matches!(list.standing(entry), Standing::Watched | Standing::Dropped);
                if over || resp.is_pointer_button_down_on() {
                    p.rect_filled(art, 16, Color32::from_black_alpha(if over { 130 } else { 40 }));
                }
                self.voters(&p, &list, entry, pos2(art.left() + 8.0, art.bottom() - 33.0), 25.0);
                let title = line(&p, &entry.title, theme::medium(text::SMALL), color::WOOL, POSTER.x);
                p.galley(pos2(art.left(), art.bottom() + 17.0 - title.size().y / 2.0), title, color::WOOL);
                let words = line(&p, &words, theme::body(13.0), tone, POSTER.x);
                p.galley(pos2(art.left(), art.bottom() + 37.0 - words.size().y / 2.0), words, tone);
                if resp.clicked() {
                    self.show_entry(&list.id, entry);
                }
            }
        });
        self.lists.films = shelf;
        strip.bottom()
    }

    /// The faces of those who voted: bright for "I'm in", faded for "Drop".
    fn voters(&mut self, p: &egui::Painter, list: &WatchList, entry: &Entry, at: Pos2, side: f32) {
        let mut x = at.x;
        for person in list.people() {
            let Some(vote) = entry.vote_of(&person.id) else { continue };
            let face = Rect::from_min_size(pos2(x, at.y), Vec2::splat(side));
            p.circle_filled(face.center(), side / 2.0 + 2.0, color::NIGHT.gamma_multiply(0.9));
            let tint = if vote == Vote::In { Color32::WHITE } else { Color32::from_gray(90) };
            self.avatars.paint(p, face, person.identity.character, person.identity.face, None, Source::Auto, tint);
            x += side * 0.85;
        }
    }

    pub fn show_entry(&mut self, list: &str, entry: &Entry) {
        let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        // Asked once: opening a film by its address goes through Android.
        let movies = self.session.history.movies.iter().filter(|m| plain(&m.title) == plain(&entry.title) && (m.year.is_empty() || entry.year.is_empty() || m.year == entry.year));
        let mine = movies.map(|m| m.path.clone()).find_map(|path| {
            let film = lamma_core::media::open_film(&path).ok()?;
            Some((path, film.metadata().map_or(0, |m| m.len())))
        });
        self.lists.entry = Some((list.to_string(), entry.id.clone(), mine));
        self.lists.moving = None;
        self.open_over(Over::Entry);
    }

    // --- Sheets ---

    /// Finding something for a list, and choosing which one it is.
    pub fn find_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let Some(list) = self.current_list() else {
            self.overs.open = None;
            return;
        };
        // A link to one exact film goes on the list by itself; there is nothing left to choose.
        if self.lists.asked && self.session.matching.is_none() {
            self.close_over();
            return;
        }
        let row = top(ui, &format!("Add to {}", bidi::visual(&list.name)), "A title, or a link from anywhere");
        let field = Rect::from_min_max(row.min - vec2(0.0, 6.0), pos2(row.right() - TOUCH - 8.0, row.top() - 6.0 + BUTTON_H_2));
        let mut words = std::mem::take(&mut self.lists.words);
        let mut go = self.typing.boxed(ui, &mut self.asks, field, "find", &mut words, "Title or link", Writing::Search).0;
        self.lists.words = words;
        let find = Rect::from_min_size(pos2(row.right() - TOUCH, field.top()), Vec2::splat(TOUCH));
        let resp = ui.interact(find, ui.id().with("find-go"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Find"));
        let some = !self.lists.words.trim().is_empty();
        ui.painter().circle_filled(find.center(), TOUCH / 2.0, if some { color::AMBER } else { color::SMOKE });
        icons::paint(ui.painter(), Rect::from_center_size(find.center(), Vec2::splat(20.0)), Icon::Search, if some { color::INK } else { color::TEXT_3 });
        go |= resp.clicked();
        if go {
            self.typing.close(&mut self.asks);
            self.look_up(&list.id);
        }

        let mut y = field.bottom() + 14.0;
        let mine = self.my_lists();
        let mut other = None;
        if mine.len() > 1 {
            // Shared from another app: it may belong on another list.
            let names: Vec<&str> = mine.iter().map(|l| l.name.as_str()).collect();
            let mut band = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(row.left(), y - 4.0), vec2(row.width(), TOUCH))));
            ScrollArea::horizontal().id_salt("which-list").glide(&mut band, |ui| {
                let at = mine.iter().position(|l| l.id == list.id);
                let now = widgets::filter_chips(ui, &names, at);
                other = now.filter(|_| now != at).map(|i| mine[i].id.clone());
            });
            y += TOUCH + 4.0;
        }
        if let Some(id) = other {
            self.lists.tab = Some(id.clone());
            if let Some(m) = &mut self.session.matching {
                m.list = id.clone();
                if m.found.is_none() {
                    self.look_up(&id);
                }
            }
        }

        let p = ui.painter().clone();
        let say = |words: String, tone: Color32| {
            let words = p.layout(words, theme::body(text::SMALL), tone, row.width());
            p.galley(pos2(row.left(), y), words.clone(), tone);
            y + words.size().y
        };
        let end = match self.session.matching.as_ref().map(|m| m.found.clone()) {
            None => say("You can also press Share in YouTube, IMDb or Letterboxd and choose Lamma.".into(), color::TEXT_3),
            Some(None) => say("Looking…".into(), color::TEXT_2),
            Some(Some(Err(error))) => say(error, color::WARN),
            Some(Some(Ok(found))) if found.is_empty() => say("Nothing matches. Try the film's name.".into(), color::WARN),
            Some(Some(Ok(found))) => {
                let keys = floor.keyboard.max(floor.bottom_inset);
                let tallest = (floor.screen.height() - floor.top_inset - keys - (y - ui.max_rect().top()) - 40.0).clamp(84.0, 420.0);
                let area = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), tallest.min(84.0 * found.len() as f32)));
                if let Some(i) = self.found_rows(ui, area, &found) {
                    if let Some(m) = self.session.matching.take() {
                        let source = m.source.or_else(|| (!m.asked.starts_with("http")).then_some(m.asked));
                        self.session.add_to_list(&m.list, &found[i], source);
                    }
                    self.close_over();
                }
                area.bottom()
            }
        };
        ui.allocate_rect(Rect::from_min_max(row.min, pos2(row.right(), end + 6.0)), Sense::hover());
    }

    fn found_rows(&mut self, ui: &mut Ui, area: Rect, found: &[Found]) -> Option<usize> {
        let mut picked = None;
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
        ScrollArea::vertical().id_salt("found").max_height(area.height()).auto_shrink(false).glide(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, f) in found.iter().enumerate() {
                let (at, resp) = ui.allocate_exact_size(vec2(area.width(), 84.0), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Add {}", f.title)));
                if !ui.is_rect_visible(at) {
                    continue;
                }
                let picture = self.list_poster(ui, f.poster.as_ref());
                let p = ui.painter().clone();
                let art = Rect::from_min_size(at.min + vec2(0.0, 6.0), vec2(48.0, 72.0));
                poster(&p, art, picture.as_ref(), 8);
                let plus = Rect::from_center_size(at.right_center() - vec2(14.0, 0.0), Vec2::splat(22.0));
                icons::paint(&p, plus, Icon::Plus, if resp.is_pointer_button_down_on() { color::WARN } else { color::AMBER });
                let x = art.right() + 14.0;
                let title = line(&p, &f.title, theme::medium(15.0), color::WOOL, plus.left() - 10.0 - x);
                p.galley(pos2(x, at.center().y - 11.0 - title.size().y / 2.0), title, color::WOOL);
                p.text(pos2(x, at.center().y + 11.0), Align2::LEFT_CENTER, facts(f.series, &f.year, 0, f.rating), theme::body(13.0), color::TEXT_3);
                if resp.clicked() {
                    picked = Some(i);
                }
            }
        });
        picked
    }

    pub fn new_list_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let friends: Vec<_> = self.session.friends.iter().take(20).cloned().collect();
        let row = top(ui, "New watch list", if friends.is_empty() { "Friends appear here once you've watched together" } else { "Everyone on it can add, and votes" });
        let field = Rect::from_min_size(row.min - vec2(0.0, 6.0), vec2(row.width(), BUTTON_H_2));
        let mut name = std::mem::take(&mut self.lists.name);
        self.typing.boxed(ui, &mut self.asks, field, "list-name", &mut name, "Friday nights", Writing::Name);
        self.lists.name = name;
        let mut y = field.bottom() + 12.0;
        if !friends.is_empty() {
            let keys = floor.keyboard.max(floor.bottom_inset);
            let tallest = (floor.screen.height() - floor.top_inset - keys - 290.0).clamp(60.0, 300.0);
            let area = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), tallest.min(60.0 * friends.len() as f32)));
            let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
            ScrollArea::vertical().id_salt("list-friends").max_height(area.height()).auto_shrink(false).glide(&mut inner, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for friend in &friends {
                    let on = self.lists.with.contains(&friend.id);
                    let (at, resp) = ui.allocate_exact_size(vec2(area.width(), 60.0), Sense::click());
                    resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, &friend.name));
                    let p = ui.painter().clone();
                    let face = Rect::from_center_size(pos2(at.left() + 21.0, at.center().y), Vec2::splat(42.0));
                    self.avatars.paint_identity(&p, face, &friend.identity);
                    let name = line(&p, &friend.name, theme::medium(15.0), color::WOOL, at.width() - 110.0);
                    p.galley(pos2(face.right() + 14.0, at.center().y - name.size().y / 2.0), name, color::WOOL);
                    let tick = pos2(at.right() - 16.0, at.center().y);
                    if on {
                        p.circle_filled(tick, 13.0, color::AMBER);
                        icons::paint(&p, Rect::from_center_size(tick, Vec2::splat(16.0)), Icon::Check, color::INK);
                    } else {
                        p.circle_stroke(tick, 12.0, Stroke::new(1.5_f32, color::LINE));
                    }
                    if resp.clicked() {
                        if on { self.lists.with.retain(|id| *id != friend.id) } else { self.lists.with.push(friend.id.clone()) }
                    }
                }
            });
            y = area.bottom() + 12.0;
        }
        let button = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), BUTTON_H));
        let mut at = ui.new_child(UiBuilder::new().max_rect(button));
        if widgets::button(&mut at, "Make the list", None, Kind::Primary, None, true).clicked() && self.overs.open.is_some() {
            let name = if self.lists.name.trim().is_empty() && self.lists.with.is_empty() { "To watch".to_string() } else { self.lists.name.clone() };
            let id = self.session.new_list(&name, &self.lists.with.clone());
            self.lists.tab = Some(id);
            self.close_over();
            if std::mem::take(&mut self.lists.waiting) {
                let words = std::mem::take(&mut self.lists.words);
                self.open_find(&words);
            }
        }
        ui.allocate_rect(button, Sense::hover());
    }

    pub fn edit_list_inside(&mut self, ui: &mut Ui) {
        let Some(list) = self.current_list() else {
            self.overs.open = None;
            return;
        };
        let row = top(ui, "Edit this list", "The name changes for everyone on it");
        let field = Rect::from_min_size(row.min - vec2(0.0, 6.0), vec2(row.width(), BUTTON_H_2));
        let mut name = std::mem::take(&mut self.lists.name);
        self.typing.boxed(ui, &mut self.asks, field, "list-name", &mut name, "Name", Writing::Name);
        self.lists.name = name;
        let button = Rect::from_min_size(field.left_bottom() + vec2(0.0, 14.0), vec2(row.width(), BUTTON_H));
        let new = self.lists.name.trim().to_string();
        let mut at = ui.new_child(UiBuilder::new().max_rect(button));
        if widgets::button(&mut at, "Save the name", None, Kind::Primary, None, !new.is_empty() && new != list.name).clicked() {
            self.session.rename_list(&list.id, &new);
            self.close_over();
        }
        let leave = Rect::from_min_size(button.left_bottom() + vec2(0.0, 10.0), vec2(row.width(), BUTTON_H_2));
        let mut at = ui.new_child(UiBuilder::new().id_salt("leave").max_rect(leave));
        if widgets::button(&mut at, "Leave this list", None, Kind::Danger, None, true).clicked() && self.overs.open.is_some() {
            self.close_over();
            self.session.leave_list(&list.id);
            let others = list.people().count() > 1;
            self.session.toasts.info(if others { format!("You left {}. Your friends keep it.", list.name) } else { format!("{} is gone", list.name) });
        }
        ui.allocate_rect(leave, Sense::hover());
    }

    /// One film on a list: what it is, everyone's vote, and what to do with it.
    pub fn entry_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let found = self.lists.entry.clone().and_then(|(list, entry, mine)| {
            let list = self.session.lists.all.iter().find(|l| l.id == list)?.clone();
            let entry = list.entries.iter().find(|e| e.id == entry && e.removed_at == 0)?.clone();
            Some((list, entry, mine))
        });
        let Some((list, entry, mine)) = found else {
            self.overs.open = None;
            return;
        };
        if let Some(stays) = self.lists.moving {
            return self.move_inside(ui, &list, &entry, stays);
        }
        // Everyone's in: it can be tonight, and the sheet makes room for that.
        let ready = list.standing(&entry) == Standing::Ready && list.people().count() > 1 && !self.session.in_room();
        let page = ui.max_rect();
        let p = ui.painter().clone();
        let picture = self.list_poster(ui, entry.poster.as_ref());
        let art = Rect::from_min_size(page.min + vec2(0.0, 36.0), if ready { vec2(104.0, 150.0) } else { vec2(92.0, 138.0) });
        poster(&p, art, picture.as_ref(), if ready { 14 } else { 12 });
        let x = art.right() + 16.0;
        let width = page.right() - x;
        let (size, tall) = if ready { (23.0, 28.0) } else { (19.0, 24.0) };
        let mut y = art.top() + if ready { 4.0 } else { 0.0 };
        for row in broken(&p, &entry.title, &theme::semibold(size), width, 2) {
            p.text(pos2(x, y), Align2::LEFT_TOP, row, theme::semibold(size), color::WOOL);
            y += tall;
        }
        y += 4.0;
        let me = self.session.me.clone();
        let adder = list.members.iter().find(|q| q.id == entry.added_by).map_or("Someone".to_string(), |q| if q.id == me { "You".into() } else { q.name.clone() });
        let holders: Vec<String> = list.holders(&entry.id).into_iter().filter(|h| h.id != me).map(|h| h.name.clone()).collect();
        let has = match (&mine, holders.is_empty()) {
            (Some((_, size)), _) if ready && *size > 0 => format!("You have it, {}", lamma_core::media::size_text(*size)),
            (Some(_), _) => "You have it".to_string(),
            (None, false) => format!("{} {} it", names(&holders), if holders.len() == 1 { "has" } else { "have" }),
            _ => String::new(),
        };
        let all = facts(entry.series, &entry.year, entry.length, entry.rating);
        let lines = if ready {
            vec![(all.replacen("Film · ", "", 1), color::TEXT_2), (has, color::TEXT_2)]
        } else {
            vec![
                (all, color::TEXT_2),
                (entry.genres.join(", "), color::TEXT_3),
                (format!("{adder} added it · {}", crate::friends::day(entry.added_at, chrono::Local::now())), color::TEXT_3),
                (has, color::TEAL),
            ]
        };
        for (words, tone) in lines.into_iter().filter(|l| !l.0.is_empty()) {
            let words = line(&p, &words, theme::body(if ready { 14.0 } else { 13.0 }), tone, width);
            p.galley(pos2(x, y), words, tone);
            y += 20.0;
        }
        if ready {
            self.voters(&p, &list, &entry, pos2(x, y + 10.0), 28.0);
            let after = x + 23.8 * list.people().count() as f32 + 12.0;
            let words = line(&p, "Everyone's in", theme::body(text::SMALL), color::TEAL, page.right() - after);
            p.galley(pos2(after, y + 24.0 - words.size().y / 2.0), words, color::TEAL);
            y += 38.0;
        }
        y = y.max(art.bottom()) + if ready { 20.0 } else { 12.0 };
        if ready {
            let set = self.session.evening_of(&list.id, &entry.id).map(words::heading);
            let at = Rect::from_min_size(pos2(page.left(), y), vec2(page.width(), 54.0));
            let mut row = ui.new_child(UiBuilder::new().max_rect(at));
            let kind = if set.is_some() { Kind::Secondary } else { Kind::Primary };
            let pressed = if self.session.films_open() { widgets::button_sized(&mut row, set.as_deref().unwrap_or(words::TONIGHT), Some(Icon::Moon), kind, None, at.height(), true) } else { widgets::locked_button(&mut row, words::TONIGHT, lamma_core::lock::SOON, at.height()) };
            if pressed.clicked() && self.overs.open == Some(Over::Entry) {
                self.set_tonight(&list.id, &entry.id);
            }
            y = at.bottom() + 10.0;
        }
        let tall = floor.screen.height() > 600.0;
        if tall && !ready {
            for row in broken(&p, &entry.overview, &theme::body(text::SMALL), page.width(), 4) {
                let rtl = bidi::starts_rtl(&entry.overview);
                let (x, align) = if rtl { (page.right(), Align2::RIGHT_TOP) } else { (page.left(), Align2::LEFT_TOP) };
                p.text(pos2(x, y), align, row, theme::body(text::SMALL), color::TEXT_2);
                y += 20.0;
            }
            y += 8.0;
        }

        // --- Votes ---
        let voted = list.people().any(|q| entry.vote_of(&q.id).is_some());
        if voted && list.people().count() > 1 && !ready {
            self.voters(&p, &list, &entry, pos2(page.left(), y), 30.0);
            let waiting: Vec<String> = list.people().filter(|q| q.id != me && entry.vote_of(&q.id).is_none()).map(|q| q.name.clone()).collect();
            let count = list.people().filter(|q| entry.vote_of(&q.id).is_some()).count();
            let words = if waiting.is_empty() { note(&list, &entry, &me).0 } else { format!("Waiting for {}", names(&waiting)) };
            let x = page.left() + 25.5 * count as f32 + 16.0;
            let words = line(&p, &words, theme::body(13.0), color::TEXT_3, page.right() - x);
            p.galley(pos2(x, y + 15.0 - words.size().y / 2.0), words, color::TEXT_3);
            y += 44.0;
        }
        let vote = entry.vote_of(&me);
        let half = (page.width() - 10.0) / 2.0;
        for (i, (words, icon, v)) in [(if ready { "You're in" } else { "I'm in" }, Icon::Check, Vote::In), ("Drop", Icon::Close, Vote::Drop)].into_iter().enumerate() {
            let at = Rect::from_min_size(pos2(page.left() + (half + 10.0) * i as f32, y), vec2(half, BUTTON_H_2));
            let resp = ui.interact(at, ui.id().with(("vote", i)), Sense::click());
            let on = vote == Some(v);
            resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, words));
            let (fill, tone) = match (on, v) {
                (true, Vote::In) if !ready => (color::AMBER, color::INK),
                (true, Vote::Drop) => (color::LINE, color::WOOL),
                _ => (color::SMOKE, color::WOOL),
            };
            p.rect_filled(at.shrink(if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 }), radius::PILL, fill);
            let galley = p.layout_no_wrap(words.into(), theme::medium(15.0), tone);
            let start = at.center().x - (galley.size().x + 26.0) / 2.0;
            icons::paint(&p, Rect::from_center_size(pos2(start + 9.0, at.center().y), Vec2::splat(18.0)), icon, tone);
            p.galley(pos2(start + 26.0, at.center().y - galley.size().y / 2.0), galley, tone);
            if resp.clicked() {
                self.session.vote(&list.id, &entry.id, v);
            }
        }
        y += BUTTON_H_2 + 8.0;

        // --- The rest, in rows ---
        enum Do {
            Watch(String),
            Open(String),
            Watched,
            Move,
            Remove,
        }
        let mut rows: Vec<(Icon, String, Color32, Do)> = Vec::new();
        if let Some((path, _)) = mine.filter(|_| !self.session.in_room()) {
            rows.push((Icon::Play, "Start a room with it".into(), color::AMBER, Do::Watch(path)));
        }
        // Lists come from friends' phones: only a plain YouTube id and a web address are opened.
        if let Some(key) = entry.trailer.as_ref().filter(|k| k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
            rows.push((Icon::Film, "Trailer on YouTube".into(), color::WOOL, Do::Open(format!("https://www.youtube.com/watch?v={key}"))));
        }
        if let Some((link, site)) = entry.source.as_ref().and_then(|s| Some((s, site(s)?))) {
            rows.push((Icon::Share, format!("From {site}"), color::WOOL, Do::Open(link.clone())));
        }
        rows.push((Icon::Check, if entry.watched_at > 0 { "Not watched after all" } else { "We watched it" }.into(), color::WOOL, Do::Watched));
        if self.my_lists().len() > 1 {
            rows.push((Icon::Library, "Put on another list".into(), color::WOOL, Do::Move));
        }
        rows.push((Icon::Close, "Remove for everyone".into(), color::BAD, Do::Remove));
        let mut chosen = None;
        let room = (floor.screen.bottom() - floor.bottom_inset - floor.top_inset - 30.0 - (y - page.top())).max(TOUCH);
        let area = Rect::from_min_size(pos2(page.left(), y), vec2(page.width(), room.min(TOUCH * rows.len() as f32)));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
        ScrollArea::vertical().id_salt("entry").max_height(area.height()).auto_shrink(false).glide(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (icon, words, tone, act) in rows {
                let (at, resp) = ui.allocate_exact_size(vec2(area.width(), TOUCH), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &words));
                let tone = if resp.is_pointer_button_down_on() { tone.gamma_multiply(0.6) } else { tone };
                icons::paint(ui.painter(), Rect::from_center_size(pos2(at.left() + 11.0, at.center().y), Vec2::splat(19.0)), icon, tone);
                let words = line(ui.painter(), &words, theme::body(15.0), tone, at.width() - 40.0);
                ui.painter().galley(pos2(at.left() + 36.0, at.center().y - words.size().y / 2.0), words, tone);
                if resp.clicked() {
                    chosen = Some(act);
                }
            }
        });
        ui.allocate_rect(area, Sense::hover());
        match chosen {
            None => {}
            Some(Do::Open(link)) => self.asks.push(Ask::Open(link)),
            Some(Do::Watched) => self.session.mark_watched(&list.id, &entry.id),
            Some(Do::Move) => self.lists.moving = Some(false),
            Some(Do::Remove) => {
                self.session.remove_from_list(&list.id, &entry.id);
                self.close_over();
            }
            Some(Do::Watch(path)) => {
                self.close_over();
                if matches!(self.session.link, lamma_core::session::Link::Solo) {
                    self.session.resume_together(&path, 0.0);
                }
            }
        }
    }

    fn move_inside(&mut self, ui: &mut Ui, list: &WatchList, entry: &Entry, stays: bool) {
        let row = top(ui, "Put on another list", &entry.title);
        let mut at = usize::from(stays);
        let mut how = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(row.min - vec2(0.0, 10.0), vec2(row.width(), TOUCH))));
        if widgets::segmented(&mut how, &["Move it", "Keep it here too"], &mut at).changed() {
            self.lists.moving = Some(at == 1);
        }
        let others: Vec<(String, String, bool)> = self.my_lists().into_iter().filter(|l| l.id != list.id).map(|l| (l.id, l.name, false)).collect();
        if let Some(to) = crate::room::choices(ui, row.translate(vec2(0.0, TOUCH + 6.0)), 300.0, &others) {
            self.session.move_entry(&list.id, &entry.id, &to, stays);
            self.lists.tab = Some(to);
            self.lists.moving = None;
            self.overs.open = None;
        }
    }

    /// Back from choosing a list to the film itself. False when there was nothing to go back from.
    pub fn back_from_moving(&mut self) -> bool {
        self.lists.moving.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamma_core::lists::Person;
    use lamma_design::identity::Identity;

    #[test]
    fn a_shared_message_gives_its_link_or_its_words() {
        assert_eq!(worth_finding("Check out this video! https://vm.tiktok.com/ZMabc/ #film"), "https://vm.tiktok.com/ZMabc/");
        assert_eq!(worth_finding("https://boxd.it/29Zk"), "https://boxd.it/29Zk");
        assert_eq!(worth_finding("  The Long Ridge (2024)\n"), "The Long Ridge (2024)");
        assert_eq!(worth_finding(""), "");
    }

    #[test]
    fn lists_show_again_after_a_restart_before_any_room() {
        let folder = std::env::temp_dir().join(format!("lamma-lists-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let start = || App::new(&egui::Context::default(), Err("no player here".into()), folder.clone());
        let mut app = start();
        app.session.new_list("Friday nights", &[]);
        assert_eq!(app.my_lists().len(), 1);
        drop(app);
        assert_eq!(start().my_lists().iter().map(|l| l.name.clone()).collect::<Vec<_>>(), ["Friday nights"]);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn only_web_addresses_count_as_a_source_to_open() {
        assert_eq!(site("https://www.tiktok.com/@a/video/1"), Some("tiktok.com"));
        assert_eq!(site("http://youtu.be?x"), Some("youtu.be"));
        assert_eq!(site("intent://scan/#Intent;end"), None);
        assert_eq!(site("the long ridge"), None);
    }

    #[test]
    fn what_everyone_wants_comes_first_and_what_is_done_last() {
        let person = |id: &str| Person { id: id.into(), name: id.into(), identity: Identity::default() };
        let entry = |id: &str, at: i64, votes: &[(&str, Vote)], watched: i64| Entry {
            id: id.into(), series: false, tmdb: 0, title: id.into(), year: "2024".into(), poster: None, backdrop: None, overview: String::new(), rating: 0.0, genres: vec![], length: 0, trailer: None, source: None,
            added_by: "me".into(), added_at: at, votes: votes.iter().map(|(who, v)| (who.to_string(), (*v, 1))).collect(), removed_at: 0, watched_at: watched,
        };
        let mut list = WatchList::new("l".into(), "Friday", vec![person("me"), person("sara")], 0);
        list.entries = vec![entry("seen", 9, &[], 5), entry("new", 8, &[("sara", Vote::In)], 0), entry("mine", 7, &[("me", Vote::In)], 0), entry("ready", 1, &[("me", Vote::In), ("sara", Vote::In)], 0)];
        let order: Vec<_> = in_order(&list).iter().map(|e| (e.id.clone(), note(&list, e, "me").0)).collect();
        let order: Vec<_> = order.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(order, [("ready", "Everyone's in"), ("new", "Your vote?"), ("mine", "2024"), ("seen", "Watched")]);
    }

    #[test]
    fn facts_leave_out_what_is_not_known() {
        assert_eq!(facts(false, "2019", 131, 8.1), "Film · 2019 · 2 h 11 · ★ 8.1");
        assert_eq!(facts(true, "", 1, 0.0), "Series · 1 season");
    }
}
