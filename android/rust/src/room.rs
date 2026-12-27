//! What opens over a room: leaving it, its settings, getting the film from a friend, chat.

use crate::glide::Glide;
use crate::app::{App, Ask};
use crate::home::broken;
use crate::emoji;
use egui::{Align2, Color32, Context, Rect, ScrollArea, Sense, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use lamma_core::media;
use lamma_core::session::{Act, Stage};
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::sheet::{Floor, Sheet, SheetEvent};
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, TOUCH, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color, tokens::radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// "Leave the party?", asked before leaving a room on purpose.
    Leave,
    Settings,
    /// Before many gigabytes: how big, how much room, and whose data.
    Fetch,
    Chat,
    /// Friends to ask over, and the link for the others.
    Invite,
    /// About one friend, from Home.
    Friend,
    /// How long chat stays over the film.
    Overlay,
    /// Finding a film for a watch list.
    Find,
    /// One film on a watch list.
    Entry,
    NewList,
    EditList,
    Relay,
    /// The room during the film: who to ask over, the lobby, its settings, leaving.
    Menu,
    /// The film's sound and subtitles, for this phone.
    Tracks,
    /// One card of the history.
    Past,
    /// A file another app sent: asked about before the room gets it.
    Share,
    /// Setting an evening, or changing its hour.
    Tonight,
    /// Someone's copy won't be there by the hour.
    Late,
    /// One small question about an evening.
    Small,
}

impl Over {
    const ALL: [Over; 19] = [Over::Leave, Over::Settings, Over::Fetch, Over::Chat, Over::Invite, Over::Friend, Over::Overlay, Over::Find, Over::Entry, Over::NewList, Over::EditList, Over::Relay, Over::Menu, Over::Tracks, Over::Past, Over::Share, Over::Tonight, Over::Late, Over::Small];

    /// Makes no sense without a room around it.
    fn needs_room(self) -> bool {
        !matches!(self, Over::Friend | Over::Overlay | Over::Find | Over::Entry | Over::NewList | Over::EditList | Over::Relay | Over::Past | Over::Share | Over::Tonight | Over::Late | Over::Small)
    }
}

/// Choosing one of the film's own tracks, inside the settings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tracks {
    Sound,
    Subtitles,
}

pub struct Overs {
    pub open: Option<Over>,
    sheets: [(Over, Sheet); Over::ALL.len()],
    tracks: Option<Tracks>,
    /// Who the friend sheet is about.
    pub friend: Option<String>,
    /// The film was on screen in the last frame.
    showing: bool,
}

impl Default for Overs {
    fn default() -> Self {
        Self { open: None, sheets: Over::ALL.map(|o| (o, Sheet::new(("room", o as u8)))), tracks: None, friend: None, showing: false }
    }
}

/// What Android says about itself before a big download.
#[derive(Clone, Copy)]
pub struct Phone {
    pub free: u64,
    /// Mobile data, or a hotspot that counts.
    pub metered: bool,
}

impl App {
    pub fn open_over(&mut self, over: Over) {
        self.veil_wanted = self.overs.open.is_none();
        self.overs.open = Some(over);
        self.overs.tracks = None;
    }

    pub fn close_over(&mut self) {
        if self.overs.open == Some(Over::Entry) && self.back_from_moving() {
            return;
        }
        // The list of tracks goes back to the settings first.
        if self.overs.open == Some(Over::Settings) && self.overs.tracks.take().is_some() {
            return;
        }
        self.typing.close(&mut self.asks);
        if let Some(over) = self.overs.open.take() {
            self.evening_put_away(over);
        }
    }

