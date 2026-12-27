//! History (guide 4c): what was watched on this phone, by the week it was last watched in. One
//! card is a film, or one season of a show. A tap opens its evenings, and the way to take it off.
//! Only this phone knows any of it: it is never sent to friends.

use crate::glide::Glide;
use crate::app::App;
use crate::controls::clock;
use crate::friends;
use crate::home::{CARD_EDGE, line, names};
use crate::room::{Over, top};
use chrono::{DateTime, Datelike, Local};
use egui::epaint::RectShape;
use egui::{Align2, Color32, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::history::{History, Movie};
use lamma_core::settings;
use lamma_design::mobile::scene::Scene;
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, EDGE_TIGHT, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color, tokens::radius};

const POSTER: Vec2 = vec2(62.0, 88.0);
const CARD: f32 = 160.0;
const PAD: f32 = 13.0;

/// The card whose sheet is open: its files' fingerprints, and whether "Remove" was tapped once.
#[derive(Default)]
pub struct Past {
    open: Option<Vec<String>>,
    sure: bool,
}

/// One card.
#[derive(Debug, PartialEq)]
struct Entry {
    title: String,
    /// "Season 1 · episodes 1–5", or "Film · 2024".
    what: String,
    /// "Stopped at E5, 29:44", or "Finished E4".
    place: String,
    poster: Option<String>,
    /// Everyone who was there, the latest first.
    with: Vec<String>,
    last: i64,
    /// The file to go on with, and from where. Nothing when it was watched to the end.
    resume: Option<(String, f64)>,
    prints: Vec<String>,
}

/// "This week" is the last seven days, "Last week" the seven before; then months by name.
fn week(at: i64, now: DateTime<Local>) -> String {
    let Some(at) = DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&Local)) else { return "Earlier".into() };
    match (now.date_naive() - at.date_naive()).num_days() {
        ..=6 => "This week".into(),
        7..=13 => "Last week".into(),
        _ if at.year() == now.year() => at.format("%B").to_string(),
        _ => at.format("%B %Y").to_string(),
    }
}

