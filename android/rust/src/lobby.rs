//! The lobby: the film, whether everyone has it, the seats, and "I'm ready".

use crate::app::{App, Ask};
use crate::home::{broken, line};
use crate::room::Over;
use egui::{Align, Align2, Color32, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, epaint::RectShape, pos2, vec2};
use lamma_core::media;
use lamma_core::net::FileInfo;
use lamma_core::session::{Act, Link, Member, Stage, clock};
use lamma_design::avatar::Source;
use lamma_design::icons::{self, Icon};
use lamma_design::identity::Identity;
use lamma_design::mobile::tokens::{EDGE, EDGE_TIGHT, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind, Seat};
use lamma_design::mobile::scene;
use lamma_design::{bidi, theme, tokens::color};

/// The lobby's big button is a touch taller than the others.
const READY_H: f32 = 58.0;
const ROW: u8 = 16;

/// What the big button does next.
enum Next {
    /// Get the film from these friends.
    Fetch,
    Choose,
    /// Not enough of the film is here yet.
    Arriving,
    Ready,
    /// Already ready: these are the ones we wait for.
    Waiting(Vec<String>),
    /// The others are already watching.
    Join,
}

/// "2 h 11", as on the guide; "48 min" for something short.
fn runtime(minutes: u32) -> String {
    if minutes >= 60 { format!("{} h {:02}", minutes / 60, minutes % 60) } else { format!("{minutes} min") }
}

/// "MKV 1080p": what kind of file, and how sharp.
fn kind(name: &str, height: Option<i64>) -> String {
    let ext = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_uppercase());
    let lower = name.to_lowercase();
    let sharp = match height {
        Some(h) if h > 1500 => "4K".into(),
        // Wide films have fewer rows than their class is named after.
        Some(h) if h > 750 => "1080p".into(),
        Some(h) if h > 490 => "720p".into(),
        Some(h) => format!("{h}p"),
        None => ["2160p", "1080p", "720p", "480p"].into_iter().find(|s| lower.contains(s)).unwrap_or("").replace("2160p", "4K"),
    };
    format!("{ext} {sharp}").trim().to_string()
}

/// " · 5.1 MB/s"; slow lines in KB, and nothing between two pieces.
fn pace(speed: f64) -> String {
    match speed {
        s if s >= 1e6 => format!(" · {:.1} MB/s", s / 1e6),
        s if s >= 1e3 => format!(" · {:.0} KB/s", s / 1e3),
        _ => String::new(),
    }
}

/// How the friends' copies compare with ours, worst news first: the words and their colour.
fn same_film(mine: Option<&FileInfo>, others: &[(&str, Option<&FileInfo>)]) -> (bool, String, Color32) {
    let Some(mine) = mine else {
        let words = if others.is_empty() { "Send the code to a friend, and choose a film" } else { "Whoever has the film chooses it" };
        return (false, words.into(), color::TEXT_2);
    };
    if others.is_empty() {
        return (false, "Send the code: it starts with two or more".into(), color::TEXT_2);
    }
    let pick = |test: &dyn Fn(&FileInfo) -> bool| others.iter().find(|(_, f)| f.is_some_and(test)).map(|(name, _)| *name);
    let differs = |f: &FileInfo| f.fingerprint != mine.fingerprint;
    let close = |f: &FileInfo| f.duration > 0.0 && mine.duration > 0.0 && (f.duration - mine.duration).abs() < 2.0;
    if let Some(name) = pick(&|f| differs(f) && !close(f)) {
        (false, format!("{name} has a different film"), color::BAD)
    } else if let Some(name) = pick(&|f| differs(f)) {
        (false, format!("{name} has another copy, same length"), color::WARN)
    } else if let Some((name, _)) = others.iter().find(|(_, f)| f.is_none()) {
        (false, format!("{name} doesn't have the film yet"), color::TEXT_2)
    } else {
        (true, "Everyone has the same file".into(), color::TEAL)
    }
}

