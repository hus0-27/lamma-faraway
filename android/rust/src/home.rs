//! Home: start or join a room, the last room, what was being watched, and who with.

use crate::glide::Glide;
use crate::app::App;
use crate::friends::{self, Now};
use lamma_core::friends::Friend;
use egui::epaint::RectShape;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, ColorImage, FontId, Galley, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::history::{self, History};
use lamma_core::session::Link;
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::scene::{Scene, Scenes};
use lamma_design::mobile::shelf::Shelf;
use lamma_design::mobile::tokens::{BUTTON_H_2, BUTTON_H_HOME, EDGE, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color, tokens::radius};
use std::sync::Arc;

/// The edge of cards on the dark ground, and the top of the first card's slope.
pub const CARD_EDGE: Color32 = Color32::from_rgb(0x2C, 0x28, 0x33);
const CARD_TOP: Color32 = Color32::from_rgb(0x22, 0x1C, 0x2B);

const FILM: Vec2 = vec2(148.0, 84.0);
const FACE: f32 = 50.0;

#[derive(Default)]
pub struct Home {
    /// Something new stands at the top.
    pub to_top: bool,
    films: Shelf,
    people: Shelf,
    pub scenes: Scenes,
    slope: Option<TextureHandle>,
    shade: Option<TextureHandle>,
}

/// What was tapped.
pub enum Tapped {
    Start,
    Join,
    Rejoin,
    /// This film, from these seconds.
    Resume { path: String, at: f64 },
    /// The friend with this id.
    Friend(String),
    SeeAll,
    Me,
}

/// Something left unfinished, as its card shows it.
#[derive(Debug, PartialEq)]
struct Unfinished {
    title: String,
    poster: Option<String>,
    /// How far, 0 to 1.
    share: f32,
    note: String,
    path: String,
    at: f64,
}

/// Films and episodes stopped partway, latest first. A show is one card: its latest episode.
fn unfinished(history: &History) -> Vec<Unfinished> {
    let mut shows = std::collections::HashSet::new();
    let mut out = Vec::new();
    for movie in &history.movies {
        if let Some(episode) = &movie.episode {
            if !shows.insert(episode.show.as_str()) {
                continue;
            }
        }
        let Some(latest) = movie.latest() else { continue };
        if movie.finished() || movie.duration <= 0.0 || latest.position < 1.0 {
            continue;
        }
        let clock = |seconds: f64| format!("{}:{:02}", seconds as u64 / 3600, seconds as u64 / 60 % 60);
        let left = ((movie.duration - latest.position) / 60.0).ceil().max(1.0);
        let (title, note) = match &movie.episode {
            Some(e) => (e.show_title.clone(), format!("S{} · E{} · {left} min left", e.season, e.episode)),
            None => (movie.title.clone(), format!("{} of {}", clock(latest.position), clock(movie.duration))),
        };
        out.push(Unfinished { title, poster: movie.poster.clone(), share: (latest.position / movie.duration).clamp(0.0, 1.0) as f32, note, path: movie.path.clone(), at: (latest.position - 5.0).max(0.0) });
    }
    out
}

/// "Yacine", "Yacine and Rania", "Yacine, Rania and 2 others".
pub fn names(with: &[String]) -> String {
    match with {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} others", rest.len()),
    }
}

