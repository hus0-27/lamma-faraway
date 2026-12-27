//! Friends on the phone: their faces on Home with what they are doing now, the sheet about
//! one of them, and asking them over from the lobby. Who they are, and whether their Lamma
//! is open, comes from the core.

use crate::app::{App, Ask};
use crate::home::line;
use crate::room::{Over, top};
use chrono::{DateTime, Datelike, Local};
use egui::{Align2, Color32, Painter, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use lamma_core::friends::{Friend, Friends};
use lamma_core::session::{Link, Member};
use lamma_design::icons::Icon;
use lamma_design::identity::Identity;
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color};
use std::path::Path;

/// Before the core knew friends, the phone kept its own list in the very same file. Turn one
/// of those into the core's, once; anything else is left alone.
pub fn bring_over(folder: &Path) {
    #[derive(serde::Deserialize)]
    struct Old {
        people: std::collections::BTreeMap<String, Person>,
    }
    #[derive(serde::Deserialize)]
    struct Person {
        name: String,
        identity: Identity,
        last: i64,
    }
    let Ok(bytes) = std::fs::read(folder.join("friends.json")) else { return };
    let Ok(old) = serde_json::from_slice::<Old>(&bytes) else { return };
    let mut list: Vec<Friend> = old.people.into_iter().map(|(id, p)| Friend { id, name: p.name, identity: p.identity, first: p.last, last: p.last, films: Vec::new(), hint: None, signs: false }).collect();
    list.sort_by_key(|f| std::cmp::Reverse(f.last));
    // Nothing to do about a full disk here: the list is a convenience.
    let _ = Friends { list }.save(folder);
}

/// "Today", "Yesterday", "Friday" within the week, then "12 Dec".
pub fn day(at: i64, now: DateTime<Local>) -> String {
    let Some(at) = DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&Local)) else { return String::new() };
    match (now.date_naive() - at.date_naive()).num_days() {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => at.format("%A").to_string(),
        _ if at.year() == now.year() => at.format("%-d %b").to_string(),
        _ => at.format("%b %Y").to_string(),
    }
}

/// What a friend is doing right now, as far as they let us see.
#[derive(Clone, Debug, PartialEq)]
pub enum Now {
    /// Their invitation is waiting, with the film's name if there is one.
    Asks(String),
    Here,
    InRoom(String),
    Online,
    /// Their Lamma is closed, or they don't show themselves.
    Away,
    /// We are hidden, so nobody is shown to us either.
    Hidden,
}

impl Now {
    /// The dot on their face.
    pub fn dot(&self) -> Option<Color32> {
        match self {
            Now::Asks(_) | Now::InRoom(_) => Some(color::AMBER),
            Now::Here | Now::Online => Some(color::GOOD),
            Now::Away => Some(color::TEXT_3.gamma_multiply(0.7)),
            Now::Hidden => None,
        }
    }

    /// There is a room to go to.
    pub fn can_join(&self) -> bool {
        matches!(self, Now::Asks(_) | Now::InRoom(_))
    }
}

/// The dot sits on the face's lower right, in a ring of the ground behind it.
pub fn dot(p: &Painter, face: Rect, tone: Color32, ground: Color32) {
    let at = Rect::from_center_size(face.right_bottom() - Vec2::splat(face.width() * 0.13), Vec2::splat(12.0));
    p.rect_filled(at.expand(2.5), 6, ground);
    p.rect_filled(at, 4, tone);
}

impl App {
    pub fn now(&self, id: &str) -> Now {
        let s = &self.session;
        if let Some((film, _)) = s.invitations.get(id) {
            return Now::Asks(film.clone());
        }
        if s.members.get(id).is_some_and(Member::fresh) {
            return Now::Here;
        }
        if !s.prefs.show_online {
            return Now::Hidden;
        }
        match s.friend_now(id) {
            Some(status) => status.room.as_ref().map_or(Now::Online, |r| Now::InRoom(r.film.clone())),
            None => Now::Away,
        }
    }

    /// The face of the latest friend with this name.
    pub fn face(&self, name: &str) -> Option<Identity> {
        self.session.friends.iter().find(|f| f.name == name).map(|f| f.identity)
    }

    /// The friends whose Lamma is open and who aren't in this room.
    pub fn friends_online(&self) -> Vec<Friend> {
        self.session.friends.iter().filter(|f| self.session.friend_now(&f.id).is_some()).cloned().collect()
    }