/// How someone's seat reads.
fn standing(m: &Member) -> (String, Color32) {
    match &m.file {
        _ if !m.fresh() => ("No signal".into(), color::WARN),
        _ if m.watching => ("Watching".into(), color::TEAL),
        Some(f) if f.fetching.is_some() && !m.ready => (format!("Getting it {}%", f.fetching.unwrap_or(0)), color::TEXT_2),
        Some(_) if m.ready => ("Ready".into(), color::TEAL),
        Some(_) => ("Not ready yet".into(), color::TEXT_3),
        None => ("Choosing".into(), color::TEXT_3),
    }
}

impl App {
    fn next_step(&self) -> Next {
        let s = &self.session;
        let fetching = s.fetch.as_ref().filter(|f| !f.finished);
        if s.file.is_none() {
            return if s.fetchable().is_some() { Next::Fetch } else { Next::Choose };
        }
        if fetching.is_some_and(|f| !f.download.playable()) {
            return Next::Arriving;
        }
        if s.members.values().any(|m| m.fresh() && m.watching) {
            return Next::Join;
        }
        if s.ready {
            return Next::Waiting(s.members.values().filter(|m| !(m.ready && m.file.is_some())).map(|m| m.name.clone()).collect());
        }
        Next::Ready
    }

    /// The film's name: from TMDB, the show, our file, or a friend's.
    pub fn film_title(&self) -> Option<String> {
        let s = &self.session;
        let file = s.file.as_ref().map(|f| f.name.as_str()).or_else(|| s.members.values().find_map(|m| m.file.as_ref().map(|f| f.name.as_str())));
        s.movie.as_ref().map(|m| m.title.clone()).or_else(|| s.show.as_ref().map(|x| x.title.clone())).or_else(|| s.episode.as_ref().map(|e| e.show.clone())).or_else(|| file.map(|f| media::split_year(&media::title_from_name(f)).0.to_string()))
    }

    fn film_facts(&self) -> Vec<String> {
        let s = &self.session;
        let mut facts: Vec<String> = s.episode_line().into_iter().collect();
        let theirs = s.members.values().find_map(|m| m.file.as_ref());
        let name = s.file.as_ref().map(|f| f.name.as_str()).or_else(|| theirs.map(|f| f.name.as_str()));
        if let Some(movie) = &s.movie {
            facts.extend((!movie.year.is_empty()).then(|| movie.year.clone()));
        } else if let (Some(year), true) = (name.and_then(|n| media::split_year(&media::title_from_name(n)).1.map(str::to_string)), facts.is_empty()) {
            facts.push(year);
        }
        let seconds = if s.my_duration() > 0.0 { s.my_duration() } else { theirs.map_or(0.0, |f| f.duration) };
        let minutes = s.movie.as_ref().map(|m| m.runtime).filter(|m| *m > 0).unwrap_or((seconds / 60.0).round() as u32);
        facts.extend((minutes > 0).then(|| runtime(minutes)));
        facts.extend(s.movie.as_ref().filter(|m| m.rating > 0.0).map(|m| format!("★ {:.1}", m.rating)));
        let rows = s.player.as_ref().filter(|_| s.file.is_some()).and_then(|p| p.mpv.get_property::<i64>("height").ok());
        facts.extend(name.map(|n| kind(n, rows)).filter(|k| !k.is_empty()));
        facts
    }