    /// `open` is what was open as the frame began.
    pub fn over_sheets(&mut self, ctx: &Context, floor: &Floor, open: Option<Over>) {
        // The film starting puts away what belongs to the lobby.
        let showing = self.session.player_showing();
        let started = showing && !std::mem::replace(&mut self.overs.showing, showing);
        if (!self.session.in_room() && self.overs.open.is_some_and(Over::needs_room)) || (started && matches!(self.overs.open, Some(Over::Fetch | Over::Settings | Over::Invite | Over::Chat))) {
            if self.overs.open.take() == Some(Over::Chat) {
                self.typing.close(&mut self.asks);
            }
        }
        // A file that waited on its sheet is not shared once the sheet is gone.
        if self.overs.open != Some(Over::Share) {
            self.put_away_offer();
        }
        let motion = self.motion;
        for i in 0..Over::ALL.len() {
            let over = self.overs.sheets[i].0;
            let mut sheet = std::mem::replace(&mut self.overs.sheets[i].1, Sheet::new(0));
            let event = sheet.show(ctx, floor, open == Some(over) && self.overs.open == Some(over), &motion, |ui| match over {
                Over::Leave => self.leave_inside(ui),
                Over::Settings => self.settings_inside(ui, floor),
                Over::Fetch => self.fetch_inside(ui),
                Over::Chat => self.chat_inside(ui, floor),
                Over::Invite => self.invite_inside(ui),
                Over::Friend => self.friend_inside(ui),
                Over::Overlay => self.overlay_inside(ui),
                Over::Find => self.find_inside(ui, floor),
                Over::Entry => self.entry_inside(ui, floor),
                Over::NewList => self.new_list_inside(ui, floor),
                Over::EditList => self.edit_list_inside(ui),
                Over::Relay => self.relay_inside(ui),
                Over::Menu => self.menu_inside(ui),
                Over::Tracks => self.sound_inside(ui, floor),
                Over::Past => self.past_inside(ui),
                Over::Share => self.share_inside(ui),
                Over::Tonight => self.tonight_inside(ui, floor),
                Over::Late => self.late_inside(ui),
                Over::Small => self.small_inside(ui),
            });
            self.overs.sheets[i].1 = sheet;
            if event == SheetEvent::Dismissed {
                self.overs.tracks = None;
                self.back_from_moving();
                self.close_over();
            }
        }
    }

    fn leave_inside(&mut self, ui: &mut Ui) {
        let note = if self.session.members.is_empty() { "The room closes when you leave." } else { "Your place in the film stays here for everyone." };
        let row = top(ui, "Leave the party?", note);
        let half = (row.width() - 12.0) / 2.0;
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        buttons.spacing_mut().item_spacing.x = 12.0;
        if widgets::button(&mut buttons, "Stay", None, Kind::Secondary, Some(half), true).clicked() {
            self.overs.open = None;
        }
        if widgets::button(&mut buttons, "Leave", None, Kind::Danger, Some(half), true).clicked() && self.overs.open.take().is_some() {
            // Says goodbye, and keeps our place in the film for everyone.
            self.session.leave_room();
        }
        ui.allocate_rect(row, Sense::hover());
    }

    fn fetch_inside(&mut self, ui: &mut Ui) {
        let Some((info, from)) = self.session.fetchable() else {
            let row = top(ui, "The film isn't there any more", "Nobody in the room can send it right now.");
            ui.allocate_rect(Rect::from_min_size(row.min, vec2(row.width(), 1.0)), Sense::hover());
            return;
        };
        let names = from.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(" and ");
        let row = top(ui, "Get the film?", &format!("From {names}, in original quality"));
        let p = ui.painter().clone();
        let card = Rect::from_min_size(row.min, vec2(row.width(), 72.0));
        p.rect_filled(card, radius::L, color::SMOKE.gamma_multiply(0.7));
        icons::paint(&p, Rect::from_center_size(pos2(card.left() + 28.0, card.center().y), Vec2::splat(22.0)), Icon::Film, color::AMBER);
        let x = card.left() + 56.0;
        let name = broken(&p, &info.name, &theme::medium(text::SMALL), card.right() - 16.0 - x, 1).join("");
        p.text(pos2(x, card.center().y - 10.0), Align2::LEFT_CENTER, name, theme::medium(text::SMALL), color::WOOL);
        let free = self.phone.map(|f| f.free);
        // Keep a little room to breathe: a full phone misbehaves.
        let fits = free.is_none_or(|free| free > info.size.saturating_add(300_000_000));
        let size = match free {
            Some(free) => format!("{} · {} free on this phone", media::size_text(info.size), media::size_text(free)),
            None => media::size_text(info.size),
        };
        p.text(pos2(x, card.center().y + 11.0), Align2::LEFT_CENTER, size, theme::body(13.0), if fits { color::TEXT_3 } else { color::BAD });
        let mut y = card.bottom() + 12.0;
        let warning = if !fits {
            Some(("Not enough room. Free some space first.", color::BAD))
        } else if self.phone.is_some_and(|f| f.metered) {
            Some(("You're on mobile data: this counts towards it.", color::WARN))
        } else {
            None
        };
        if let Some((words, tone)) = warning {
            p.text(pos2(card.left(), y + 8.0), Align2::LEFT_CENTER, words, theme::body(13.0), tone);
            y += 28.0;
        }
        let button = Rect::from_min_size(pos2(card.left(), y + 4.0), vec2(card.width(), BUTTON_H));
        let mut row = ui.new_child(UiBuilder::new().max_rect(button));
        if widgets::button(&mut row, "Get the film", None, Kind::Primary, None, fits && self.phone.is_some()).clicked() && self.overs.open.take().is_some() {
            self.session.act(Act::Fetch);
        }
        ui.allocate_rect(button, Sense::hover());
    }

