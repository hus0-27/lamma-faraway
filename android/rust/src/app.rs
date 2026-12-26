//! Everything the phone app keeps between frames, and which screen shows.

use crate::behind::{Behind, Card, Outside};
use crate::evening::{Alarm, Evenings, Notice, Say};
use crate::field::{Typed, Typing, Writing};
use crate::home::{self, Home};
use crate::invite::{Invite, Ring};
use crate::join::Join;
use crate::lists::Lists;
use crate::room::{Over, Overs, Phone};
use crate::watch::{Turn, Watch};
use egui::{CentralPanel, Context, Frame as Ground, Rect, TextureHandle, Ui, pos2, vec2};
use lamma_core::player::Player;
use lamma_core::session::{Act, Link, Session, Stage};
use lamma_design::avatar::AvatarKit;
use lamma_design::logo::Logo;
use lamma_design::mobile::insets::Insets;
use lamma_design::mobile::navbar::{self, Tab};
use lamma_design::mobile::sheet::Floor;
use lamma_design::mobile::tokens::{EDGE, NAVBAR_H, text};
use lamma_design::mobile::widgets;
use lamma_design::motion::Motion;
use lamma_design::{glass::Backdrop, theme, tokens::color};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Something only Android can do.
pub enum Ask {
    /// Open the keyboard, with Android's text box over `rect`.
    Type { turn: i32, rect: Rect, text: String, hint: String, writing: Writing },
    MoveTyping { rect: Rect },
    StopTyping,
    /// Whether the back gesture closes something here, or leaves the app.
    Back(bool),
    /// Choose a film, starting in this folder of the phone's storage if one is named.
    PickFilm { folder: String },
    Paste,
    Copy(String),
    /// Android's share sheet, with these words.
    Share(String),
    /// How much room there is, and whether the connection counts data.
    Phone,
    /// Hand a new version of Lamma to Android's own installer.
    Install(PathBuf),
    /// Choose a small file for the room: subtitles, or scenes to skip.
    PickFile,
    /// Open a web address in whatever app takes it.
    Open(String),
    /// Keep the screen on, or let it sleep again.
    Awake(bool),
    /// Hide Android's own bars, for the film sideways.
    Full(bool),
    /// Which way up the phone should be.
    Turn(Turn),
    /// We are in a room: keep us running, with this on the notification.
    Room(Card),
    RoomOver,
    /// Nobody is looking at Lamma: ring for an invitation.
    Ring(Ring),
    /// The invitation that rang was answered, or ran out.
    Hush(crate::invite::End),
    /// Whether friends could ask us over now, so Lamma has to stay reachable off the screen.
    Reach(bool),
    /// An evening's film is on its way: keep us running, with this on the notification. Without
    /// a title, no longer.
    Evening(Notice),
    /// Tell this while nobody is looking at Lamma.
    Say(Say),
    /// Wake us for the evening's hour, or no longer.
    Alarm(Option<Alarm>),
}

/// What Android brought since the last frame.
#[derive(Default)]
pub struct News {
    pub insets: Insets,
    /// How much of the bottom the keyboard covers, in points.
    pub keyboard: f32,
    pub reduced_motion: bool,
    pub typed: Vec<Typed>,
    pub back: bool,
    pub pasted: Option<String>,
    /// An invite link that was tapped somewhere on the phone.
    pub invite: Option<String>,
    /// A small file that was picked or shared, copied to where we can read it. Empty: it couldn't be.
    pub file: Option<String>,
    /// Words another app shared, or the words on a shared picture.
    pub shared: Option<String>,
    /// The address of a film that was just picked.
    pub film: Option<String>,
    pub outside: Outside,
    /// The friend whose invitation was pressed on its notification.
    pub called: Option<String>,
}

pub struct App {
    pub session: Session,
    pub folder: PathBuf,
    pub tab: Tab,
    pub motion: Motion,
    pub avatars: AvatarKit,
    pub logo: Logo,
    pub home: Home,
    /// Saved posters, by TMDB path; `None` when the file is missing or broken.
    pub posters: HashMap<String, Option<TextureHandle>>,
    pub typing: Typing,
    pub join: Join,
    pub lists: Lists,
    pub relay: crate::relay::Relay,
    pub me: crate::me::Me,
    pub past: crate::past::Past,
    /// Where the film is and how long, for pictures made without a player.
    #[cfg(test)]
    pub pretend: Option<(f64, f64)>,
    /// What is open over the room.
    pub overs: Overs,
    /// What Android last said about its storage and connection.
    pub phone: Option<Phone>,
    /// The landscape behind a lobby without a picture of its own.
    pub ridge: Option<TextureHandle>,
    /// Where notices sit on this screen, when not above the bottom bar.
    pub toasts_above: Option<f32>,
    /// Over the film they hang from this line instead, with the newest one lowest.
    pub toasts_below: Option<f32>,
    /// Where they were put in the last frame.
    toasts_at: f32,
    pub watch: Watch,
    pub behind: Behind,
    pub invite: Invite,
    pub evening: Evenings,
    pub updates: crate::updates::Updates,
    awake: bool,
    full: bool,
    /// The screen behind a sheet, blurred. A sheet about to open wants a new one, and waits
    /// for the frame without it to be drawn first.
    pub veil: Option<TextureHandle>,
    pub veil_wanted: bool,
    pub asks: Vec<Ask>,
    holds_back: bool,
    keyboard_was_up: bool,
    #[cfg(feature = "check")]
    pub check: crate::check::Check,
}