/// `words` broken into at most `rows` lines of `width`, the last cut with "…". Breaking
/// happens in reading order and each line is put in seeing order after, so a long Arabic
/// title starts on the first line and loses its end, not its beginning.
pub fn broken(p: &Painter, words: &str, font: &FontId, width: f32, rows: usize) -> Vec<String> {
    let mut job = LayoutJob::simple(bidi::shape(words).into_owned(), font.clone(), Color32::WHITE, width.max(20.0));
    job.wrap = TextWrapping { max_width: width.max(20.0), max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
    p.layout_job(job).rows.iter().map(|row| bidi::order_line(row.text().trim_end(), &[])).collect()
}

/// One line, cut with "…" where it would run past `width`.
pub fn line(p: &Painter, words: &str, font: FontId, tone: Color32, width: f32) -> Arc<Galley> {
    let words = broken(p, words, &font, width, 1).join("");
    p.layout_no_wrap(words, font, tone)
}

/// A title on its picture: two lines at most, sitting on `bottom`.
fn title_on(p: &Painter, words: &str, left: f32, bottom: f32, width: f32) {
    let rtl = bidi::starts_rtl(words);
    let words = broken(p, words, &theme::semibold(text::BODY), width, 2).join("\n");
    let job = |tone: Color32| {
        let format = TextFormat { font_id: theme::semibold(text::BODY), color: tone, line_height: Some(19.0), ..Default::default() };
        let mut job = LayoutJob::single_section(words.clone(), format);
        job.halign = if rtl { Align::RIGHT } else { Align::LEFT };
        p.layout_job(job)
    };
    let title = job(Color32::WHITE);
    let at = pos2(if rtl { left + width } else { left }, bottom - title.size().y);
    // A soft shadow: the same words, very faint, around a small ring.
    let shadow = job(Color32::from_black_alpha(17));
    for i in 0..16 {
        let (sin, cos) = (i as f32 / 8.0 * std::f32::consts::PI).sin_cos();
        let far = if i % 2 == 0 { 1.2 } else { 2.8 };
        p.galley(at + vec2(cos * far, sin * far + 1.0), shadow.clone(), Color32::BLACK);
    }
    p.galley(at, title, Color32::WHITE);
}

fn whole() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

/// A small picture sloping from one colour to another, corner to corner or straight down.
fn slope(ui: &Ui, name: &str, from: Color32, to: Color32, across: f32) -> TextureHandle {
    const N: usize = 64;
    let pixels = (0..N * N)
        .map(|i| {
            let (x, y) = ((i % N) as f32 / (N - 1) as f32, (i / N) as f32 / (N - 1) as f32);
            from.lerp_to_gamma(to, (x * across + y) / (1.0 + across))
        })
        .collect();
    ui.ctx().load_texture(name, ColorImage { size: [N, N], pixels }, egui::TextureOptions::LINEAR)
}

/// A tappable area with a name for screen readers; it dims a little while pressed.
fn tap(ui: &Ui, rect: Rect, name: &str, label: &str) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(name), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    response
}

impl App {
    pub fn home_screen(&mut self, ui: &mut Ui, page: Rect) -> Option<Tapped> {
        self.load_a_poster(ui);
        let mut tapped = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(page));
        inside.set_clip_rect(Rect::from_min_max(pos2(page.left(), ui.max_rect().top()), page.max));
        let still = [&self.home.films, &self.home.people, &self.lists.tabs, &self.lists.films].iter().any(|s| s.dragging());
        let mut area = ScrollArea::vertical().auto_shrink(false).drag_to_scroll(!still).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        if std::mem::take(&mut self.home.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        let page_list = area.glide(&mut inside, |ui| {
            let top = ui.cursor().top();
            let bottom = self.home_content(ui, Rect::from_min_size(pos2(page.left(), top), page.size()), &mut tapped);
            ui.allocate_space(vec2(page.width(), bottom - top));
        });
        if still {
            crate::glide::stop(ui.ctx(), page_list.id);
        }
        tapped
    }