    fn settings_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        if let Some(tracks) = self.overs.tracks {
            return self.tracks_inside(ui, tracks, floor);
        }
        let row = top(ui, "Room settings", "These apply to everyone in the room");
        let (left, right) = (row.left(), row.right());
        let mut y = row.top() - 8.0;
        let height = (floor.screen.height() - floor.top_inset - floor.bottom_inset - 130.0).max(160.0);
        let area = Rect::from_min_max(pos2(left, y), pos2(right, y + height));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
        let out = ScrollArea::vertical().id_salt("settings").max_height(height).glide(&mut inner, |ui| {
            let start = ui.max_rect().min;
            y = start.y;
            let mut row = |ui: &mut Ui, title: &str, note: Option<&str>| {
                let rect = Rect::from_min_max(pos2(left, y), pos2(right, y + 58.0));
                let lift = if note.is_some() { 9.0 } else { 0.0 };
                ui.painter().text(pos2(left, rect.center().y - lift), Align2::LEFT_CENTER, title, theme::body(15.0), color::WOOL);
                if let Some(note) = note {
                    ui.painter().text(pos2(left, rect.center().y + 10.0), Align2::LEFT_CENTER, note, theme::body(12.5), color::TEXT_3);
                }
                y = rect.bottom();
                let child = ui.new_child(UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
                (rect, child)
            };

            let mut at = usize::from(self.session.room.margin.clamp(1, 3)) - 1;
            if widgets::segmented(&mut row(ui, "Drift allowed", None).1, &["1 s", "2 s", "3 s"], &mut at).changed() {
                self.session.change_room(|r| r.margin = at as u8 + 1);
            }
            let counts = [3u8, 5, 0];
            let mut at = counts.iter().position(|c| *c == self.session.room.countdown).unwrap_or(usize::MAX);
            if widgets::segmented(&mut row(ui, "Countdown", None).1, &["3 s", "5 s", "Off"], &mut at).changed() {
                self.session.change_room(|r| r.countdown = counts[at]);
            }
            // Everyone, only me, or (shown, not choosable) only someone else.
            let me = self.session.me.clone();
            let controller = self.session.room.controller.clone();
            let other = controller.as_ref().filter(|c| **c != me).map(|c| self.session.members.get(c).map_or("Someone".to_string(), |m| m.name.clone()));
            let mut options = vec!["Everyone", "Only me"];
            options.extend(other.as_deref());
            let mut at = if controller.is_none() { 0 } else if other.is_none() { 1 } else { 2 };
            if widgets::segmented(&mut row(ui, "Who can control", None).1, &options, &mut at).changed() && at < 2 {
                self.session.change_room(|r| r.controller = (at == 1).then_some(me));
            }
            let mut on = self.session.room.save_chat;
            if widgets::switch(&mut row(ui, "Save this session", Some("Keep the chat with the film")).1, "Save this session", &mut on).changed() {
                self.session.change_room(|r| r.save_chat = on);
            }
            let shared = self.session.subtitle.as_ref().map(|s| format!("{} (from {})", s.name, s.from));
            let mut pick = false;
            let (rect, _) = row(ui, "Subtitles for everyone", Some(shared.as_deref().unwrap_or("Send a subtitle file to the room")));
            let add = Rect::from_center_size(pos2(right - 38.0, rect.center().y), vec2(76.0, 40.0));
            if widgets::pill(ui, add, "Add", None).clicked() {
                pick = true;
            }
            let shared = self.session.skips.as_ref().map(|s| s.name.clone());
            let (rect, _) = row(ui, "Scenes to skip", Some(shared.as_deref().unwrap_or("A .mcf or .skp file, for everyone")));
            let add = Rect::from_center_size(pos2(right - 38.0, rect.center().y), vec2(76.0, 40.0));
            if ui.push_id("skips", |ui| widgets::pill(ui, add, "Add", None).clicked()).inner {
                pick = true;
            }

            let tracks = self.session.player.as_ref().filter(|_| self.session.file.is_some()).map(|p| (p.audio_tracks(), p.sub_tracks())).unwrap_or_default();
            if tracks.0.len() > 1 || !tracks.1.is_empty() {
                let (rect, _) = row(ui, "", None);
                ui.painter().hline(left..=right, rect.top() + 14.0, egui::Stroke::new(1.0_f32, color::LINE));
                ui.painter().text(pos2(left, rect.top() + 38.0), Align2::LEFT_CENTER, "Only for you", theme::body(13.0), color::TEXT_3);
                let mut choice = |ui: &mut Ui, title: &str, now: String, which: Tracks| {
                    let (rect, _) = row(ui, title, None);
                    let resp = ui.interact(rect, ui.id().with(title), Sense::click());
                    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{title}: {now}")));
                    let words = broken(ui.painter(), &now, &theme::body(text::SMALL), 190.0, 1).join("");
                    ui.painter().text(pos2(right - 20.0, rect.center().y), Align2::RIGHT_CENTER, words, theme::body(text::SMALL), color::TEXT_2);
                    let c = pos2(right - 5.0, rect.center().y);
                    ui.painter().line(vec![c + vec2(-2.5, -4.5), c + vec2(2.5, 0.0), c + vec2(-2.5, 4.5)], egui::Stroke::new(1.6_f32, color::TEXT_2));
                    if resp.clicked() {
                        self.overs.tracks = Some(which);
                    }
                };
                if tracks.0.len() > 1 {
                    choice(ui, "Sound", tracks.0.iter().find(|t| t.2).map_or("Default".into(), |t| t.1.clone()), Tracks::Sound);
                }
                if !tracks.1.is_empty() {
                    choice(ui, "Subtitles", tracks.1.iter().find(|t| t.2).map_or("Off".into(), |t| t.1.clone()), Tracks::Subtitles);
                }
            }
            if pick {
                self.asks.push(Ask::PickFile);
            }
            let me = self.session.my_identity();
            let (rect, _) = row(ui, "Your character", Some(&me.describe()));
            let change = Rect::from_center_size(pos2(right - 45.0, rect.center().y), vec2(90.0, 40.0));
            // It takes the lobby's place; while the film shows it waits for the lobby.
            if !self.session.player_showing() && ui.push_id("me", |ui| widgets::pill(ui, change, "Change", None).clicked()).inner {
                self.overs.open = None;
                self.open_me();
            }
            ui.allocate_rect(Rect::from_min_max(start, pos2(right, y)), Sense::hover());
            y - start.y
        });
        ui.allocate_rect(Rect::from_min_size(area.min, vec2(area.width(), out.inner.min(height))), Sense::hover());
    }