    pub fn lobby_screen(&mut self, ui: &mut Ui, screen: Rect, safe: Rect) {
        // Upright the picture is on top; sideways it stands on the left.
        let sideways = screen.width() > screen.height();
        let (hero, left, right) = if sideways {
            let x = (screen.width() * 0.46).round();
            (Rect::from_min_max(screen.min, pos2(x, screen.bottom())), x, safe.right())
        } else {
            let base = (screen.width() * 307.0 / 360.0).min(screen.height() * 0.42).round();
            (Rect::from_min_max(screen.min, pos2(screen.right(), screen.top() + base)), screen.left(), screen.right())
        };
        self.hero(ui, hero, safe, sideways);

        let button = Rect::from_min_max(pos2(left + EDGE_TIGHT, safe.bottom() - 10.0 - READY_H), pos2(right - EDGE_TIGHT, safe.bottom() - 10.0));
        let top = if sideways { safe.top() } else { hero.bottom() };
        self.toasts_above = Some(button.top() - 12.0);
        let room = Rect::from_min_max(pos2(left, top), pos2(right, button.top() - 8.0));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(room));
        ScrollArea::vertical().id_salt("lobby").auto_shrink(false).show_viewport(&mut inner, |ui, _| {
            let origin = ui.max_rect().min;
            let height = self.lobby_rows(ui, Rect::from_min_size(origin, room.size()));
            ui.allocate_rect(Rect::from_min_size(origin, vec2(room.width(), height)), Sense::hover());
        });
        self.big_button(ui, button);
    }

    /// The film's picture with its name on it, Leave and the code.
    fn hero(&mut self, ui: &Ui, hero: Rect, safe: Rect, sideways: bool) {
        let p = ui.painter().with_clip_rect(hero);
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        match self.session.backdrop.as_ref().map(|(_, t)| t.clone()) {
            Some(still) => {
                let size = still.size_vec2();
                let scale = (hero.width() / size.x).max(hero.height() / size.y);
                p.image(still.id(), Rect::from_center_size(hero.center(), size * scale), whole, Color32::WHITE);
                // Words stay readable, and the picture sinks into the night below it.
                let night = |a: f32| Color32::from_rgba_unmultiplied(14, 13, 18, (a * 255.0) as u8);
                let mut mesh = egui::Mesh::default();
                for (i, (at, a)) in [(0.0, 0.55), (0.3, 0.1), (0.55, 0.25), (1.0, 1.0)].into_iter().enumerate() {
                    let y = hero.top() + hero.height() * at;
                    mesh.colored_vertex(pos2(hero.left(), y), night(a));
                    mesh.colored_vertex(pos2(hero.right(), y), night(a));
                    if i > 0 {
                        let n = i as u32 * 2;
                        mesh.add_triangle(n - 2, n - 1, n);
                        mesh.add_triangle(n - 1, n, n + 1);
                    }
                }
                p.add(mesh);
            }
            None => {
                let ppp = ui.ctx().pixels_per_point();
                // The whole ridge upright; sideways its right part, with the sun and the llama.
                let w = (hero.width()).max(hero.height() * 1.2);
                let image = self.ridge.get_or_insert_with(|| ui.ctx().load_texture("lamma-ridge", scene::ridge((w * ppp) as usize), egui::TextureOptions::LINEAR)).id();
                let place = Rect::from_min_max(pos2(hero.right() - w, hero.top()), pos2(hero.right(), hero.top() + w / 1.2));
                p.add(RectShape::filled(place, 0, Color32::WHITE).with_texture(image, whole));
            }
        }

        // --- Leave, and the code to send ---
        let top = safe.top() + 6.0;
        let (x0, x1) = (safe.left().max(hero.left()) + 10.0, hero.right() - 10.0);
        let words = p.layout_no_wrap("Leave".into(), theme::medium(text::SMALL), color::WOOL);
        let leave = Rect::from_min_size(pos2(x0, top), vec2(words.size().x + 32.0, 40.0));
        if widgets::over_picture(ui, leave, "Leave").clicked() {
            self.open_over(Over::Leave);
        }
        p.galley(leave.center() - words.size() / 2.0, words, color::WOOL);
        if let Link::InRoom { invite } = &self.session.link {
            let code = p.layout_no_wrap(crate::join::short(invite), theme::mono_medium(text::SMALL), color::WOOL);
            let share = Rect::from_min_size(pos2(x1 - code.size().x - 57.0, top), vec2(code.size().x + 57.0, 40.0));
            if widgets::over_picture(ui, share, "Send the invite").clicked() {
                self.asks.push(Ask::Share(invite.clone()));
            }
            p.galley(pos2(share.left() + 16.0, share.center().y - code.size().y / 2.0), code, color::WOOL);
            icons::paint(&p, Rect::from_center_size(pos2(share.right() - 23.0, share.center().y), Vec2::splat(16.0)), Icon::Share, color::WOOL);
        }

        // --- Its name and facts ---
        let left = safe.left().max(hero.left()) + EDGE;
        let width = hero.right() - 12.0 - left;
        let chips = hero.bottom() - 30.0 - if sideways { 24.0 } else { 0.0 };
        let (title, tone) = self.film_title().map_or(("No film yet".to_string(), color::TEXT_2), |t| (t, color::WOOL));
        let mut size = text::POSTER;
        if p.layout_no_wrap(title.clone(), theme::semibold(size), tone).size().x > width {
            size = 24.0;
        }
        let rows = broken(&p, &title, &theme::semibold(size), width, 2);
        let facts = self.film_facts();
        let mut y = chips - 10.5 - size * 1.25 * rows.len() as f32 + if facts.is_empty() { 30.0 } else { 0.0 };
        for row in &rows {
            let mut job = egui::text::LayoutJob::default();
            job.append(row, 0.0, egui::TextFormat { font_id: theme::semibold(size), extra_letter_spacing: -0.01 * size, color: tone, line_height: Some(size * 1.25), ..Default::default() });
            let galley = p.layout_job(job);
            let x = if bidi::starts_rtl(&title) { left + width - galley.size().x } else { left };
            p.galley(pos2(x, y), galley, tone);
            y += size * 1.25;
        }
        widgets::facts(&p, pos2(left, chips), width, &facts);
    }

    /// Everything between the picture and the big button. Returns how tall it is.
    fn lobby_rows(&mut self, ui: &mut Ui, page: Rect) -> f32 {
        let p = ui.painter().clone();
        let (left, right) = (page.left() + EDGE_TIGHT, page.right() - EDGE_TIGHT);
        let mut y = page.top();

        // --- Does everyone have it? ---
        let (good, words, tone) = self.film_news();
        let middle = y + 21.0;
        let mut x = left + 4.5;
        if good {
            icons::paint(&p, Rect::from_center_size(pos2(x + 8.0, middle), Vec2::splat(17.0)), Icon::Check, tone);
            x += 23.0;
        }
        let link = match (self.session.file.is_some(), self.session.fetchable().is_some()) {
            (true, _) => Some("Change"),
            (false, true) => Some("Use my own"),
            _ => None,
        };
        let mut end = right;
        if let Some(link) = link {
            let galley = p.layout_no_wrap(link.into(), theme::medium(13.0), color::AMBER);
            let at = Rect::from_center_size(pos2(right - 4.0 - galley.size().x / 2.0, middle), galley.size());
            if tap(ui, at, "film", link) {
                self.choose_film();
            }
            end = at.left() - 12.0;
            p.galley(at.min, galley, color::AMBER);
        }
        let galley = line(&p, &words, theme::body(13.0), tone, end - x);
        p.galley(pos2(x, middle - galley.size().y / 2.0), galley, tone);

        // --- The film on its way: each person's colour fills the line ---
        let fills = self.session.fetch_fills();
        if !fills.is_empty() {
            let bar = Rect::from_min_max(pos2(left + 4.5, middle + 14.0), pos2(right - 4.5, middle + 19.0));
            p.rect_filled(bar, 3, color::WHITE_16);
            let seconds = ui.input(|i| i.time) as f32;
            for (who, part) in &fills {
                let tint = who.badge.color();
                let head = (bar.left() + bar.width() * part.clamp(0.0, 1.0)).max(bar.left() + bar.height());
                p.rect_filled(Rect::from_min_max(bar.min, pos2(head, bar.bottom())), 3, tint.gamma_multiply(0.55));
                if !self.motion.reduced {
                    // Light drifting towards the head, as if it were pouring in.
                    let at = bar.left() + (seconds * 90.0) % (head - bar.left() + 60.0) - 30.0;
                    let band = Rect::from_min_max(pos2((at - 24.0).max(bar.left()), bar.top()), pos2((at + 24.0).min(head), bar.bottom()));
                    if band.width() > 0.0 {
                        p.rect_filled(band, 3, Color32::from_white_alpha(40));
                    }
                }
                p.circle_filled(pos2(head, bar.center().y), 5.5, tint.gamma_multiply(0.25));
                p.circle_filled(pos2(head, bar.center().y), 3.5, tint);
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            y += 14.0;
        }

        // --- Seats ---
        self.seats(ui, pos2(page.left(), y + 79.0), page.width());
        y += 170.5;

        // --- Where we left ---
        if let Some(point) = self.session.continue_point().filter(|_| !matches!(self.next_step(), Next::Join)) {
            let card = Rect::from_min_max(pos2(left, y), pos2(right, y + 72.0));
            self.continue_card(ui, card, point);
            y = card.bottom() + 10.0;
        }

        // --- The room's settings ---
        let row = Rect::from_min_max(pos2(left, y), pos2(right, y + 49.5));
        let resp = ui.interact(row, ui.id().with("room-settings"), Sense::click());
        let words = self.settings_line();
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Room settings: {words}")));
        p.rect_filled(row, ROW, if resp.is_pointer_button_down_on() { color::SMOKE } else { color::NIGHT_2 });
        p.rect_stroke(row, ROW, Stroke::new(1.0_f32, color::LINE), StrokeKind::Inside);
        let galley = line(&p, &words, theme::body(13.0), color::TEXT_2, row.width() - 60.0);
        p.galley(pos2(row.left() + 15.5, row.center().y - galley.size().y / 2.0), galley, color::TEXT_2);
        let c = pos2(row.right() - 24.0, row.center().y);
        p.line(vec![c + vec2(-4.5, -2.5), c + vec2(0.0, 2.5), c + vec2(4.5, -2.5)], Stroke::new(1.6_f32, color::TEXT_2));
        if resp.clicked() {
            self.open_over(Over::Settings);
        }
        y = row.bottom() + 10.0;

        // --- The last thing said ---
        let row = Rect::from_min_max(pos2(left, y), pos2(right, y + 46.0));
        let resp = ui.interact(row, ui.id().with("chat"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Chat"));
        p.rect_filled(row, ROW, if resp.is_pointer_button_down_on() { color::SMOKE } else { color::NIGHT_2 });
        let unread = self.session.unread;
        let label = if unread > 0 { format!("Chat · {}", unread.min(99)) } else { "Chat".into() };
        let label = p.layout_no_wrap(label, theme::medium(12.5), color::AMBER);
        let end = row.right() - 12.5 - label.size().x;
        p.galley(pos2(end, row.center().y - label.size().y / 2.0), label, color::AMBER);
        let last = self.session.messages.last().map(|m| (m.identity, m.who.clone(), m.text.clone()));
        match last {
            Some((who, name, words)) => {
                let face = Rect::from_center_size(pos2(row.left() + 24.5, row.center().y), Vec2::splat(25.0));
                self.avatars.paint_identity(&p, face, &who);
                let name = line(&p, &name, theme::semibold(text::SMALL), color::WOOL, 110.0);
                let x = row.left() + 48.5;
                let after = x + name.size().x + 4.0;
                p.galley(pos2(x, row.center().y - name.size().y / 2.0), name, color::WOOL);
                let words = line(&p, &words.replace('\n', " "), theme::body(text::SMALL), color::WOOL, end - 12.0 - after);
                p.galley(pos2(after, row.center().y - words.size().y / 2.0), words, color::WOOL);
            }
            None => {
                p.text(pos2(row.left() + 15.5, row.center().y), Align2::LEFT_CENTER, "Say hello", theme::body(text::SMALL), color::TEXT_3);
            }
        }
        if resp.clicked() {
            self.open_over(Over::Chat);
        }
        row.bottom() + 10.0 - page.top()
    }

    /// The line under the picture.
    fn film_news(&self) -> (bool, String, Color32) {
        let s = &self.session;
        if let Some(f) = s.fetch.as_ref().filter(|f| !f.finished) {
            let (done, total) = f.download.progress();
            let part = done * 100 / total.max(1);
            let gone = f.providers.lock().unwrap().is_empty();
            let pace = if gone { " · waiting for a friend who has it".into() } else { pace(f.download.speed()) };
            return (false, format!("Getting the film · {part}% of {}{pace}", media::size_text(total)), color::TEXT_2);
        }
        if s.file.is_none() {
            if let Some((info, from)) = s.fetchable() {
                return (false, format!("{} can send it to you · {}", from[0].1, media::size_text(info.size)), color::TEXT_2);
            }
        }
        let mine = s.file.as_ref().map(|f| FileInfo { name: f.name.clone(), size: f.size, fingerprint: f.fingerprint.clone(), duration: s.my_duration(), fetching: None, sharing: true });
        let others: Vec<_> = s.members.values().map(|m| (m.name.as_str(), m.file.as_ref())).collect();
        same_film(mine.as_ref(), &others)
    }

    fn seats(&mut self, ui: &mut Ui, middle: Pos2, width: f32) {
        // Four across, as on the guide; more than four scroll sideways.
        let step = ((width - 102.0) / 3.0).clamp(78.0, 110.0);
        let host = self.session.room_host.clone();
        let next = self.next_step();
        let me = self.session.my_identity();
        let (state, tone) = match next {
            _ if self.session.ready => ("Ready", color::TEAL),
            Next::Fetch | Next::Choose => ("Choosing", color::TEXT_3),
            Next::Arriving => ("Getting it", color::TEXT_2),
            Next::Join => ("In the lobby", color::TEXT_2),
            _ => ("Tap when set", color::TEXT_2),
        };
        let others: Vec<_> = self.session.members.iter().map(|(id, m)| (id.clone(), self.session.identity_of(id), m.name.clone(), standing(m), (m.ready && m.file.is_some()) || m.watching, !m.fresh(), m.joined.elapsed().as_secs_f32())).collect();
        let count = others.len() + 1 + usize::from(others.len() < 3);
        let band = Rect::from_min_size(middle - vec2(0.0, 48.0), vec2(width, 130.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(band));
        let (mut toggle, mut invite) = (false, false);
        ScrollArea::horizontal().id_salt("seats").auto_shrink(false).show(&mut ui, |ui| {
            let total = 102.0 + step * (count - 1) as f32;
            let (all, _) = ui.allocate_exact_size(vec2(total.max(width), 130.0), Sense::hover());
            let spot = |i: usize| pos2(all.left() + 51.0 + step * i as f32, middle.y);
            let name = self.session.name.clone();
            let can = self.session.file.is_some() && !matches!(next, Next::Join | Next::Arriving);
            let mine = Seat { id: &me, name: &name, state, tone, ready: self.session.ready, creator: host.as_ref() == Some(&self.session.me), trouble: false, age: 9.0, tap: can };
            toggle = widgets::seat(ui, &mut self.avatars, &self.motion, spot(0), step, &mine).clicked();
            for (i, (id, identity, name, (state, tone), ready, trouble, age)) in others.iter().enumerate() {
                let theirs = Seat { id: identity, name, state, tone: *tone, ready: *ready && !*trouble, creator: host.as_ref() == Some(id), trouble: *trouble, age: *age, tap: false };
                widgets::seat(ui, &mut self.avatars, &self.motion, spot(i + 1), step, &theirs);
            }
            if others.len() < 3 {
                invite = widgets::empty_seat(ui, spot(others.len() + 1), step, "Invite").clicked();
            }
        });
        if toggle {
            self.session.act(Act::ToggleReady);
        }
        if let (true, Link::InRoom { invite }) = (invite, &self.session.link) {
            self.asks.push(Ask::Share(invite.clone()));
        }
    }

    /// Everyone's last place on the film's line, and the choice to start from the earliest.
    fn continue_card(&mut self, ui: &Ui, card: Rect, point: f64) {
        let chosen = self.session.start_at.is_some_and(|at| (at - point).abs() < 0.5);
        let words = if chosen { format!("Continuing from {}", clock(point)) } else { "Continue from where we left".to_string() };
        let resp = ui.interact(card, ui.id().with("continue"), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, chosen, &words));
        let lit = ui.ctx().animate_bool_with_time(resp.id.with("on"), chosen, if self.motion.reduced { 0.0 } else { 0.2 });
        let p = ui.painter();
        p.rect_filled(card, ROW, color::NIGHT_2.lerp_to_gamma(color::AMBER_SOFT, lit));
        p.rect_stroke(card, ROW, Stroke::new(1.0_f32, color::LINE.lerp_to_gamma(color::AMBER.gamma_multiply(0.7), lit)), StrokeKind::Inside);
        let (x0, x1) = (card.left() + 15.5, card.right() - 15.5);
        p.text(pos2(x0, card.top() + 21.0), Align2::LEFT_CENTER, &words, theme::medium(text::SMALL), color::WOOL.lerp_to_gamma(color::AMBER, lit));
        let side = if chosen { ("From the start", theme::medium(12.5), color::TEXT_2) } else { ("", theme::medium(12.5), color::AMBER) };
        let side = if chosen { p.text(pos2(x1, card.top() + 21.0), Align2::RIGHT_CENTER, side.0, side.1, side.2) } else { p.text(pos2(x1, card.top() + 21.0), Align2::RIGHT_CENTER, clock(point), theme::mono_medium(13.0), color::AMBER) };
        let _ = side;
        let duration = self.session.my_duration();
        let y = card.bottom() - 21.0;
        let x_of = |at: f64| x0 + (x1 - x0) * (at / duration.max(1.0)).clamp(0.0, 1.0) as f32;
        p.rect_filled(Rect::from_min_max(pos2(x0, y - 2.0), pos2(x1, y + 2.0)), 2, color::WHITE_16);
        if duration > 0.0 {
            p.rect_filled(Rect::from_min_max(pos2(x0, y - 2.0), pos2(x_of(point), y + 2.0)), 2, self.session.accent());
            let mut places: Vec<_> = self.session.last_places.iter().map(|l| (l.at, l.identity)).collect();
            // The earliest on top: that is the one that counts.
            places.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (at, who) in places {
                let face = Rect::from_center_size(pos2(x_of(at).clamp(x0 + 10.0, x1 - 10.0), y), Vec2::splat(20.0));
                p.circle_filled(face.center(), 11.5, color::NIGHT_2);
                self.avatars.paint(p, face, who.character, who.face, None, Source::Auto, Color32::WHITE);
            }
        }
        if resp.clicked() {
            self.session.choose_start(if chosen { 0.0 } else { point });
        }
    }

    fn big_button(&mut self, ui: &mut Ui, at: Rect) {
        let next = self.next_step();
        let counting = matches!(self.session.stage, Stage::Countdown { .. });
        let (label, kind, on) = match &next {
            Next::Fetch => ("Get the film".to_string(), Kind::Primary, true),
            Next::Choose => ("Choose a film".into(), Kind::Primary, true),
            Next::Arriving => ("I'm ready".into(), Kind::Primary, false),
            Next::Ready => ("I'm ready".into(), Kind::Primary, true),
            Next::Join => ("Join the film".into(), Kind::Primary, true),
            Next::Waiting(_) if self.session.members.is_empty() => ("Ready · waiting for a friend".into(), Kind::Sync, true),
            Next::Waiting(names) if names.is_empty() => ("Ready · starting together".into(), Kind::Sync, true),
            Next::Waiting(names) if names.len() == 1 => (format!("Ready · waiting for {}", bidi::visual(&names[0])), Kind::Sync, true),
            Next::Waiting(names) => (format!("Ready · waiting for {}", names.len()), Kind::Sync, true),
        };
        let mut row = ui.new_child(UiBuilder::new().max_rect(at).layout(egui::Layout::top_down(Align::Min)));
        if !widgets::button_sized(&mut row, &label, None, kind, None, READY_H, on && !counting).clicked() {
            return;
        }
        match next {
            Next::Fetch => {
                // How much room there is, and whether this would eat someone's mobile data.
                self.phone = None;
                self.asks.push(Ask::Phone);
                self.open_over(Over::Fetch);
            }
            Next::Choose => self.choose_film(),
            Next::Join => self.session.act(Act::JoinMovie),
            Next::Ready | Next::Waiting(_) => self.session.act(Act::ToggleReady),
            Next::Arriving => {}
        }
    }

    fn choose_film(&mut self) {
        // Android hands over an open file, not a place on the phone; the shared core can only
        // open places so far.
        self.session.toasts.info("Films on this phone come next");
    }

    fn settings_line(&self) -> String {
        let room = &self.session.room;
        let mut parts = Vec::new();
        if let Some(subs) = self.session.player.as_ref().filter(|_| self.session.file.is_some()).map(|p| p.sub_tracks()).filter(|t| !t.is_empty()) {
            let on = subs.iter().find(|t| t.2).map_or("off".to_string(), |t| t.1.split(" · ").next().unwrap_or(&t.1).to_string());
            parts.push(format!("Subtitles {on}"));
        }
        parts.push(format!("Drift {} s", room.margin));
        parts.push(if room.countdown == 0 { "No countdown".into() } else { format!("Count {} s", room.countdown) });
        parts.join(" · ")
    }
}

/// A word that can be tapped: the tap reaches 48 points.
pub fn tap(ui: &Ui, words: Rect, name: &str, label: &str) -> bool {
    let hit = Rect::from_center_size(words.center(), words.size().max(Vec2::splat(TOUCH)));
    let resp = ui.interact(hit, ui.id().with(("tap", name)), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    theme::focus_ring(ui.painter(), words.expand(4.0), egui::CornerRadius::same(6), &resp);
    resp.clicked()
}

/// Who a set of faces belongs to, in seat order: us first.
pub fn everyone(app: &App) -> (Vec<Identity>, Option<usize>) {
    let s = &app.session;
    let ids: Vec<&String> = s.members.keys().collect();
    let faces = std::iter::once(s.my_identity()).chain(ids.iter().map(|id| s.identity_of(id))).collect();
    let host = s.room_host.as_ref().and_then(|h| if *h == s.me { Some(0) } else { ids.iter().position(|id| *id == h).map(|i| i + 1) });
    (faces, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(fingerprint: &str, duration: f64) -> FileInfo {
        FileInfo { name: "film.mkv".into(), size: 1, fingerprint: fingerprint.into(), duration, fetching: None, sharing: true }
    }

    #[test]
    fn the_worst_news_about_the_copies_comes_first() {
        let (mine, same, other, cut) = (file("a", 100.0), file("a", 100.0), file("b", 400.0), file("c", 101.0));
        let said = |others: &[(&str, Option<&FileInfo>)]| same_film(Some(&mine), others).1;
        assert_eq!(said(&[("Yacine", Some(&same)), ("Rania", Some(&same))]), "Everyone has the same file");
        assert_eq!(said(&[("Yacine", None), ("Rania", Some(&cut)), ("Amine", Some(&other))]), "Amine has a different film");
        assert_eq!(said(&[("Yacine", None), ("Rania", Some(&cut))]), "Rania has another copy, same length");
        assert_eq!(said(&[("Yacine", None), ("Rania", Some(&same))]), "Yacine doesn't have the film yet");
        assert!(same_film(Some(&mine), &[("Yacine", Some(&same))]).0);
        assert!(!same_film(Some(&mine), &[]).0, "alone is not everyone");
        assert!(!same_film(None, &[("Yacine", Some(&same))]).0);
    }

    #[test]
    fn facts_read_like_the_guide() {
        assert_eq!(runtime(131), "2 h 11");
        assert_eq!(runtime(125), "2 h 05");
        assert_eq!(runtime(44), "44 min");
        assert_eq!(kind("The.Long.Ridge.2024.1080p.mkv", None), "MKV 1080p");
        assert_eq!(kind("film.mkv", Some(804)), "MKV 1080p");
        assert_eq!(kind("film.mp4", Some(2160)), "MP4 4K");
        assert_eq!(kind("film", None), "");
        assert_eq!(pace(5_120_000.0), " · 5.1 MB/s");
        assert_eq!(pace(104_000.0), " · 104 KB/s");
        assert_eq!(pace(0.0), "");
    }
}