/// How far the notices reached above where they were put in the last frame, at least one notice.
/// With no sheet open nothing else lies that far forward. Their layers only tell their tops.
fn notices_tall(ctx: &Context, put_at: f32) -> f32 {
    let top = ctx.memory(|m| {
        let shown = m.layer_ids().filter(|l| l.order == egui::Order::Foreground && m.areas().visible_last_frame(l));
        shown.filter_map(|l| m.area_rect(l.id)).map(|r| r.top()).reduce(f32::min)
    });
    top.map_or(0.0, |top| put_at - top).clamp(44.0, 200.0)
}

impl App {
    pub fn new(ctx: &Context, player: Result<Player, String>, folder: PathBuf) -> Self {
        theme::install(ctx);
        // A fingertip wanders more than a mouse before it means to drag.
        ctx.options_mut(|o| o.input_options.max_click_dist = lamma_design::mobile::tokens::gesture::SLOP);
        let (player, error) = match player {
            Ok(player) => (Some(player), None),
            Err(error) => (None, Some(error)),
        };
        crate::friends::bring_over(&folder);
        let mut session = Session::new(ctx.clone(), player, Some(folder.clone()));
        if session.name.is_empty() {
            session.name = "Me".into();
        }
        // Until Android has said so, no evening's film comes over what may be mobile data.
        session.doing.metered = true;
        if let Some(error) = error {
            session.toasts.error("player", format!("Films can't play here: {error}"));
        }
        let mut app = Self {
            session,
            folder,
            tab: Tab::Home,
            motion: Motion::default(),
            avatars: AvatarKit::new(),
            logo: Logo::default(),
            home: Home::default(),
            posters: HashMap::new(),
            typing: Typing::default(),
            join: Join::default(),
            lists: Lists::default(),
            relay: Default::default(),
            me: Default::default(),
            past: Default::default(),
            #[cfg(test)]
            pretend: None,
            overs: Overs::default(),
            phone: None,
            ridge: None,
            toasts_above: None,
            toasts_below: None,
            toasts_at: 0.0,
            watch: Watch::default(),
            behind: Behind::default(),
            invite: Invite::default(),
            evening: Evenings::default(),
            updates: Default::default(),
            awake: false,
            full: false,
            veil: None,
            veil_wanted: false,
            asks: Vec::new(),
            holds_back: false,
            keyboard_was_up: false,
            #[cfg(feature = "check")]
            check: Default::default(),
        };
        app.welcome_after_update();
        app
    }

    /// Android threw the drawing surface away, with every picture on it. Load them again.
    pub fn pictures_lost(&mut self, player: Result<Player, String>) {
        self.avatars = AvatarKit::new();
        self.logo = Logo::default();
        self.home = Home::default();
        self.posters.clear();
        self.veil = None;
        self.ridge = None;
        self.me.pictures_lost();
        self.watch.pictures_lost();
        // It may be a new window, which knows nothing of what the old one was asked.
        (self.awake, self.full) = (false, false);
        self.session.poster = None;
        self.session.backdrop = None;
        self.session.player = player.ok();
        self.draw_paused();
    }

