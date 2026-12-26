//! New versions of Lamma: a card on Home when there is one, and Settings → Updates.
//!
//! As on the desktop (`src/ui_updates.rs`): nothing about it shows in a room, and nothing is
//! fetched before "Update" is pressed. The one difference is the end: Lamma hands the checked file
//! to Android's own installer, which asks the person and refuses a file not signed with our key.

use crate::app::{App, Ask};
use egui::{Context, Painter, Rect, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use lamma_core::updates::{self, Update};
use lamma_design::mobile::tokens::{BUTTON_H_2, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color, tokens::radius};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// One number for every Lamma: the one in the main Cargo.toml.
pub fn version() -> &'static str {
    include_str!("../../../Cargo.toml").lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).expect("a version in Cargo.toml")
}

pub enum Stage {
    /// Nothing new, as far as we know.
    Quiet,
    Looking,
    Found(Update),
    /// How far the download is, in thousandths.
    Fetching(Update, Arc<AtomicU32>),
    /// Fetched and checked: its version, and the file.
    Ready(String, PathBuf),
    /// What went wrong, and the update it was about.
    Trouble(String, Option<Update>),
}

enum News {
    Looked(Result<Option<Update>, String>),
    Fetched(Result<(String, PathBuf), String>),
}

pub struct Updates {
    pub stage: Stage,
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

#[derive(Clone)]
pub enum Press {
    Look,
    Fetch(Update),
    Install,
    Later,
    Website,
}

pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1024 * 1024))
}

/// How much has arrived, as words and as a share.
fn arrived(update: &Update, far: &AtomicU32) -> (String, f32) {
    let part = far.load(Ordering::Relaxed) as f32 / 1000.0;
    (format!("{} of {}", (f64::from(part) * update.size as f64 / 1_048_576.0) as u64, megabytes(update.size)), part)
}

fn bar(p: &Painter, rect: Rect, part: f32) {
    p.rect_filled(rect, 3, color::WHITE_16);
    p.rect_filled(rect.with_max_x(rect.left() + (rect.width() * part).max(6.0)), 3, color::AMBER);
}

impl App {
    /// Called once, at the start: say so when this is a newer Lamma than the last one opened here.
    pub fn welcome_after_update(&mut self) {
        let last = std::mem::replace(&mut self.session.prefs.last_version, version().into());
        if last == version() {
            return;
        }
        if !last.is_empty() && updates::is_newer(version(), &last) {
            self.session.toasts.success(format!("Lamma is now {}", version()));
            std::thread::spawn(updates::tidy);
        }
        self.session.save_prefs();
    }