    /// Draws the page downwards from `page`'s top and returns where it ends.
    fn home_content(&mut self, ui: &mut Ui, page: Rect, tapped: &mut Option<Tapped>) -> f32 {
        let (left, right) = (page.left() + EDGE, page.right() - EDGE);
        let p = ui.painter().clone();

        // --- The mark, the name, and you ---
        let middle = page.top() + 28.0;
        self.logo.paint(ui.ctx(), &p, Rect::from_center_size(pos2(left + 15.5, middle), Vec2::splat(30.5)));
        widgets::heading(&p, pos2(left + 40.0, middle - 11.5), "Lamma", 19.0, color::WOOL);
        let face = Rect::from_center_size(pos2(right - 20.0, middle), Vec2::splat(40.0));
        let me = self.session.my_identity();
        let you = tap(ui, face.expand((TOUCH - 40.0) / 2.0), "you", &format!("You: {}", self.session.name));
        let press = ui.ctx().animate_bool_with_time(you.id.with("p"), you.is_pointer_button_down_on(), 0.08);
        self.avatars.paint_identity(&p, face.shrink(press * 1.5), &me);
        theme::focus_ring(&p, face, radius::PILL, &you);
        if you.clicked() {
            *tapped = Some(Tapped::Me);
        }

        // --- Start or join ---
        let mut top = page.top() + 60.0;
        top += self.update_card(ui, Rect::from_min_max(pos2(left, top), pos2(right, top)));
        let starting = self.session.creating && matches!(self.session.link, Link::Connecting);
        // An evening has the first place, and "Start a room" a row under it.
        let after = self.evening_cards(ui, left, right, top);
        let mut y = if after > top {
            let (card, start, join) = self.start_row(ui, left, right, after, starting);
            if start {
                *tapped = Some(Tapped::Start);
            }
            if join {
                *tapped = Some(Tapped::Join);
            }
            card.bottom()
        } else {
            self.start_card(ui, left, right, top, starting, tapped)
        };
        // --- The last room ---
        if let Some(last) = self.session.prefs.last_room.clone() {
            let row = Rect::from_min_size(pos2(left, y + 12.0), vec2(right - left, 52.0));
            let title = if last.title.is_empty() { "Rejoin your last room".to_string() } else { format!("Rejoin {}", last.title) };
            let response = tap(ui, row, "rejoin", &title);
            let press = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.08);
            p.rect_filled(row, radius::L, color::NIGHT_2.lerp_to_gamma(color::SMOKE, press));
            p.rect_stroke(row, radius::L, Stroke::new(1.0_f32, CARD_EDGE), StrokeKind::Inside);
            let mut faces: Vec<_> = last.with.iter().filter_map(|name| self.face(name)).collect();
            faces.truncate(3);
            let x = if faces.is_empty() {
                icons::paint(&p, Rect::from_center_size(pos2(row.left() + 29.0, row.center().y), Vec2::splat(22.0)), Icon::Sync, color::TEAL);
                row.left() + 52.0
            } else {
                widgets::faces(&p, &mut self.avatars, pos2(row.left() + 15.0, row.center().y - 14.0), 28.0, &faces, None).right() + 12.0
            };
            let action = p.layout_no_wrap(if matches!(self.session.link, Link::Connecting) && !self.session.creating { "Joining…" } else { "Rejoin" }.into(), theme::semibold(text::SMALL), color::AMBER);
            let room = row.right() - 15.0 - action.size().x;
            p.galley(pos2(room, row.center().y - action.size().y / 2.0), action, color::AMBER);
            let when = friends::day(last.at, chrono::Local::now());
            let note = if last.with.is_empty() { when } else { format!("With {} · {when}", names(&last.with)) };
            for (words, font, tone, at) in [(&title, theme::medium(text::SMALL), color::WOOL, -7.5), (&note, theme::body(text::CAPTION), color::TEXT_3, 9.5)] {
                let words = line(&p, words, font, tone, room - 12.0 - x);
                p.galley(pos2(x, row.center().y + at - words.size().y / 2.0), words, tone);
            }
            theme::focus_ring(&p, row, radius::L, &response);
            if response.clicked() {
                *tapped = Some(Tapped::Rejoin);
            }
            y = row.bottom();
        }