    pub fn frame(&mut self, ctx: &Context, news: News) {
        self.motion = Motion { reduced: news.reduced_motion }.with_override(self.session.prefs.reduce_motion);
        self.session.reduced_motion = self.motion.reduced;
        self.on_screen();
        self.session.chat_open = self.overs.open == Some(Over::Chat) || (self.session.player_showing() && self.watch.chat_in_sight());
        if self.session.chat_open {
            self.session.unread = 0;
        }
        self.look_at_phone();
        self.session.tick(ctx);
        self.mind_drift();
        self.mind_updates(ctx);
        // The core only looks at connections while in a room, so a notice about someone we lost
        // touch with would stay up after leaving. Looking once more takes it down.
        if !self.session.in_room() && !self.session.troubled.is_empty() {
            self.session.watch_connections();
        }

        // Putting the keyboard away (its own back gesture) ends typing.
        let keyboard_up = news.keyboard > 0.0;
        if self.keyboard_was_up && !keyboard_up {
            self.typing.close(&mut self.asks);
        }
        self.keyboard_was_up = keyboard_up;
        self.from_outside(news.outside);
        self.typing.take_in(news.typed);
        // A sheet opened during this frame shows in the next one, over a picture of this one.
        let (join, over) = (self.join.open, self.overs.open);
        let call = self.called(news.called);
        self.evening_seen();
        let question = self.evening_question();
        self.evening_sheets();
        match (&call, &question) {
            _ if !news.back => {}
            (Some(_), _) => self.answer(false),
            // Not answered yet: it waits on Home.
            (None, Some(e)) => self.session.put_off_question(&e.id),
            _ => self.back(),
        }
        if let Some(link) = news.invite {
            self.invited(&link);
        }
        if let Some(words) = news.shared {
            self.shared(&words);
        }
        if let Some(words) = news.pasted {
            self.join.pasted(&words);
        }
        if let Some(path) = news.file {
            // Android's picker shows every kind of file.
            let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
            if path.is_empty() {
                self.session.toasts.info("That file couldn't be opened");
            } else if matches!(ending.as_str(), "mcf" | "skp") {
                self.session.share_skips(&path);
            } else if lamma_core::subs::is_subtitle(&path) {
                self.session.share_subtitle(&path);
            } else {
                self.session.toasts.info("That isn't a subtitle or a skip file");
            }
        }
        self.toasts_above = None;
        self.toasts_below = None;
        if let Some(address) = news.film {
            let checking = cfg!(feature = "check") && self.tab == Tab::You && !self.session.in_room();
            #[cfg(feature = "check")]
            if checking {
                self.check_film(&address);
            }
            if !checking && !self.took_evening_film(&address) {
                // Opens a room too, when there is none: nobody watches alone.
                self.session.open_path(&address);
            }
        }

        if self.invite_covers() {
        } else if let Some(e) = &question {
            self.question_scene(ctx, news.insets, e);
        } else {
            self.page(ctx, news.insets, news.keyboard, join, over);
        }
        if let Some(call) = call {
            self.invite_scene(ctx, news.insets, &call);
        }

        let calling = self.session.calling_from.is_some();
        let holds = calling || question.is_some() || self.typing.is_open() || self.overs.open.is_some() || self.join.open || self.me.open || self.in_or_entering() || self.tab != Tab::Home;
        if holds != self.holds_back {
            self.holds_back = holds;
            self.asks.push(Ask::Back(holds));
        }
        // The screen stays on while the film plays or is on its way, and while a friend asks.
        let playing = self.session.player_showing() && self.session.player.as_ref().is_some_and(|p| !p.get_bool("pause"));
        let awake = calling || playing || self.session.fetch.as_ref().is_some_and(|f| !f.finished && self.session.in_room());
        if awake != self.awake {
            self.awake = awake;
            self.asks.push(Ask::Awake(awake));
        }
        let full = self.session.player_showing() && self.watch.sideways;
        if full != self.full {
            self.full = full;
            self.asks.push(Ask::Full(full));
        }
        // Out of the film, the phone turns as it is held again.
        if !self.session.player_showing() && std::mem::take(&mut self.watch.shown) {
            self.watch.locked = false;
            self.watch.chat = false;
            self.asks.push(Ask::Turn(Turn::Free));
        }
        self.tell_android();
        // Friends' status keeps moving in a room; at rest the phone draws nothing at all.
        if self.in_or_entering() {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if self.session.prefs.show_online && !self.session.friends.list.is_empty() {
            // Often enough to ask friends again, and for someone who left to fade.
            ctx.request_repaint_after(Duration::from_secs(10));
        }
    }

    /// Everything but an invitation: the screen of the moment, its sheet and the notices.
    fn page(&mut self, ctx: &Context, insets: Insets, keyboard: f32, join: bool, over: Option<Over>) {
        let screen = ctx.screen_rect();
        CentralPanel::default().frame(Ground::NONE.fill(color::NIGHT)).show(ctx, |ui| {
            let safe = insets.shrink(screen);
            // The film starting ends whatever was being changed about you.
            if self.me.open && self.session.player_showing() {
                self.close_me();
            }
            if self.me.open {
                self.toasts_above = Some(safe.bottom() - 12.0);
                return self.me_screen(ui, screen, safe, keyboard);
            }
            if self.session.in_room() {
                return if self.session.player_showing() { self.watch_screen(ui, screen, insets, keyboard) } else { self.lobby_screen(ui, screen, safe) };
            }
            let page = Rect::from_min_max(safe.min, pos2(screen.right() - insets.right, screen.bottom() - insets.bottom - NAVBAR_H));
            match self.tab {
                Tab::Home => self.home_tab(ui, page),
                #[cfg(feature = "check")]
                Tab::You => self.check_tab(ui, page, screen.bottom() - keyboard),
                #[cfg(not(feature = "check"))]
                Tab::You => self.settings_screen(ui, page),
                Tab::History => self.history_screen(ui, page),
                tab => coming(ui, page, tab),
            }
            if let Some(tab) = navbar::navbar(ui, screen, insets.bottom, self.tab) {
                self.typing.close(&mut self.asks);
                self.tab = tab;
            }
        });
        let floor = Floor { screen, top_inset: insets.top, bottom_inset: insets.bottom, keyboard, behind: self.veil.as_ref().map(|v| v.id()) };
        self.join_sheet(ctx, &floor, join);
        self.over_sheets(ctx, &floor, over);
        // One sheet followed another: the picture behind the first is behind the second too.
        if join || over.is_some() {
            self.veil_wanted = false;
        }
        // Clear of the bottom bar, or of a sheet.
        // They stack upwards from where they are put, so to hang they are put as far down as
        // they were tall a moment ago. A second one pushes that line down smoothly.
        let tall = ctx.animate_value_with_time(egui::Id::new("notices"), notices_tall(ctx, self.toasts_at), self.motion.fading(Duration::from_millis(160)).as_secs_f32());
        if let Some(line) = self.toasts_below {
            self.toasts_above = Some(line + tall);
        }
        let toasts = if join || over.is_some() { insets.top + 84.0 } else { self.toasts_above.unwrap_or(screen.bottom() - insets.bottom - NAVBAR_H - 12.0) };
        self.toasts_at = toasts;
        let toasts = pos2(screen.center().x, toasts);
        self.session.toasts.show(ctx, toasts, Backdrop::None, &self.motion, &mut self.avatars);

        // A notice was pressed: a friend's invitation goes to their room; one about someone we
        // lost touch with waits for them, as Sync does.
        match self.session.toasts.take_pressed() {
            Some(key) if key.starts_with("invite-") => {
                self.overs.open = None;
                self.join.open = false;
                self.session.join_friend(key.trim_start_matches("invite-"));
            }
            Some(_) if self.session.stage == Stage::Watching => self.session.act(Act::SyncNow),
            _ => {}
        }
    }

    pub fn in_or_entering(&self) -> bool {
        !matches!(self.session.link, Link::Solo)
    }

    /// The back gesture closes the top thing first. In a room it asks before leaving; with
    /// nothing left to close Android never sends it here.
    fn back(&mut self) {
        if self.typing.is_open() {
            self.typing.close(&mut self.asks);
        } else if self.overs.open.is_some() {
            self.close_over();
        } else if self.me.open && !self.session.player_showing() {
            self.close_me();
        } else if self.session.player_showing() && self.back_from_film() {
        } else if self.session.in_room() {
            self.open_over(Over::Leave);
        } else if self.in_or_entering() || self.join.open {
            self.close_join();
        } else {
            self.tab = Tab::Home;
        }
    }

    fn home_tab(&mut self, ui: &mut Ui, page: Rect) {
        use home::Tapped;
        match self.home_screen(ui, page) {
            None => {}
            Some(Tapped::Me) => self.open_me(),
            Some(Tapped::SeeAll) => self.tab = Tab::History,
            // One room at a time: let the one being found answer first.
            Some(Tapped::Join | Tapped::Rejoin | Tapped::Start | Tapped::Resume { .. }) if self.in_or_entering() => {}
            Some(Tapped::Start) => self.session.create_room(),
            Some(Tapped::Join) => self.open_join(""),
            Some(Tapped::Rejoin) => self.session.rejoin_room(),
            Some(Tapped::Friend(id)) => self.open_friend(&id),
            Some(Tapped::Resume { path, at }) => self.resume_from(&path, at),
        }
    }

    /// A room with this film, from these seconds.
    pub fn resume_from(&mut self, path: &str, at: f64) {
        // One room at a time: let the one being found answer first.
        if self.in_or_entering() {
        } else if lamma_core::media::open_film(path).is_ok() {
            self.session.resume_together(path, at);
        } else {
            self.session.toasts.info("That film was moved or deleted. Start a room and choose it again.");
        }
    }
}

/// A screen that isn't built yet says so.
fn coming(ui: &mut Ui, page: Rect, tab: Tab) {
    let p = ui.painter();
    let title = widgets::heading(p, page.min + vec2(EDGE, 24.0), tab.label(), text::SCREEN, color::WOOL);
    p.text(title.left_bottom() + vec2(0.0, 8.0), egui::Align2::LEFT_TOP, "This screen isn't built yet.", theme::body(text::BODY), color::TEXT_3);
}