    /// The empty seat in the lobby: friends who are there right now, or the link straight away.
    pub fn invite_someone(&mut self) {
        if self.friends_online().is_empty() { self.share_invite() } else { self.open_over(Over::Invite) }
    }

    pub fn share_invite(&mut self) {
        if let Link::InRoom { invite } = &self.session.link {
            let people = self.session.members.len().max(1);
            let poster = self.session.movie.as_ref().and_then(|m| m.poster.as_deref());
            let link = lamma_core::net::invite_link_with_poster(invite, &self.session.name, self.film_title().as_deref(), people, poster);
            self.asks.push(Ask::Share(link));
        }
    }

    pub fn open_friend(&mut self, id: &str) {
        self.overs.friend = Some(id.to_string());
        // The answer may be half a minute old.
        self.session.knock_now();
        self.open_over(Over::Friend);
    }

    /// Everything about one friend: what they are doing, a way in, and the films together.
    pub fn friend_inside(&mut self, ui: &mut Ui) {
        let Some(friend) = self.overs.friend.as_ref().and_then(|id| self.session.friends.get(id)).cloned() else {
            self.overs.open = None;
            return;
        };
        let now = self.now(&friend.id);
        let with: Vec<String> = self.session.friend_now(&friend.id).and_then(|s| s.room.as_ref()).map(|r| r.people.iter().filter(|p| **p != friend.name).cloned().collect()).unwrap_or_default();
        let company = if with.is_empty() { String::new() } else { format!(" with {}", crate::home::names(&with)) };
        let note = match &now {
            Now::Asks(film) if film.is_empty() => "Asks you over".to_string(),
            Now::Asks(film) => format!("Asks you over to watch {film}"),
            Now::Here => "Here with you".into(),
            Now::InRoom(film) if film.is_empty() => format!("In a room{company}"),
            Now::InRoom(film) => format!("Watching {film}{company}"),
            Now::Online => "Online".into(),
            Now::Away => format!("Together last: {}", day(friend.last, Local::now())),
            Now::Hidden => "You're hidden, so you don't see friends either".into(),
        };
        let row = top(ui, &friend.name, &note);
        let p = ui.painter().clone();
        let face = Rect::from_center_size(pos2(row.right() - 27.0, row.top() - 62.0), Vec2::splat(54.0));
        self.avatars.paint_identity(&p, face, &friend.identity);
        if let Some(tone) = now.dot() {
            dot(&p, face, tone, color::NIGHT_2);
        }
        let mut y = row.top() - 4.0;
        if now.can_join() {
            let mut at = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), BUTTON_H))));
            let free = !matches!(self.session.link, Link::Connecting);
            if widgets::button(&mut at, "Join them", None, Kind::Primary, None, free).clicked() && self.overs.open.take().is_some() {
                self.session.join_friend(&friend.id);
            }
            y += BUTTON_H + 18.0;
        }
        let evenings = friend.evenings();
        let count = match (friend.films.len(), evenings) {
            (0, _) => "No film together yet".to_string(),
            (films, evenings) => format!("{films} film{} · {evenings} evening{}", if films == 1 { "" } else { "s" }, if evenings == 1 { "" } else { "s" }),
        };
        p.text(pos2(row.left(), y + 8.0), Align2::LEFT_CENTER, count, theme::medium(text::SMALL), color::TEXT_3);
        y += 24.0;
        let today = Local::now();
        for film in friend.films.iter().take(5) {
            let when = p.layout_no_wrap(day(film.last, today), theme::body(13.0), color::TEXT_3);
            let x = row.right() - when.size().x;
            let title = line(&p, &film.title, theme::body(15.0), color::WOOL, x - 12.0 - row.left());
            p.galley(pos2(row.left(), y + 18.0 - title.size().y / 2.0), title, color::WOOL);
            p.galley(pos2(x, y + 18.0 - when.size().y / 2.0), when, color::TEXT_3);
            p.hline(row.left()..=row.right(), y + 36.0, Stroke::new(1.0_f32, color::LINE.gamma_multiply(0.6)));
            y += 36.0;
        }
        y += 16.0;
        let forget = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), BUTTON_H_2));
        let mut at = ui.new_child(UiBuilder::new().max_rect(forget));
        if widgets::button(&mut at, &format!("Forget {}", lamma_design::bidi::visual(&friend.name)), None, Kind::Danger, None, true).clicked() && self.overs.open.take().is_some() {
            self.session.forget_friend(&friend.id);
            self.session.toasts.info(format!("{} is forgotten. Watch together again and they come back.", friend.name));
        }
        ui.allocate_rect(forget, Sense::hover());
    }

    /// Friends whose Lamma is open can be asked with a tap; the link is for everyone else.
    pub fn invite_inside(&mut self, ui: &mut Ui) {
        let online = self.friends_online();
        let row = top(ui, "Invite", if online.is_empty() { "Nobody's Lamma is open right now" } else { "These friends have Lamma open" });
        let p = ui.painter().clone();
        let mut y = row.top() - 8.0;
        for friend in online.iter().take(6) {
            let at = Rect::from_min_size(pos2(row.left(), y), vec2(row.width(), 60.0));
            let face = Rect::from_center_size(pos2(at.left() + 22.0, at.center().y), Vec2::splat(44.0));
            self.avatars.paint_identity(&p, face, &friend.identity);
            let now = self.now(&friend.id);
            if let Some(tone) = now.dot() {
                dot(&p, face, tone, color::NIGHT_2);
            }
            let ask = Rect::from_center_size(pos2(at.right() - 46.0, at.center().y), vec2(92.0, 40.0));
            let x = face.right() + 14.0;
            let name = line(&p, &friend.name, theme::medium(15.0), color::WOOL, ask.left() - 10.0 - x);
            p.galley(pos2(x, at.center().y - 10.0 - name.size().y / 2.0), name, color::WOOL);
            let doing = match &now {
                Now::InRoom(film) if !film.is_empty() => format!("Watching {film}"),
                Now::InRoom(_) => "In a room".into(),
                _ => "Online".to_string(),
            };
            let doing = line(&p, &doing, theme::body(13.0), color::TEXT_3, ask.left() - 10.0 - x);
            p.galley(pos2(x, at.center().y + 10.0 - doing.size().y / 2.0), doing, color::TEXT_3);
            let mut own = ui.new_child(UiBuilder::new().id_salt(&friend.id).max_rect(ask));
            if widgets::pill(&own, ask, "Ask over", None).clicked() {
                self.session.invite_friend(&friend.id);
                self.overs.open = None;
            }
            own.allocate_rect(ask, Sense::hover());
            y = at.bottom();
        }
        let button = Rect::from_min_size(pos2(row.left(), y + 10.0), vec2(row.width(), BUTTON_H));
        let mut at = ui.new_child(UiBuilder::new().max_rect(button));
        if widgets::button(&mut at, "Send the link", Some(Icon::Share), Kind::Primary, None, true).clicked() {
            self.overs.open = None;
            self.share_invite();
        }
        ui.allocate_rect(button, Sense::hover());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use lamma_design::identity::{Badge, Character, Face};

    #[test]
    fn the_phones_old_list_becomes_the_cores_once() {
        let folder = std::env::temp_dir().join(format!("lamma-friends-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let cat = Identity { character: Character::Cat, badge: Badge::Orange, face: Face::Laugh };
        let old = serde_json::json!({ "people": { "a": { "name": "Yacine", "identity": cat, "last": 1_000 }, "b": { "name": "Sara", "identity": cat, "last": 2_000 } } });
        std::fs::write(folder.join("friends.json"), old.to_string()).unwrap();
        assert!(serde_json::from_str::<Friends>(&old.to_string()).is_err(), "the core cannot read the old one");
        // Before the core reads the file, as in `App::new`: a file the core cannot read is set aside.
        bring_over(&folder);
        let mut friends = Friends::load(&folder);
        assert_eq!(friends.list.iter().map(|f| (f.name.as_str(), f.last)).collect::<Vec<_>>(), [("Sara", 2_000), ("Yacine", 1_000)]);
        assert_eq!(friends.get("a").unwrap().identity, cat);
        // A second start changes nothing.
        friends.list[0].hint = Some("near".into());
        friends.save(&folder).unwrap();
        bring_over(&folder);
        assert_eq!(Friends::load(&folder), friends);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn days_read_the_way_people_say_them() {
        let now = Local.with_ymd_and_hms(2026, 12, 15, 0, 30, 0).unwrap();
        let back = |days: i64, hour: u32| (Local.with_ymd_and_hms(2026, 12, 15, hour, 0, 0).unwrap() - chrono::Duration::days(days)).timestamp();
        assert_eq!(day(back(0, 0), now), "Today");
        assert_eq!(day(back(1, 23), now), "Yesterday");
        assert_eq!(day(back(4, 21), now), "Friday");
        assert_eq!(day(back(14, 21), now), "1 Dec");
        assert_eq!(day(back(400, 21), now), "Nov 2025");
    }
}