    fn tracks_inside(&mut self, ui: &mut Ui, which: Tracks, floor: &Floor) {
        let title = if which == Tracks::Sound { "Sound" } else { "Subtitles" };
        let row = top(ui, title, "Only for you, on this phone");
        let Some(player) = &self.session.player else { return };
        let mut list: Vec<(Option<i64>, String, bool)> = match which {
            Tracks::Sound => player.audio_tracks(),
            Tracks::Subtitles => player.sub_tracks(),
        }
        .into_iter()
        .map(|(id, label, on)| (Some(id), label, on))
        .collect();
        if which == Tracks::Subtitles {
            let none = list.iter().all(|t| !t.2);
            list.insert(0, (None, "Off".into(), none));
        }
        let chosen = choices(ui, row, floor.screen.height() * 0.5, &list);
        if let Some(id) = chosen {
            match (which, id) {
                (Tracks::Sound, Some(id)) => player.select_audio(id),
                (Tracks::Subtitles, id) => player.select_subtitle(id),
                _ => {}
            }
            self.overs.tracks = None;
        }
    }

    /// The room, from the film: everything that has no button of its own there.
    fn menu_inside(&mut self, ui: &mut Ui) {
        let (faces, _) = crate::lobby::everyone(self);
        let note = match faces.len() {
            1 => "Nobody else is here yet".to_string(),
            n => format!("{n} of you are watching"),
        };
        let row = top(ui, "This room", &note);
        let s = &self.session;
        let mut list = vec![(Icon::Share, "Invite friends"), (Icon::Lobby, "Back to the lobby")];
        if s.episode.is_some() && s.intro_mark.is_none() && s.stage == Stage::Watching {
            list.push((Icon::SkipIntro, "The intro starts here"));
        }
        list.extend([(Icon::Settings, "Room settings"), (Icon::Leave, "Leave the party")]);
        // Sideways they stand in two columns, or the last ones would fall off the screen.
        let columns = if row.width() > 520.0 { 2 } else { 1 };
        let width = (row.width() - 16.0 * (columns - 1) as f32) / columns as f32;
        let mut chosen = None;
        let start = row.min - vec2(0.0, 10.0);
        for (i, (icon, words)) in list.iter().enumerate() {
            let at = Rect::from_min_size(start + vec2((i % columns) as f32 * (width + 16.0), (i / columns) as f32 * 52.0), vec2(width, 52.0));
            let resp = ui.interact(at, ui.id().with(("menu", i)), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *words));
            let p = ui.painter();
            if resp.is_pointer_button_down_on() {
                p.rect_filled(at.expand2(vec2(8.0, 0.0)), radius::M, color::SMOKE);
            }
            let tone = if *icon == Icon::Leave { color::BAD } else { color::WOOL };
            icons::paint(p, Rect::from_center_size(at.left_center() + vec2(12.0, 0.0), Vec2::splat(20.0)), *icon, if *icon == Icon::Leave { tone } else { color::TEXT_2 });
            p.text(at.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, *words, theme::body(text::BODY), tone);
            theme::focus_ring(p, at, radius::M, &resp);
            if resp.clicked() {
                chosen = Some(*icon);
            }
        }
        let rows = list.len().div_ceil(columns);
        ui.allocate_rect(Rect::from_min_size(start, vec2(row.width(), rows as f32 * 52.0)), Sense::hover());
        let Some(chosen) = chosen else { return };
        self.overs.open = None;
        match chosen {
            Icon::Share => self.invite_someone(),
            Icon::Lobby => {
                // Only this phone steps out; the others keep watching.
                let s = &mut self.session;
                s.record_history();
                s.set_paused(true);
                s.stage = Stage::Lobby;
                s.ready = false;
                s.tray_open = false;
                s.send_presence();
            }
            Icon::SkipIntro => self.session.mark_intro(),
            Icon::Settings => self.open_over(Over::Settings),
            _ => self.open_over(Over::Leave),
        }
    }

    /// The film's subtitles and sound, straight from the film.
    fn sound_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let row = top(ui, "Subtitles and sound", "Only for you, on this phone");
        let Some(player) = &self.session.player else { return };
        let (sounds, subs) = (player.audio_tracks(), player.sub_tracks());
        let none = subs.iter().all(|t| !t.2);
        let mut list: Vec<((Tracks, Option<i64>), String, bool)> = vec![((Tracks::Subtitles, None), "No subtitles".into(), none)];
        list.extend(subs.into_iter().map(|(id, label, on)| ((Tracks::Subtitles, Some(id)), label, on)));
        // One soundtrack is no choice.
        if sounds.len() > 1 {
            list.extend(sounds.into_iter().map(|(id, label, on)| ((Tracks::Sound, Some(id)), format!("Sound: {label}"), on)));
        }
        let tallest = (floor.screen.height() - floor.top_inset - floor.bottom_inset - 130.0).clamp(96.0, 420.0);
        match choices(ui, row, tallest, &list) {
            Some((Tracks::Sound, Some(id))) => player.select_audio(id),
            Some((Tracks::Subtitles, id)) => player.select_subtitle(id),
            _ => return,
        }
        self.overs.open = None;
    }

    fn overlay_inside(&mut self, ui: &mut Ui) {
        let row = top(ui, "Chat over the film", "How long a line stays. Only for you.");
        let now = self.session.prefs.overlay_seconds;
        let list: Vec<(u64, String, bool)> = crate::you::OVERLAY.iter().map(|(s, words)| (*s, words.to_string(), *s == now)).collect();
        if let Some(seconds) = choices(ui, row, 400.0, &list) {
            self.session.prefs.overlay_seconds = seconds;
            self.session.save_prefs();
            self.overs.open = None;
        }
    }

    fn chat_inside(&mut self, ui: &mut Ui, floor: &Floor) {
        let page = ui.max_rect();
        widgets::heading(ui.painter(), page.min + vec2(0.0, 35.0), "Chat", text::HEADLINE, color::WOOL);
        let keys = floor.keyboard.max(floor.bottom_inset);
        let height = (floor.screen.height() - floor.top_inset - keys - 160.0).clamp(90.0, 430.0);
        let thread = Rect::from_min_size(page.min + vec2(0.0, 74.0), vec2(page.width(), height));
        self.chat_thread(ui, thread);
        let row = Rect::from_min_size(thread.left_bottom() + vec2(0.0, 12.0), vec2(page.width(), BUTTON_H_2));
        self.composer(ui, row);
        ui.allocate_rect(row, Sense::hover());
    }

    /// What was said, oldest first; it opens at the newest.
    pub fn chat_thread(&mut self, ui: &mut Ui, at: Rect) {
        if self.session.messages.is_empty() {
            ui.painter().text(at.center(), Align2::CENTER_CENTER, "Nothing said yet", theme::body(text::SMALL), color::TEXT_3);
            return;
        }
        let mut inner = ui.new_child(UiBuilder::new().max_rect(at));
        ScrollArea::vertical().id_salt("thread").auto_shrink(false).stick_to_bottom(true).glide(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = at.width();
            for m in &self.session.messages {
                let tint = if m.earlier { color::TEXT_2 } else { color::WOOL };
                // Words alone are broken by us, so Arabic stands at the right edge; with emoji or
                // a reaction among them they are laid out around the pictures.
                let pictures = (!emoji::find(&m.text).is_empty()).then(|| {
                    let side = if emoji::only_emoji(&m.text) { 40.0 } else { 22.0 };
                    emoji::layout(ui, &m.text, theme::body(text::BODY), tint, width - 40.0, side)
                });
                let rows = if pictures.is_some() { Vec::new() } else { broken(ui.painter(), &m.text, &theme::body(text::BODY), width - 40.0, usize::MAX) };
                let tall = pictures.as_ref().map_or(21.0 * rows.len() as f32, |l| l.galley.size().y);
                let (rect, resp) = ui.allocate_exact_size(vec2(width, 24.0 + tall + 11.0), Sense::hover());
                resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {}", m.who, m.text)));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let p = ui.painter();
                self.avatars.paint_identity(p, Rect::from_min_size(rect.min + vec2(0.0, 3.0), Vec2::splat(29.0)), &m.identity);
                let tone = if m.mine { color::AMBER } else { color::WOOL };
                p.text(rect.min + vec2(40.0, 11.0), Align2::LEFT_CENTER, bidi::visual(&m.who), theme::semibold(text::SMALL), tone);
                let time = if m.movie_time > 0.0 { crate::controls::clock(m.movie_time, false) } else { m.local_time.clone() };
                p.text(pos2(rect.right(), rect.top() + 11.0), Align2::RIGHT_CENTER, time, theme::mono(11.0), color::TEXT_3);
                let rtl = bidi::starts_rtl(&m.text);
                if let Some(laid) = &pictures {
                    let x = if rtl { rect.right() - laid.galley.size().x } else { rect.left() + 40.0 };
                    emoji::paint(laid, p, pos2(x, rect.top() + 24.0), &mut self.watch.emoji, &mut self.avatars, &m.identity, 1.0);
                }
                for (i, row) in rows.iter().enumerate() {
                    let y = rect.top() + 24.0 + 21.0 * i as f32;
                    let (x, align) = if rtl { (rect.right(), Align2::RIGHT_TOP) } else { (rect.left() + 40.0, Align2::LEFT_TOP) };
                    p.text(pos2(x, y), align, row, theme::body(text::BODY), tint);
                }
            }
        });
    }

    /// The message box and its send button.
    pub fn composer(&mut self, ui: &mut Ui, row: Rect) {
        let send = Rect::from_min_max(pos2(row.right() - TOUCH, row.top()), row.max);
        let field = Rect::from_min_max(row.min, pos2(send.left() - 8.0, row.bottom()));
        let mut draft = std::mem::take(&mut self.session.draft);
        let mut go = self.typing.field(ui, &mut self.asks, field, "chat", &mut draft, "Message the room");
        self.session.draft = draft;
        let some = !self.session.draft.trim().is_empty();
        let resp = ui.interact(send, ui.id().with("send"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, some, "Send"));
        let (fill, tone) = if some { (color::AMBER, color::INK) } else { (color::SMOKE, color::TEXT_3) };
        ui.painter().circle_filled(send.center(), TOUCH / 2.0, fill);
        icons::paint(ui.painter(), Rect::from_center_size(send.center(), Vec2::splat(20.0)), Icon::Send, tone);
        go |= resp.clicked();
        if go && some {
            // Goes out now, or waits while nobody can hear it (the core decides).
            self.session.send_message();
            if resp.clicked() {
                self.typing.start_over(&mut self.asks, "Message the room");
            }
        }
    }
}

