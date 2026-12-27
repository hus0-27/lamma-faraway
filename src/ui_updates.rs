//! New versions of Lamma: a card in the library when there is one, and Settings → Updates.
//!
//! It never interrupts: nothing about it shows in a room, nothing is fetched before "Update" is
//! pressed, and Lamma only closes when "Restart now" is.

use crate::ld::theme;
use crate::ld::tokens::{color, text};
use crate::ui_common::{self as common, Look};
use crate::{App, report};
use eframe::egui::{self, Align, CornerRadius, Layout, Rect, Sense, Ui, Vec2, pos2, vec2};
use lamma_core::updates::{self, Ready, Update};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

enum Stage {
    /// Nothing new, as far as we know.
    Quiet,
    Looking,
    Found(Update),
    /// How far the download is, in thousandths.
    Fetching(Update, Arc<AtomicU32>),
    Ready(Ready),
    /// What went wrong, and the update it was about.
    Trouble(String, Option<Update>),
}

enum News {
    Looked(Result<Option<Update>, String>),
    Fetched(Result<Ready, String>),
}

pub(crate) struct Updates {
    stage: Stage,
    news: Option<Receiver<News>>,
    /// When to ask next.
    next: Instant,
    /// Asked for with the button: then the answer is shown even if it is "nothing new".
    asked: bool,
    up_to_date: bool,
    /// "Later" was pressed: the card stays away until Lamma is opened again.
    later: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self { stage: Stage::Quiet, news: None, next: Instant::now() + updates::FIRST_LOOK, asked: false, up_to_date: false, later: false }
    }
}

enum Press {
    Look,
    Fetch(Update),
    Restart,
    Later,
    Website,
}

fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1024 * 1024))
}

impl App {
    /// Called once, at the start: say so when this is a newer Lamma than the last one opened here.
    pub(crate) fn welcome_after_update(&mut self) {
        if self.prefs.last_version == VERSION {
            return;
        }
        if !self.prefs.last_version.is_empty() && updates::is_newer(VERSION, &self.prefs.last_version) {
            report::note(&format!("updated from {}", self.session.prefs.last_version));
            self.toasts.success(format!("Lamma is now {VERSION}"));
        }
        self.prefs.last_version = VERSION.into();
        self.save_prefs();
        std::thread::spawn(updates::tidy);
    }