        // --- Continue ---
        let films = unfinished(&self.session.history);
        let mut people: Vec<(Friend, Now)> = self.session.friends.iter().map(|f| (f.clone(), self.now(&f.id))).collect();
        // Whoever is there right now first, then the most recently together.
        people.sort_by_key(|(_, now)| !matches!(now, Now::Asks(_) | Now::Here | Now::InRoom(_) | Now::Online));
        people.truncate(12);
        if films.is_empty() && people.is_empty() && self.session.lists.all.is_empty() {
            let words = "Nothing yet. What you watch with friends gathers here, and so do they.";
            let words = p.layout(words.into(), theme::body(text::SMALL), color::TEXT_3, right - left);
            p.galley(pos2(left, y + 24.0), words.clone(), color::TEXT_3);
            return y + 24.0 + words.size().y + EDGE;
        }
        if !films.is_empty() {
            let title = widgets::heading(&p, pos2(left, y + 16.0), "Continue", text::TITLE, color::WOOL);
            let all = p.layout_no_wrap("See all".into(), theme::medium(text::SMALL), color::AMBER);
            let at = pos2(right - all.size().x, title.center().y + 1.0 - all.size().y / 2.0);
            let response = tap(ui, Rect::from_center_size(at + all.size() / 2.0, vec2(all.size().x + 24.0, TOUCH)), "all", "See all");
            p.galley(at, all, if response.is_pointer_button_down_on() { color::WARN } else { color::AMBER });
            if response.clicked() {
                *tapped = Some(Tapped::SeeAll);
            }
            let cards = y + 48.0;
            let strip = Rect::from_min_max(pos2(page.left(), cards), pos2(page.right(), cards + FILM.y + 36.0));
            let step = FILM.x + 12.0;
            let mut shelf = std::mem::take(&mut self.home.films);
            shelf.show(ui, strip, EDGE * 2.0 + step * films.len() as f32 - 12.0, |ui, start| {
                for (i, film) in films.iter().enumerate() {
                    let picture = Rect::from_min_size(pos2(start + EDGE + step * i as f32, cards), FILM);
                    if picture.left() > page.right() || picture.right() < page.left() {
                        continue;
                    }
                    let whole = Rect::from_min_size(picture.min, vec2(FILM.x, strip.height()));
                    let response = ui.interact(whole, ui.id().with(("film", i)), Sense::click());
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Resume {}, {}", film.title, film.note)));
                    self.film_card(ui, picture, film);
                    if response.is_pointer_button_down_on() {
                        ui.painter().rect_filled(picture, radius::L, Color32::from_black_alpha(40));
                    }
                    theme::focus_ring(ui.painter(), picture, radius::L, &response);
                    if response.clicked() {
                        *tapped = Some(Tapped::Resume { path: film.path.clone(), at: film.at });
                    }
                }
            });
            self.home.films = shelf;
            y = cards + FILM.y + 34.0;
        }

