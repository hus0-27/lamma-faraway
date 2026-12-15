//! Everything the phone app keeps between frames, and which screen shows.

use crate::field::{Typed, Typing, Writing};
use crate::friends::Friends;
use crate::home::{self, Home};
use crate::join::Join;
use crate::room::{Over, Overs, Phone};
use egui::{CentralPanel, Context, Frame as Ground, Rect, TextureHandle, Ui, pos2, vec2};
use lamma_core::player::Player;
use lamma_core::session::{Link, Session};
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
    PickSubtitle,
    /// Keep the screen on, or let it sleep again.
    Awake(bool),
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
    pub phone: Option<Phone>,
    /// A subtitle file that was picked, copied to where we can read it.
    pub subtitle: Option<String>,
    /// The open file of a film that was just picked.
    pub film: Option<i32>,
}

pub struct App {
    pub session: Session,
    pub folder: PathBuf,
    pub tab: Tab,
    pub motion: Motion,
    pub avatars: AvatarKit,
    pub logo: Logo,
    pub home: Home,
    pub friends: Friends,
    /// Saved posters, by TMDB path; `None` when the file is missing or broken.
    pub posters: HashMap<String, Option<TextureHandle>>,
    pub typing: Typing,
    pub join: Join,
    /// What is open over the room.
    pub overs: Overs,
    /// What Android last said about its storage and connection.
    pub phone: Option<Phone>,
    /// The landscape behind a lobby without a picture of its own.
    pub ridge: Option<TextureHandle>,
    /// Where notices sit on this screen, when not above the bottom bar.
    pub toasts_above: Option<f32>,
    awake: bool,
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

impl App {
    pub fn new(ctx: &Context, player: Result<Player, String>, folder: PathBuf) -> Self {
        theme::install(ctx);
        // A fingertip wanders more than a mouse before it means to drag.
        ctx.options_mut(|o| o.input_options.max_click_dist = lamma_design::mobile::tokens::gesture::SLOP);
        let (player, error) = match player {
            Ok(player) => (Some(player), None),
            Err(error) => (None, Some(error)),
        };
        let mut session = Session::new(ctx.clone(), player, Some(folder.clone()));
        if session.name.is_empty() {
            session.name = "Me".into();
        }
        if let Some(error) = error {
            session.toasts.error("player", format!("Films can't play here: {error}"));
        }
        Self {
            session,
            friends: Friends::load(&folder),
            folder,
            tab: Tab::Home,
            motion: Motion::default(),
            avatars: AvatarKit::new(),
            logo: Logo::default(),
            home: Home::default(),
            posters: HashMap::new(),
            typing: Typing::default(),
            join: Join::default(),
            overs: Overs::default(),
            phone: None,
            ridge: None,
            toasts_above: None,
            awake: false,
            veil: None,
            veil_wanted: false,
            asks: Vec::new(),
            holds_back: false,
            keyboard_was_up: false,
            #[cfg(feature = "check")]
            check: Default::default(),
        }
    }

    /// Android threw the drawing surface away, with every picture on it. Load them again.
    pub fn pictures_lost(&mut self, player: Result<Player, String>) {
        self.avatars = AvatarKit::new();
        self.logo = Logo::default();
        self.home = Home::default();
        self.posters.clear();
        self.veil = None;
        self.ridge = None;
        self.session.poster = None;
        self.session.backdrop = None;
        self.session.player = player.ok();
    }