/// "episode 4", "episodes 1–5", "episodes 1, 3 and 7".
fn episodes(mut all: Vec<u32>) -> String {
    all.sort_unstable();
    all.dedup();
    match all.as_slice() {
        [] => String::new(),
        [one] => format!("episode {one}"),
        [first, .., last] if (last - first) as usize == all.len() - 1 => format!("episodes {first}–{last}"),
        [rest @ .., last] if all.len() <= 4 => format!("episodes {} and {last}", rest.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")),
        _ => format!("{} episodes", all.len()),
    }
}

/// Where a film was left can be taken up again.
fn unfinished(movie: &Movie) -> bool {
    movie.duration > 0.0 && !movie.finished() && movie.latest().is_some_and(|s| s.position >= 1.0)
}

/// The cards under their headings, the latest first.
fn weeks(history: &History, now: DateTime<Local>) -> Vec<(String, Vec<Entry>)> {
    let mut movies: Vec<(&Movie, i64)> = history.movies.iter().filter_map(|m| Some((m, m.latest()?.last))).collect();
    movies.sort_by_key(|(_, last)| std::cmp::Reverse(*last));
    // The episodes of one season, watched in the same stretch, are one card.
    let mut piles: Vec<(String, Vec<&Movie>)> = Vec::new();
    for (movie, last) in movies {
        let heading = week(last, now);
        let season = |m: &Movie| m.episode.as_ref().map(|e| (e.show.clone(), e.season));
        let found = piles.iter_mut().find(|(h, pile)| movie.episode.is_some() && *h == heading && season(pile[0]) == season(movie));
        match found {
            Some((_, pile)) => pile.push(movie),
            None => piles.push((heading, vec![movie])),
        }
    }
    let mut out: Vec<(String, Vec<Entry>)> = Vec::new();
    for (heading, pile) in piles {
        let newest = pile[0];
        let Some(latest) = newest.latest() else { continue };
        let going_on = unfinished(newest);
        let at = clock(latest.position, false);
        let (title, what, place) = match &newest.episode {
            Some(e) => {
                let numbers = pile.iter().filter_map(|m| m.episode.as_ref()).map(|e| e.episode).collect();
                (e.show_title.clone(), format!("Season {} · {}", e.season, episodes(numbers)), if going_on { format!("Stopped at E{}, {at}", e.episode) } else { format!("Finished E{}", e.episode) })
            }
            None => (newest.title.clone(), if newest.year.is_empty() { "Film".into() } else { format!("Film · {}", newest.year) }, if going_on { format!("Stopped at {at}") } else { "Watched to the end".into() }),
        };
        let mut with: Vec<String> = Vec::new();
        for name in pile.iter().flat_map(|m| m.sessions.iter().rev()).flat_map(|s| &s.with) {
            if !with.contains(name) {
                with.push(name.clone());
            }
        }
        let entry = Entry {
            title,
            what,
            place,
            poster: pile.iter().find_map(|m| m.poster.clone()),
            with,
            last: latest.last,
            resume: going_on.then(|| (newest.path.clone(), (latest.position - 5.0).max(0.0))),
            prints: pile.iter().map(|m| m.fingerprint.clone()).collect(),
        };
        match out.last_mut().filter(|(h, _)| *h == heading) {
            Some((_, entries)) => entries.push(entry),
            None => out.push((heading, vec![entry])),
        }
    }
    out
}

/// What was tapped on the page.
enum Tapped {
    Resume(String, f64),
    Open(Vec<String>),
}

impl App {
    pub fn history_screen(&mut self, ui: &mut Ui, page: Rect) {
        self.load_a_poster(ui);
        let mut tapped = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(page));
        inside.set_clip_rect(Rect::from_min_max(pos2(page.left(), ui.max_rect().top()), page.max));
        ScrollArea::vertical().id_salt("history").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).glide(&mut inside, |ui| {
            let top = ui.cursor().top();
            let bottom = self.history_cards(ui, page, top, &mut tapped);
            ui.allocate_space(vec2(page.width(), bottom - top));
        });
        match tapped {
            Some(Tapped::Resume(path, at)) => self.resume_from(&path, at),
            Some(Tapped::Open(prints)) => {
                self.past = Past { open: Some(prints), sure: false };
                self.open_over(Over::Past);
            }
            None => {}
        }
    }

    fn history_cards(&mut self, ui: &mut Ui, page: Rect, top: f32, tapped: &mut Option<Tapped>) -> f32 {
        let (left, right) = (page.left() + EDGE_TIGHT, page.right() - EDGE_TIGHT);
        let p = ui.painter().clone();
        widgets::heading(&p, pos2(left + 4.0, top + 24.0), "History", text::SCREEN, color::WOOL);
        let mut y = top + 66.0;
        let weeks = weeks(&self.session.history, Local::now());
        if weeks.is_empty() {
            let words = p.layout("Nothing yet. What you watch with friends gathers here, week by week, so you can go on where you stopped.".into(), theme::body(text::BODY), color::TEXT_2, right - left - 8.0);
            p.galley(pos2(left + 4.0, y), words.clone(), color::TEXT_2);
            return y + words.size().y + 24.0;
        }
        for (heading, entries) in &weeks {
            p.text(pos2(left + 4.0, y + 12.0), Align2::LEFT_CENTER, heading, theme::medium(text::SMALL), color::TEXT_2);
            y += 30.0;
            for entry in entries {
                let card = Rect::from_min_max(pos2(left, y), pos2(right, y + CARD));
                y = card.bottom() + 12.0;
                // Months of evenings: only the cards in sight are drawn.
                if ui.is_rect_visible(card) {
                    self.history_card(ui, card, entry, tapped);
                }
            }
            y += 8.0;
        }
        p.text(pos2(page.center().x, y + 10.0), Align2::CENTER_CENTER, "Only on this phone. Friends never see it.", theme::body(13.0), color::TEXT_3);
        y + 34.0
    }

    fn history_card(&mut self, ui: &mut Ui, card: Rect, entry: &Entry, tapped: &mut Option<Tapped>) {
        let p = ui.painter().clone();
        let id = ui.id().with(("past", &entry.prints));
        let resp = ui.interact(card, id, Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}. {}. {}", entry.title, entry.what, entry.place)));
        let press = ui.ctx().animate_bool_with_time(id.with("p"), resp.is_pointer_button_down_on(), 0.08);
        p.rect_filled(card, radius::XL, color::NIGHT_2.lerp_to_gamma(color::SMOKE, press));
        p.rect_stroke(card, radius::XL, Stroke::new(1.0_f32, CARD_EDGE), StrokeKind::Inside);
        let picture = Rect::from_min_size(card.min + Vec2::splat(PAD), POSTER);
        self.past_poster(ui, picture, entry.poster.as_deref(), &entry.title);
        let x = picture.right() + 13.0;
        let width = card.right() - PAD - x;
        for (words, font, tone, at) in [(&entry.title, theme::semibold(text::BODY), color::WOOL, 11.0), (&entry.what, theme::body(text::SMALL), color::TEXT_2, 33.0), (&entry.place, theme::body(text::SMALL), if entry.resume.is_some() { color::TEXT_2 } else { color::TEXT_3 }, 52.0)] {
            let words = line(&p, words, font, tone, width);
            p.galley(pos2(x, picture.top() + at - words.size().y / 2.0), words, tone);
        }

        // Who was there and when, and the way back in.
        let foot = card.bottom() - PAD - 17.0;
        let mut end = card.right() - PAD;
        if let Some((path, at)) = &entry.resume {
            let words = p.layout_no_wrap("Resume together".into(), theme::semibold(text::SMALL), color::AMBER);
            let pill = Rect::from_min_max(pos2(end - words.size().x - 28.0, foot - 18.0), pos2(end, foot + 18.0));
            let resp = ui.interact(Rect::from_center_size(pill.center(), pill.size().max(Vec2::splat(TOUCH))), id.with("resume"), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Resume {} together", entry.title)));
            let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.08);
            p.rect_filled(pill.shrink(1.5 * press), radius::PILL, color::SMOKE.lerp_to_gamma(color::SMOKE_2, press));
            p.galley(pill.center() - words.size() / 2.0, words, color::AMBER);
            theme::focus_ring(&p, pill, radius::PILL, &resp);
            if resp.clicked() {
                *tapped = Some(Tapped::Resume(path.clone(), *at));
            }
            end = pill.left() - 10.0;
        }
        let known: Vec<_> = entry.with.iter().filter_map(|name| self.face(name)).take(4).collect();
        let mut x = card.left() + PAD;
        if !known.is_empty() {
            x = widgets::faces(&p, &mut self.avatars, pos2(x, foot - 13.0), 26.0, &known, None).right() + 9.0;
        }
        let day = friends::day(entry.last, Local::now());
        let words = if entry.with.is_empty() { format!("Alone · {day}") } else if known.is_empty() { format!("{} · {day}", names(&entry.with)) } else { day };
        let words = line(&p, &words, theme::body(13.0), color::TEXT_3, end - x);
        p.galley(pos2(x, foot - words.size().y / 2.0), words, color::TEXT_3);
        if resp.clicked() && tapped.is_none() {
            *tapped = Some(Tapped::Open(entry.prints.clone()));
        }
    }

    fn past_poster(&mut self, ui: &Ui, at: Rect, poster: Option<&str>, title: &str) {
        match poster.and_then(|path| self.posters.get(path)) {
            Some(Some(poster)) => {
                ui.painter().add(RectShape::filled(at, radius::M, Color32::WHITE).with_texture(poster.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
            }
            _ => self.home.scenes.paint(ui.painter(), at, radius::M, Scene::for_title(title)),
        }
    }

    /// One card's evenings, and what can be done with it.
    pub fn past_inside(&mut self, ui: &mut Ui) {
        let prints = self.past.open.clone().unwrap_or_default();
        let entry = weeks(&self.session.history, Local::now()).into_iter().flat_map(|(_, entries)| entries).find(|e| e.prints == prints);
        let Some(entry) = entry else {
            self.overs.open = None;
            return;
        };
        let row = top(ui, &entry.title, &entry.what);
        let p = ui.painter().clone();
        let mut y = row.top() - 8.0;
        let today = Local::now();
        let mut evenings: Vec<_> = self.session.history.movies.iter().filter(|m| prints.contains(&m.fingerprint)).flat_map(|m| m.sessions.iter().map(move |s| (s, m.episode.as_ref().map(|e| e.episode)))).collect();
        evenings.sort_by_key(|(s, _)| std::cmp::Reverse(s.last));
        for (evening, episode) in evenings.iter().take(5) {
            let day = friends::day(evening.last, today);
            let when = episode.map_or(day.clone(), |e| format!("E{e} · {day}"));
            let when = p.layout_no_wrap(when, theme::body(13.0), color::TEXT_3);
            let x = row.right() - when.size().x;
            let who = if evening.with.is_empty() { "Alone".to_string() } else { format!("With {}", names(&evening.with)) };
            let who = line(&p, &who, theme::body(15.0), color::WOOL, x - 12.0 - row.left());
            p.galley(pos2(row.left(), y + 18.0 - who.size().y / 2.0), who, color::WOOL);
            p.galley(pos2(x, y + 18.0 - when.size().y / 2.0), when, color::TEXT_3);
            p.hline(row.left()..=row.right(), y + 36.0, Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.6)));
            y += 36.0;
        }
        y += 16.0;
        // On from where it stopped, or the last one from its start.
        let (path, at, words) = match &entry.resume {
            Some((path, at)) => (Some(path.clone()), *at, "Resume together"),
            None => (self.session.history.movies.iter().find(|m| prints.first() == Some(&m.fingerprint)).map(|m| m.path.clone()), 0.0, "Watch again"),
        };
        let again = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), BUTTON_H));
        let mut button = ui.new_child(UiBuilder::new().max_rect(again));
        if widgets::button(&mut button, words, None, Kind::Primary, None, true).clicked() && self.overs.open.take().is_some() {
            if let Some(path) = path {
                self.resume_from(&path, at);
            }
        }
        // Asked twice: what was saved of the evening goes with it.
        let remove = Rect::from_min_size(pos2(row.left(), again.bottom() + 12.0), vec2(row.width(), BUTTON_H_2));
        let mut button = ui.new_child(UiBuilder::new().max_rect(remove));
        if widgets::button(&mut button, if self.past.sure { "Tap again to remove it" } else { "Remove from history" }, None, Kind::Danger, None, true).clicked() {
            if !std::mem::replace(&mut self.past.sure, true) {
                ui.ctx().request_repaint();
            } else if self.overs.open.take().is_some() {
                self.forget_past(&prints);
            }
        }
        let note = if self.past.sure { "Its saved chat goes too. The film stays here." } else { "Only on this phone. Friends never see it." };
        p.text(pos2(row.center().x, remove.bottom() + 16.0), Align2::CENTER_CENTER, note, theme::body(12.5), color::TEXT_3);
        ui.allocate_rect(remove.with_max_y(remove.bottom() + 26.0), Sense::hover());
    }

    #[cfg(test)]
    pub fn open_past(&mut self, title: &str) {
        let entry = weeks(&self.session.history, Local::now()).into_iter().flat_map(|(_, e)| e).find(|e| e.title == title).unwrap();
        self.past.open = Some(entry.prints);
        self.open_over(Over::Past);
    }

    fn forget_past(&mut self, prints: &[String]) {
        for print in prints {
            self.session.history.remove(print);
            settings::delete_chat(&self.folder, print);
            // Still open after leaving its room, it would be written down again at once.
            if self.session.file.as_ref().is_some_and(|f| f.fingerprint == *print) {
                self.session.watched = false;
            }
        }
        if self.session.history.save(&self.folder).is_err() {
            self.session.toasts.info("It couldn't be removed. Is the phone full?");
        } else {
            self.session.toasts.info("Removed from your history");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use lamma_core::history::{EpisodeRef, Session};

    fn movie(title: &str, days: i64, at: f64, with: &[&str], episode: Option<(u32, u32)>) -> Movie {
        let last = noon().timestamp() - days * 86_400;
        Movie {
            fingerprint: format!("{title}{episode:?}"),
            file_name: String::new(),
            path: format!("/{title}"),
            title: title.into(),
            year: String::new(),
            poster: None,
            duration: 3_600.0,
            sessions: vec![Session { started: last - 60, last, with: with.iter().map(|s| s.to_string()).collect(), position: at }],
            episode: episode.map(|(season, episode)| EpisodeRef { show: title.into(), show_title: title.into(), season, episode, name: String::new(), anime: false }),
        }
    }

    fn noon() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 26, 12, 0, 0).unwrap()
    }

    #[test]
    fn a_season_is_one_card_in_the_week_it_was_watched() {
        let history = History {
            movies: vec![
                movie("Lights", 0, 1_784.0, &["Yacine"], Some((1, 5))),
                movie("Lights", 1, 3_600.0, &["Rania", "Yacine"], Some((1, 4))),
                movie("Ridge", 3, 3_500.0, &[], None),
                movie("Lights", 8, 3_600.0, &["Sara"], Some((1, 3))),
                movie("Lights", 9, 900.0, &[], Some((2, 1))),
                movie("Old", 40, 900.0, &[], None),
            ],
        };
        let weeks = weeks(&history, noon());
        let seen: Vec<(&str, Vec<(&str, &str, &str)>)> = weeks.iter().map(|(h, e)| (h.as_str(), e.iter().map(|e| (e.title.as_str(), e.what.as_str(), e.place.as_str())).collect())).collect();
        assert_eq!(seen, [
            ("This week", vec![("Lights", "Season 1 · episodes 4–5", "Stopped at E5, 29:44"), ("Ridge", "Film", "Watched to the end")]),
            ("Last week", vec![("Lights", "Season 1 · episode 3", "Finished E3"), ("Lights", "Season 2 · episode 1", "Stopped at E1, 15:00")]),
            ("November", vec![("Old", "Film", "Stopped at 15:00")]),
        ]);
        let first = &weeks[0].1[0];
        assert_eq!(first.with, ["Yacine", "Rania"]);
        assert_eq!(first.resume, Some(("/Lights".into(), 1_779.0)));
        assert_eq!(weeks[0].1[1].resume, None);
    }

    #[test]
    fn episodes_read_as_a_run_or_a_list() {
        assert_eq!(episodes(vec![4]), "episode 4");
        assert_eq!(episodes(vec![3, 1, 2, 2]), "episodes 1–3");
        assert_eq!(episodes(vec![7, 1, 3]), "episodes 1, 3 and 7");
        assert_eq!(episodes(vec![1, 3, 5, 7, 9]), "5 episodes");
    }
}