        // --- Friends ---
        if !people.is_empty() {
            widgets::heading(&p, pos2(left, y + 16.5), "Friends", text::TITLE, color::WOOL);
            let faces = y + 50.0;
            let strip = Rect::from_min_max(pos2(page.left(), faces - 2.0), pos2(page.right(), faces + FACE + 48.0));
            let step = 78.0;
            let now = chrono::Local::now();
            let mut shelf = std::mem::take(&mut self.home.people);
            shelf.show(ui, strip, EDGE * 2.0 + step * people.len() as f32 - 22.0, |ui, start| {
                let p = ui.painter().clone();
                for (i, (friend, doing)) in people.iter().enumerate() {
                    let x = start + EDGE + 28.0 + step * i as f32;
                    let face = Rect::from_min_size(pos2(x - FACE / 2.0, faces), Vec2::splat(FACE));
                    let (note, tone) = match doing {
                        Now::Asks(_) => ("Invites you".to_string(), color::AMBER),
                        Now::Here => ("Here".into(), color::TEXT_2),
                        Now::InRoom(_) => ("In a room".into(), color::TEXT_2),
                        Now::Online => ("Online".into(), color::TEXT_2),
                        Now::Away | Now::Hidden => (friends::day(friend.last, now), color::TEXT_3),
                    };
                    let whole = Rect::from_min_max(pos2(x - step / 2.0, strip.top()), pos2(x + step / 2.0, strip.bottom()));
                    let response = tap(ui, whole, &format!("friend-{}", friend.id), &format!("{}, {note}", friend.name));
                    let press = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.08);
                    let face = face.shrink(press * 2.0);
                    self.avatars.paint_identity(&p, face, &friend.identity);
                    if let Some(tone) = doing.dot() {
                        friends::dot(&p, face, tone, color::NIGHT);
                    }
                    if response.clicked() {
                        *tapped = Some(Tapped::Friend(friend.id.clone()));
                    }
                    for (words, font, tone, at) in [(friend.name.clone(), theme::medium(13.0), color::WOOL, 16.0), (note, theme::body(text::CAPTION), tone, 38.0)] {
                        let words = line(&p, &words, font, tone, step - 6.0);
                        p.galley(pos2(x - words.size().x / 2.0, face.bottom() + at - words.size().y / 2.0), words, tone);
                    }
                }
            });
            self.home.people = shelf;
            y = strip.bottom();
        }
        self.lists_section(ui, page, y) + EDGE
    }

    /// "Watch together, wherever they are." Returns where the card ends.
    fn start_card(&mut self, ui: &mut Ui, left: f32, right: f32, top: f32, starting: bool, tapped: &mut Option<Tapped>) -> f32 {
        let p = ui.painter().clone();
        let card = Rect::from_min_max(pos2(left, top), pos2(right, top + 204.0));
        let shade = self.home.slope.get_or_insert_with(|| slope(ui, "lamma-home-card", CARD_TOP, color::NIGHT_2, 0.36));
        p.add(RectShape::filled(card, radius::PANEL, Color32::WHITE).with_texture(shade.id(), whole()));
        p.rect_stroke(card, radius::PANEL, Stroke::new(1.0_f32, CARD_EDGE), StrokeKind::Inside);
        widgets::heading(&p, card.min + vec2(17.0, 17.0), "Watch together,\nwherever they are.", 20.0, color::WOOL);
        let buttons = Rect::from_min_max(pos2(card.left() + 17.0, card.top() + 81.0), pos2(card.right() - 17.0, card.bottom()));
        let mut column = ui.new_child(UiBuilder::new().max_rect(buttons));
        column.spacing_mut().item_spacing.y = 8.0;
        if widgets::button_sized(&mut column, if starting { "Starting…" } else { "Start a room" }, Some(Icon::Plus).filter(|_| !starting), Kind::Primary, None, BUTTON_H_HOME, true).clicked() {
            *tapped = Some(Tapped::Start);
        }
        if widgets::button_sized(&mut column, "Join with a code", None, Kind::Secondary, None, BUTTON_H_2, true).clicked() {
            *tapped = Some(Tapped::Join);
        }
        card.bottom()
    }

    fn film_card(&mut self, ui: &Ui, picture: Rect, film: &Unfinished) {
        let p = ui.painter();
        match film.poster.as_ref().and_then(|path| self.posters.get(path)) {
            Some(Some(poster)) => {
                // The part of the tall poster around its upper middle, where faces are.
                let [w, h] = poster.size().map(|s| s as f32);
                let tall = ((w / h) / picture.aspect_ratio()).min(1.0);
                let from = ((1.0 - tall) * 0.3).max(0.0);
                let part = Rect::from_min_max(pos2(0.0, from), pos2(1.0, from + tall));
                p.add(RectShape::filled(picture, radius::L, Color32::WHITE).with_texture(poster.id(), part));
                let shade = self.home.shade.get_or_insert_with(|| slope(ui, "lamma-home-shade", Color32::from_black_alpha(20), Color32::from_black_alpha(190), 0.0));
                p.add(RectShape::filled(picture, radius::L, Color32::WHITE).with_texture(shade.id(), whole()));
            }
            _ => self.home.scenes.paint(p, picture, radius::L, Scene::for_title(&film.title)),
        }
        title_on(p, &film.title, picture.left() + 12.0, picture.bottom() - 9.5, FILM.x - 24.0);
        let track = Rect::from_min_size(picture.left_bottom() + vec2(0.0, 8.0), vec2(FILM.x, 4.0));
        p.rect_filled(track, 2.0, Color32::from_rgb(0x39, 0x38, 0x3C));
        p.rect_filled(track.with_max_x(track.left() + (track.width() * film.share).max(4.0)), 2.0, color::AMBER);
        let note = line(p, &film.note, theme::body(13.0), color::TEXT_2, FILM.x);
        p.galley(pos2(track.left(), track.bottom() + 14.5 - note.size().y / 2.0), note, color::TEXT_2);
    }

    /// One saved poster per frame, so a long list still opens at once.
    pub fn load_a_poster(&mut self, ui: &Ui) {
        let Some(path) = self.session.history.movies.iter().filter_map(|m| m.poster.as_ref()).find(|p| !self.posters.contains_key(*p)).cloned() else { return };
        let poster = std::fs::read(history::poster_file(&self.folder, &path)).ok().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|picture| {
            let rgba = picture.to_rgba8();
            let pixels = ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
            ui.ctx().load_texture(format!("poster{path}"), pixels, egui::TextureOptions::LINEAR)
        });
        self.posters.insert(path, poster);
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamma_core::history::{EpisodeRef, Movie, Session};

    fn movie(title: &str, minutes: f64, at: f64, episode: Option<(&str, u32, u32)>) -> Movie {
        Movie {
            fingerprint: format!("{title}{at}"),
            file_name: String::new(),
            path: String::new(),
            title: title.into(),
            year: String::new(),
            poster: None,
            duration: minutes * 60.0,
            sessions: vec![Session { started: 0, last: 0, with: vec![], position: at * 60.0 }],
            episode: episode.map(|(show, season, episode)| EpisodeRef { show: show.into(), show_title: show.into(), season, episode, name: String::new(), anime: false }),
        }
    }

    #[test]
    fn only_unfinished_things_are_offered_and_a_show_once() {
        let history = History {
            movies: vec![
                movie("ep5", 44.0, 30.0, Some(("Starfall Academy", 2, 5))),
                movie("ep4", 44.0, 10.0, Some(("Starfall Academy", 2, 4))),
                movie("The Long Ridge", 131.0, 62.0, None),
                movie("Seen", 100.0, 99.0, None),
                movie("Barely opened", 100.0, 0.0, None),
            ],
        };
        let cards = unfinished(&history);
        let seen: Vec<_> = cards.iter().map(|c| (c.title.as_str(), c.note.as_str())).collect();
        assert_eq!(seen, [("Starfall Academy", "S2 · E5 · 14 min left"), ("The Long Ridge", "1:02 of 2:11")]);
    }

    #[test]
    fn a_finished_latest_episode_hides_the_show() {
        let history = History { movies: vec![movie("ep5", 44.0, 43.0, Some(("Show", 1, 5))), movie("ep4", 44.0, 10.0, Some(("Show", 1, 4)))] };
        assert!(unfinished(&history).is_empty());
    }

    #[test]
    fn names_read_as_a_sentence() {
        let with = |n: usize| ["A", "B", "C", "D"][..n].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(names(&with(1)), "A");
        assert_eq!(names(&with(2)), "A and B");
        assert_eq!(names(&with(3)), "A, B and C");
        assert_eq!(names(&with(4)), "A, B and 2 others");
    }

    #[test]
    fn a_long_arabic_title_keeps_its_beginning() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.debug_painter();
            let font = theme::semibold(16.0);
            let words = "موعد في بيروت مع الأصدقاء القدامى بعد سنوات طويلة";
            let whole = broken(&p, words, &font, 4000.0, 1);
            assert_eq!(whole, [bidi::visual(words).into_owned()]);
            // Seen from the left, the beginning of Arabic is at the right end of the line.
            let first: String = whole[0].chars().rev().take(6).collect();
            let two = broken(&p, words, &font, 124.0, 2);
            assert_eq!(two.len(), 2);
            assert_eq!(two[0].chars().rev().take(6).collect::<String>(), first);
            assert!(two[1].starts_with('…'), "the end is what gets cut: {two:?}");
            assert_eq!(broken(&p, "Starfall Academy", &font, 124.0, 2), ["Starfall", "Academy"]);
        });
    }
}