    /// Hear back from the threads, and ask the website now and then.
    pub(crate) fn mind_updates(&mut self, ctx: &egui::Context) {
        if let Some(news) = &self.updates.news {
            match news.try_recv() {
                Ok(News::Looked(answer)) => {
                    self.updates.news = None;
                    let asked = std::mem::take(&mut self.updates.asked);
                    self.updates.stage = match answer {
                        Ok(Some(update)) => {
                            report::note(&format!("version {} is out", update.version));
                            Stage::Found(update)
                        }
                        Ok(None) => {
                            self.updates.up_to_date = asked;
                            Stage::Quiet
                        }
                        Err(words) if asked => Stage::Trouble(words, None),
                        Err(_) => Stage::Quiet,
                    };
                }
                Ok(News::Fetched(answer)) => {
                    self.updates.news = None;
                    let about = match std::mem::replace(&mut self.updates.stage, Stage::Quiet) {
                        Stage::Fetching(update, _) => Some(update),
                        _ => None,
                    };
                    self.updates.stage = match answer {
                        Ok(ready) => Stage::Ready(ready),
                        Err(words) => {
                            report::note(&format!("update: {words}"));
                            Stage::Trouble(words, about)
                        }
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    self.updates.news = None;
                    self.updates.stage = Stage::Quiet;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        // A build being worked on doesn't ask, unless a test tells it whom to ask.
        let may = self.prefs.look_for_updates && self.room_check.is_none() && (!cfg!(debug_assertions) || std::env::var_os("LAMMA_UPDATES").is_some());
        if may && matches!(self.updates.stage, Stage::Quiet) && self.updates.news.is_none() && Instant::now() >= self.updates.next {
            self.look_for_update(ctx, false);
        }
    }

    fn look_for_update(&mut self, ctx: &egui::Context, asked: bool) {
        let (tell, news) = channel();
        self.updates.news = Some(news);
        self.updates.next = Instant::now() + updates::LOOK_AGAIN;
        self.updates.asked = asked;
        self.updates.up_to_date = false;
        if asked {
            self.updates.stage = Stage::Looking;
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tell.send(News::Looked(updates::look(VERSION)));
            ctx.request_repaint();
        });
    }

    fn press_update(&mut self, ctx: &egui::Context, press: Press) {
        match press {
            Press::Look => self.look_for_update(ctx, true),
            Press::Later => self.updates.later = true,
            Press::Website => ctx.open_url(egui::OpenUrl::new_tab(updates::download_page())),
            Press::Fetch(update) => {
                let (tell, news) = channel();
                let far = Arc::new(AtomicU32::new(0));
                self.updates.news = Some(news);
                self.updates.later = false;
                self.updates.stage = Stage::Fetching(update.clone(), far.clone());
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let fetched = updates::fetch(&update, |part| {
                        let now = (part * 1000.0) as u32;
                        if far.swap(now, Ordering::Relaxed) != now {
                            ctx.request_repaint();
                        }
                    });
                    let _ = tell.send(News::Fetched(fetched));
                    ctx.request_repaint();
                });
            }
            Press::Restart => {
                let Stage::Ready(ready) = &self.updates.stage else { return };
                report::note(&format!("closing to become {}", ready.version));
                match ready.install() {
                    Ok(()) => {
                        // A film on its way goes on by itself in the new version.
                        self.evening_ui.quit = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(words) => {
                        report::note(&format!("update: {words}"));
                        self.updates.stage = Stage::Trouble(words, None);
                    }
                }
            }
        }
    }

    /// The library's card about a new version. Nothing when there is none.
    pub(crate) fn update_card(&mut self, ui: &mut Ui) {
        if self.updates.later {
            return;
        }
        let mut lines: Vec<String> = Vec::new();
        let mut far = None;
        let title = match &self.updates.stage {
            Stage::Found(update) => {
                lines.extend(update.notes.iter().take(3).cloned());
                format!("Lamma {} is here", update.version)
            }
            Stage::Fetching(update, part) => {
                far = Some((part.load(Ordering::Relaxed) as f32 / 1000.0, update.size));
                format!("Getting Lamma {}", update.version)
            }
            Stage::Ready(ready) => {
                lines.push("It closes, changes over and opens again by itself. Your library and friends stay.".into());
                format!("Lamma {} is ready", ready.version)
            }
            // Trouble with a check nobody asked for is not worth a card.
            Stage::Trouble(words, Some(_)) => {
                lines.push(words.clone());
                "The update didn't work".to_string()
            }
            _ => return,
        };
        let mut press = None;
        // Quieter than "Start a room" under it, which stays the page's one warm card.
        let frame = common::card().inner_margin(egui::Margin::symmetric(24, 18));
        let shown = frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                let (mark, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                self.logo.paint(ui.ctx(), ui.painter(), mark);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    press = self.update_buttons(ui, true);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            common::label(ui, title, theme::semibold(text::TITLE), color::WOOL);
                            for line in &lines {
                                ui.add(egui::Label::new(egui::RichText::new(line).font(theme::body(text::BODY)).color(color::TEXT_2)).wrap());
                            }
                            if let Some((part, size)) = far {
                                ui.add_space(4.0);
                                progress(ui, part, size);
                            }
                        });
                    });
                });
            });
        });
        shown.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "New version"));
        ui.add_space(22.0);
        if let Some(press) = press {
            self.press_update(&ui.ctx().clone(), press);
        }
    }

    /// The buttons that fit where the update is now, from right to left.
    fn update_buttons(&mut self, ui: &mut Ui, card: bool) -> Option<Press> {
        let mut press = None;
        match &self.updates.stage {
            Stage::Found(update) => {
                if common::button(ui, "Update", None, Look::Wool, true).on_hover_text(format!("{}, then Lamma opens again", megabytes(update.size))).clicked() {
                    press = Some(Press::Fetch(update.clone()));
                }
            }
            Stage::Ready(_) => {
                // From Settings, over a film: the room comes first.
                let free = !self.in_room();
                let button = common::button(ui, "Restart now", None, Look::Wool, free);
                if button.on_hover_text(if free { "Takes a few seconds" } else { "Leave the room first" }).clicked() && free {
                    press = Some(Press::Restart);
                }
            }
            Stage::Trouble(_, Some(update)) => {
                if common::button(ui, "Try again", None, Look::Wool, true).clicked() {
                    press = Some(Press::Fetch(update.clone()));
                }
                if common::button(ui, "Get it from the website", None, Look::Plain, true).clicked() {
                    press = Some(Press::Website);
                }
            }
            Stage::Fetching(..) | Stage::Looking => return None,
            Stage::Quiet | Stage::Trouble(_, None) => {
                if common::button(ui, "Check now", None, Look::Plain, true).clicked() {
                    press = Some(Press::Look);
                }
            }
        }
        if card && common::button(ui, "Later", None, Look::Plain, true).clicked() {
            press = Some(Press::Later);
        }
        press
    }

    pub(crate) fn settings_updates(&mut self, ui: &mut Ui) {
        let note = match &self.updates.stage {
            Stage::Quiet if self.updates.up_to_date => "You have the newest version.".to_string(),
            Stage::Quiet => "This is the version you have.".into(),
            Stage::Looking => "Looking for a new version…".into(),
            Stage::Found(update) => {
                let news = update.notes.iter().map(|n| format!("\n·  {n}")).collect::<String>();
                format!("Lamma {} is here ({}).{news}", update.version, megabytes(update.size))
            }
            Stage::Fetching(update, _) => format!("Getting Lamma {}. You can go on using it.", update.version),
            Stage::Ready(ready) if self.in_room() => format!("Lamma {} is ready. Restart when you're out of the room.", ready.version),
            Stage::Ready(ready) => format!("Lamma {} is ready. It closes, changes over and opens again by itself.", ready.version),
            Stage::Trouble(words, _) => words.clone(),
        };
        let mut press = None;
        common::setting_row(ui, &format!("Lamma {VERSION}"), &note, false, |ui| {
            if let Stage::Fetching(update, part) = &self.updates.stage {
                let (part, size) = (part.load(Ordering::Relaxed) as f32 / 1000.0, update.size);
                ui.allocate_ui_with_layout(vec2(280.0, 24.0), Layout::left_to_right(Align::Center), |ui| progress(ui, part, size));
            } else {
                press = self.update_buttons(ui, false);
            }
        });
        common::setting_row(ui, "Tell me about new versions", "Lamma asks its website a few times a day. Nothing is installed until you press Update.", true, |ui| {
            if common::toggle(ui, self.prefs.look_for_updates, "Tell me about new versions") {
                self.prefs.look_for_updates = !self.prefs.look_for_updates;
                self.save_prefs();
            }
        });
        if let Some(press) = press {
            self.press_update(&ui.ctx().clone(), press);
        }
    }
}