/// A list to choose one thing from. Returns what was chosen.
pub fn choices<T: Clone>(ui: &mut Ui, row: Rect, tallest: f32, list: &[(T, String, bool)]) -> Option<T> {
    let height = (TOUCH * list.len() as f32).min(tallest);
    let area = Rect::from_min_size(row.min - vec2(0.0, 8.0), vec2(row.width(), height));
    let mut chosen = None;
    let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
    ScrollArea::vertical().id_salt("choices").max_height(height).auto_shrink(false).glide(&mut inner, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (id, label, on)) in list.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(vec2(area.width(), TOUCH), Sense::hover());
            let resp = ui.interact(rect, ui.id().with(("choice", i)), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, *on, label));
            let words = broken(ui.painter(), label, &theme::body(15.0), area.width() - 40.0, 1).join("");
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, words, theme::body(15.0), if *on { color::WOOL } else { color::TEXT_2 });
            if *on {
                icons::paint(ui.painter(), Rect::from_center_size(rect.right_center() - vec2(12.0, 0.0), Vec2::splat(18.0)), Icon::Check, color::AMBER);
            }
            if resp.clicked() {
                chosen = Some(id.clone());
            }
        }
    });
    ui.allocate_rect(area, Sense::hover());
    chosen
}

/// A sheet's title and the line under it. Returns where the rest begins.
pub fn top(ui: &Ui, title: &str, note: &str) -> Rect {
    let page = ui.max_rect();
    let p = ui.painter();
    widgets::heading(p, page.min + vec2(0.0, 35.0), title, text::HEADLINE, color::WOOL);
    let note = broken(p, note, &theme::body(text::SMALL), page.width(), 1).join("");
    p.text(page.min + vec2(0.0, 70.0), Align2::LEFT_TOP, note, theme::body(text::SMALL), Color32::from_rgb(0x9C, 0x96, 0xAB));
    Rect::from_min_size(page.min + vec2(0.0, 112.0), vec2(page.width(), BUTTON_H_2))
}