    /// Hear back from the threads, and ask the website now and then.
    pub fn mind_updates(&mut self, ctx: &Context) {
        match self.updates.news.as_ref().map(|n| n.try_recv()) {
            Some(Ok(News::Looked(answer))) => {
                self.updates.news = None;
                let asked = std::mem::take(&mut self.updates.asked);
                self.updates.up_to_date = asked && answer == Ok(None);
                self.updates.stage = match answer {
                    Ok(Some(update)) => Stage::Found(update),
                    Err(words) if asked => Stage::Trouble(words, None),
                    _ => Stage::Quiet,
                };
            }
            Some(Ok(News::Fetched(answer))) => {
                self.updates.news = None;
                match (answer, std::mem::replace(&mut self.updates.stage, Stage::Quiet)) {
                    (Ok((version, file)), _) => {
                        self.updates.stage = Stage::Ready(version, file);
                        // In a room the card waits until it is over.
                        if !self.in_or_entering() && self.session.calling_from.is_none() {
                            self.press_update(ctx, Press::Install);
                        }
                    }
                    (Err(words), Stage::Fetching(update, _)) => self.updates.stage = Stage::Trouble(words, Some(update)),
                    (Err(words), _) => self.updates.stage = Stage::Trouble(words, None),
                }
            }
            Some(Err(TryRecvError::Disconnected)) => (self.updates.news, self.updates.stage) = (None, Stage::Quiet),
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        // Tests on a computer don't ask.
        let may = cfg!(target_os = "android") && self.session.prefs.look_for_updates && self.updates.news.is_none();
        if may && matches!(self.updates.stage, Stage::Quiet) {
            match self.updates.next.checked_duration_since(Instant::now()) {
                Some(wait) if !wait.is_zero() => ctx.request_repaint_after(wait),
                _ => self.look_for_update(ctx, false),
            }
        }
    }

    fn look_for_update(&mut self, ctx: &Context, asked: bool) {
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
            let _ = tell.send(News::Looked(updates::look(version())));
            ctx.request_repaint();
        });
    }

    pub fn press_update(&mut self, ctx: &Context, press: Press) {
        match press {
            Press::Look => self.look_for_update(ctx, true),
            Press::Later => self.updates.later = true,
            Press::Website => self.asks.push(Ask::Open(updates::download_page())),
            Press::Install => {
                if let Stage::Ready(_, file) = &self.updates.stage {
                    self.asks.push(Ask::Install(file.clone()));
                }
            }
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
                    let _ = tell.send(News::Fetched(fetched.map(|r| (r.version.clone(), r.file().to_path_buf()))));
                    ctx.request_repaint();
                });
            }
        }
    }

    /// Home's card about a new version, with its top at `at`. Answers how much room it took:
    /// none when there is nothing new.
    pub fn update_card(&mut self, ui: &mut Ui, at: Rect) -> f32 {
        if self.updates.later {
            return 0.0;
        }
        let mut far = None;
        let mut buttons: Vec<(String, Press)> = Vec::new();
        let (title, lines) = match &self.updates.stage {
            Stage::Found(update) => {
                buttons.push((format!("Update · {}", megabytes(update.size)), Press::Fetch(update.clone())));
                (format!("Lamma {} is here", update.version), update.notes.iter().take(3).cloned().collect())
            }
            Stage::Fetching(update, part) => {
                let (words, part) = arrived(update, part);
                far = Some(part);
                (format!("Getting Lamma {}", update.version), vec![words])
            }
            Stage::Ready(version, _) => {
                buttons.push(("Install".into(), Press::Install));
                (format!("Lamma {version} is ready"), vec!["Android asks you once more, then changes it over. Your library and friends stay.".into()])
            }
            // Trouble with a check nobody asked for is not worth a card.
            Stage::Trouble(words, Some(update)) => {
                buttons.push(("Try again".into(), Press::Fetch(update.clone())));
                buttons.push(("Website".into(), Press::Website));
                ("The update didn't work".to_string(), vec![words.clone()])
            }
            _ => return 0.0,
        };

        // Quieter than "Start a room" under it, which stays the page's one warm card.
        let p = ui.painter().clone();
        let ground = p.add(egui::Shape::Noop);
        let inside = at.shrink2(vec2(17.0, 0.0));
        self.logo.paint(ui.ctx(), &p, Rect::from_min_size(inside.min + vec2(0.0, 17.0), Vec2::splat(40.0)));
        let (x, width) = (inside.left() + 54.0, inside.width() - 54.0);
        let mut y = widgets::heading(&p, pos2(x, inside.top() + 18.0), &title, text::TITLE, color::WOOL).bottom() + 6.0;
        for line in &lines {
            let words = p.layout(line.clone(), theme::body(text::SMALL), color::TEXT_2, width);
            p.galley(pos2(x, y), words.clone(), color::TEXT_2);
            y += words.size().y + 4.0;
        }
        if let Some(part) = far {
            bar(&p, Rect::from_min_size(pos2(x, y + 6.0), vec2(width, 6.0)), part);
            y += 12.0;
        }
        let mut press = None;
        if !buttons.is_empty() {
            // Clear of the picture's foot when there are few words.
            y = y.max(inside.top() + 62.0) + 8.0;
            let row = Rect::from_min_size(pos2(inside.left(), y), vec2(inside.width(), BUTTON_H_2));
            let later = 76.0;
            let each = (row.width() - later - 8.0 * buttons.len() as f32) / buttons.len() as f32;
            let mut own = ui.new_child(UiBuilder::new().id_salt("update").max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            own.spacing_mut().item_spacing.x = 8.0;
            for (label, does) in buttons {
                if widgets::button(&mut own, &label, None, Kind::Secondary, Some(each), true).clicked() {
                    press = Some(does);
                }
            }
            let rect = Rect::from_min_max(pos2(row.right() - later, row.top()), row.max);
            let resp = own.interact(rect, own.id().with("later"), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Later"));
            let tone = if resp.is_pointer_button_down_on() { color::TEXT_3 } else { color::TEXT_2 };
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "Later", theme::medium(text::SMALL + 1.0), tone);
            theme::focus_ring(&p, rect, radius::PILL, &resp);
            if resp.clicked() {
                press = Some(Press::Later);
            }
            y = row.bottom();
        }
        let card = at.with_max_y(y + 15.0);
        p.set(ground, egui::epaint::RectShape::new(card, radius::PANEL, color::NIGHT_2, Stroke::new(1.0_f32, crate::home::CARD_EDGE), StrokeKind::Inside));
        if let Some(press) = press {
            self.press_update(&ui.ctx().clone(), press);
        }
        card.height() + 12.0
    }

    /// Settings → Updates: what stands under "Lamma 0.2.0", and its button if it has one.
    pub fn update_note(&self) -> (String, Option<(&'static str, Press)>) {
        match &self.updates.stage {
            Stage::Quiet => (if self.updates.up_to_date { "You have the newest version." } else { "This is the version you have." }.into(), Some(("Check now", Press::Look))),
            Stage::Looking => ("Looking for a new version…".into(), None),
            Stage::Found(update) => {
                let news = update.notes.iter().map(|n| format!("\n·  {n}")).collect::<String>();
                (format!("Lamma {} is here ({}).{news}", update.version, megabytes(update.size)), Some(("Update", Press::Fetch(update.clone()))))
            }
            Stage::Fetching(update, far) => (format!("Getting Lamma {}: {}. You can go on using it.", update.version, arrived(update, far).0), None),
            Stage::Ready(version, _) => (format!("Lamma {version} is ready. Android asks you once more, then changes it over."), Some(("Install", Press::Install))),
            Stage::Trouble(words, Some(update)) => (words.clone(), Some(("Try again", Press::Fetch(update.clone())))),
            Stage::Trouble(words, None) => (words.clone(), Some(("Check now", Press::Look))),
        }
    }

    /// The bar beside it while the download runs.
    pub fn update_bar(&self, p: &Painter, rect: Rect) {
        if let Stage::Fetching(update, far) = &self.updates.stage {
            bar(p, rect, arrived(update, far).1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamma_core::session::Link;

    #[test]
    fn the_version_is_the_main_ones() {
        assert!(!updates::is_newer("0.2.0", version()) && version().split('.').count() == 3, "{}", version());
    }

    /// A download that ends during a film waits for the room to be over.
    #[test]
    fn the_installer_never_opens_in_a_room() {
        let folder = std::env::temp_dir().join(format!("lamma-updates-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let ctx = Context::default();
        let mut app = App::new(&ctx, Err("no player here".into()), folder.clone());
        let mut arrives = |link: Link| {
            let (tell, news) = channel();
            tell.send(News::Fetched(Ok(("9.0.0".into(), folder.join("new.apk"))))).unwrap();
            app.updates.news = Some(news);
            app.session.link = link;
            app.asks.clear();
            app.mind_updates(&ctx);
            assert!(matches!(app.updates.stage, Stage::Ready(..)));
            app.asks.iter().any(|a| matches!(a, Ask::Install(_)))
        };
        assert!(!arrives(Link::InRoom { invite: "ab".into() }));
        assert!(!arrives(Link::Connecting));
        assert!(arrives(Link::Solo));
        std::fs::remove_dir_all(folder).ok();
    }
}