/// A thin amber bar with how much has arrived.
fn progress(ui: &mut Ui, part: f32, size: u64) {
    let words = format!("{} of {}", (part as f64 * size as f64 / 1_048_576.0) as u64, megabytes(size));
    let words = ui.painter().layout_no_wrap(words, theme::mono(text::SMALL), color::TEXT_2);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().min(460.0), 20.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, format!("{} percent", (part * 100.0) as u32)));
    // Room for "100 of 100 MB", so the bar doesn't shrink as the number grows.
    let bar = Rect::from_min_max(pos2(rect.left(), rect.center().y - 3.0), pos2(rect.right() - 104.0, rect.center().y + 3.0));
    ui.painter().rect_filled(bar, CornerRadius::same(3), color::WHITE_16);
    let filled = Rect::from_min_size(bar.min, vec2((bar.width() * part).max(6.0), bar.height()));
    ui.painter().rect_filled(filled, CornerRadius::same(3), color::AMBER);
    ui.painter().galley(pos2(rect.right() - words.size().x, rect.center().y - words.size().y / 2.0), words, color::TEXT_2);
}

/// `lamma --update-now`: look, fetch and install without a window, for the build's own test.
/// Only with LAMMA_UPDATES, so it can't be used to change a friend's Lamma.
pub(crate) fn update_now() -> Option<i32> {
    if !std::env::args().any(|a| a == "--update-now") || std::env::var_os("LAMMA_UPDATES").is_none() {
        return None;
    }
    let say = |words: &str| {
        println!("{words}");
        if let Some(log) = std::env::var_os("LAMMA_CHECK_LOG") {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(log).and_then(|mut f| writeln!(f, "{words}"));
        }
    };
    say(&format!("this is {VERSION}"));
    let done = updates::look(VERSION).and_then(|found| found.ok_or_else(|| "nothing newer".to_string())).and_then(|update| {
        say(&format!("found {} ({}): {}", update.version, update.kind, update.notes.join(" / ")));
        updates::fetch(&update, |_| {})
    });
    match done.and_then(|ready| ready.install()) {
        Ok(()) => say("handed over"),
        Err(words) => {
            say(&format!("failed: {words}"));
            return Some(1);
        }
    }
    Some(0)
}