    pub fn frame(&mut self, ctx: &Context, news: News) {
        self.motion = Motion { reduced: news.reduced_motion }.with_override(self.session.prefs.reduce_motion);
        self.session.reduced_motion = self.motion.reduced;
        self.session.chat_open = self.overs.open == Some(Over::Chat);
        if self.session.chat_open {
            self.session.unread = 0;
        }
        self.session.tick(ctx);
        // The core only looks at connections while in a room, so a notice about someone we lost
        // touch with would stay up after leaving. Looking once more takes it down.
        if !self.session.in_room() && !self.session.troubled.is_empty() {
            self.session.watch_connections();
        }
        self.meet_friends();

        // Putting the keyboard away (its own back gesture) ends typing.
        let keyboard_up = news.keyboard > 0.0;
        if self.keyboard_was_up && !keyboard_up {
            self.typing.close(&mut self.asks);
        }
        self.keyboard_was_up = keyboard_up;
        self.typing.take_in(news.typed);
        // A sheet opened during this frame shows in the next one, over a picture of this one.
        let (join, over) = (self.join.open, self.overs.open);
        if news.back {
            self.back();
        }
        if let Some(link) = news.invite {
            self.invited(&link);
        }
        if let Some(words) = news.pasted {
            self.join.pasted(&words);
        }
        if let Some(phone) = news.phone {
            self.phone = Some(phone);
        }
        if let Some(path) = news.subtitle {
            // Android's picker shows every kind of file.
            if lamma_core::subs::is_subtitle(&path) {
                self.session.share_subtitle(&path);
            } else {
                self.session.toasts.info("That isn't a subtitle file");
            }
        }
        self.toasts_above = None;
        #[cfg(feature = "check")]
        self.check.take_in(&mut self.session, news.film);

        let screen = ctx.screen_rect();
        let insets = news.insets;
        CentralPanel::default().frame(Ground::NONE.fill(color::NIGHT)).show(ctx, |ui| {
            let safe = insets.shrink(screen);
            if self.session.in_room() {
                return if self.session.player_showing() { self.watch_screen(ui, screen, safe) } else { self.lobby_screen(ui, screen, safe) };
            }
            let page = Rect::from_min_max(safe.min, pos2(screen.right() - insets.right, screen.bottom() - insets.bottom - NAVBAR_H));
            match self.tab {
                Tab::Home => self.home_tab(ui, page),
                #[cfg(feature = "check")]
                Tab::You => self.check_tab(ui, page, screen.bottom() - news.keyboard),
                tab => coming(ui, page, tab),
            }
            if let Some(tab) = navbar::navbar(ui, screen, insets.bottom, self.tab) {
                self.typing.close(&mut self.asks);
                self.tab = tab;
            }
        });
        let floor = Floor { screen, top_inset: insets.top, bottom_inset: insets.bottom, keyboard: news.keyboard, behind: self.veil.as_ref().map(|v| v.id()) };
        self.join_sheet(ctx, &floor, join);
        self.over_sheets(ctx, &floor, over);
        // Clear of the bottom bar, or of a sheet.
        let toasts = if join || over.is_some() { insets.top + 84.0 } else { self.toasts_above.unwrap_or(screen.bottom() - insets.bottom - NAVBAR_H - 12.0) };
        let toasts = pos2(screen.center().x, toasts);
        self.session.toasts.show(ctx, toasts, Backdrop::None, &self.motion, &mut self.avatars);

        let holds = self.typing.is_open() || self.join.open || self.in_or_entering() || self.tab != Tab::Home;
        if holds != self.holds_back {
            self.holds_back = holds;
            self.asks.push(Ask::Back(holds));
        }
        // The screen stays on while the film plays or is on its way.
        let playing = self.session.player_showing() && self.session.player.as_ref().is_some_and(|p| !p.get_bool("pause"));
        let awake = playing || self.session.fetch.as_ref().is_some_and(|f| !f.finished && self.session.in_room());
        if awake != self.awake {
            self.awake = awake;
            self.asks.push(Ask::Awake(awake));
        }
        // Friends' status keeps moving in a room; at rest the phone draws nothing at all.
        if self.in_or_entering() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn in_or_entering(&self) -> bool {
        !matches!(self.session.link, Link::Solo)
    }

    /// The back gesture closes the top thing first. In a room it asks before leaving; with
    /// nothing left to close Android never sends it here.
    fn back(&mut self) {
        if self.typing.is_open() {
            self.typing.close(&mut self.asks);
        } else if self.overs.open.is_some() {
            self.close_over();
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
        let soon = match self.home_screen(ui, page) {
            None => return,
            Some(Tapped::Me) => return self.tab = Tab::You,
            Some(Tapped::SeeAll) => return self.tab = Tab::History,
            // One room at a time: let the one being found answer first.
            Some(Tapped::Join | Tapped::Rejoin | Tapped::Start) if self.in_or_entering() => return,
            Some(Tapped::Start) => return self.session.create_room(),
            Some(Tapped::Join) => {
                self.open_join("");
                return;
            }
            Some(Tapped::Rejoin) => return self.session.rejoin_room(),
            Some(Tapped::Resume) => "Films on this phone come next",
        };
        self.session.toasts.info(soon);
    }

    /// Remember the faces of whoever is in the room with us.
    fn meet_friends(&mut self) {
        if !self.session.in_room() {
            return;
        }
        let now = chrono::Utc::now().timestamp();
        for (id, member) in &self.session.members {
            if member.fresh() {
                self.friends.met(&self.folder, id, &member.name, self.session.identity_of(id), now);
            }
        }
    }
}

/// A screen that isn't built yet says so.
fn coming(ui: &mut Ui, page: Rect, tab: Tab) {
    let p = ui.painter();
    let title = widgets::heading(p, page.min + vec2(EDGE, 24.0), tab.label(), text::SCREEN, color::WOOL);
    p.text(title.left_bottom() + vec2(0.0, 8.0), egui::Align2::LEFT_TOP, "This screen isn't built yet.", theme::body(text::BODY), color::TEXT_3);
}
