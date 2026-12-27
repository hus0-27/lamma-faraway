//! A small file for the room (subtitles, scenes to skip) that another app sent to Lamma.
//! One picked inside Lamma was asked for and goes to the room at once; one that arrives
//! from outside waits on a sheet, and nothing of it leaves the phone before a yes.

use crate::app::App;
use crate::home::broken;
use crate::room::{Over, top};
use egui::{Align2, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use lamma_core::{media, subs};
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color, tokens::radius};

/// The two kinds of small file a room shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Small {
    Subtitles,
    Skips,
}

impl Small {
    /// Android's picker and other apps hand over every kind of file: the ending says which this is.
    pub fn of(path: &str) -> Option<Self> {
        let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
        if matches!(ending.as_str(), "mcf" | "skp") {
            Some(Small::Skips)
        } else {
            subs::is_subtitle(path).then_some(Small::Subtitles)
        }
    }
}

/// The file the sheet asks about.
pub struct Offer {
    path: String,
    name: String,
    size: u64,
    kind: Small,
    /// Still waiting for its answer. The rest stays for the sheet while it slides away.
    waiting: bool,
}

impl App {
    /// A file picked in Lamma's own picker, copied to where we can read it. Empty: it couldn't be.
    pub fn picked(&mut self, path: &str) {
        if let Some(kind) = self.small(path) {
            self.share_small(path, kind);
        }
    }

    /// A file another app sent, copied to where we can read it. The room gets it only after a yes.
    pub fn offered(&mut self, path: &str) {
        self.put_away_offer();
        let Some(kind) = self.small(path) else {
            forget(path);
            return;
        };
        self.typing.close(&mut self.asks);
        self.join.open = false;
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        self.offer = Some(Offer { path: path.to_string(), name, size, kind, waiting: true });
        self.open_over(Over::Share);
    }

    /// Which kind of file this is, or a word about why it is none.
    fn small(&mut self, path: &str) -> Option<Small> {
        let kind = Small::of(path);
        if path.is_empty() {
            self.session.toasts.info("That file couldn't be opened");
        } else if kind.is_none() {
            self.session.toasts.info("That isn't a subtitle or a skip file");
        }
        kind.filter(|_| !path.is_empty())
    }

    fn share_small(&mut self, path: &str, kind: Small) {
        match kind {
            Small::Skips => self.session.share_skips(path),
            Small::Subtitles => self.session.share_subtitle(path),
        }
    }

    /// The answer on the sheet.
    pub fn answer_offer(&mut self, yes: bool) {
        let waiting = self.offer.as_mut().filter(|o| o.waiting).map(|o| (o.path.clone(), o.kind));
        if let (true, Some((path, kind))) = (yes, waiting) {
            self.offer.as_mut().unwrap().waiting = false;
            self.share_small(&path, kind);
        }
        self.put_away_offer();
        if self.overs.open == Some(Over::Share) {
            self.overs.open = None;
        }
    }

    /// The sheet went without a yes (a no, the back button, a swipe, another sheet): the file
    /// is not shared, and its copy is not kept.
    pub fn put_away_offer(&mut self) {
        if let Some(offer) = self.offer.as_mut().filter(|o| o.waiting) {
            offer.waiting = false;
            forget(&offer.path);
        }
    }

    pub fn share_inside(&mut self, ui: &mut Ui) {
        let note = if self.session.in_room() { "From another app, for everyone in the room" } else { "From another app, for your next room" };
        let row = top(ui, "Share this with the room?", note);
        let Some(offer) = &self.offer else {
            ui.allocate_rect(Rect::from_min_size(row.min, vec2(row.width(), 1.0)), Sense::hover());
            return;
        };
        let p = ui.painter().clone();
        let card = Rect::from_min_size(row.min, vec2(row.width(), 72.0));
        p.rect_filled(card, radius::L, color::SMOKE.gamma_multiply(0.7));
        let icon = if offer.kind == Small::Skips { Icon::SkipIntro } else { Icon::Subtitles };
        icons::paint(&p, Rect::from_center_size(pos2(card.left() + 28.0, card.center().y), Vec2::splat(22.0)), icon, color::AMBER);
        let x = card.left() + 56.0;
        let name = broken(&p, &offer.name, &theme::medium(text::SMALL), card.right() - 16.0 - x, 1).join("");
        p.text(pos2(x, card.center().y - 10.0), Align2::LEFT_CENTER, name, theme::medium(text::SMALL), color::WOOL);
        let kind = if offer.kind == Small::Skips { "Scenes to skip" } else { "Subtitles" };
        // These files are small: a size in MB would say "0 MB".
        let size = if offer.size < 1_000_000 { format!("{} KB", (offer.size / 1000).max(1)) } else { media::size_text(offer.size) };
        p.text(pos2(x, card.center().y + 11.0), Align2::LEFT_CENTER, format!("{kind} · {size}"), theme::body(13.0), color::TEXT_3);
        // The amber button is the taller one, so the two stand one under the other.
        let yes = Rect::from_min_size(pos2(card.left(), card.bottom() + 16.0), vec2(card.width(), BUTTON_H));
        let mut at = ui.new_child(UiBuilder::new().id_salt("share").max_rect(yes));
        if widgets::button(&mut at, "Share", None, Kind::Primary, None, true).clicked() {
            self.answer_offer(true);
        }
        let row = Rect::from_min_size(yes.left_bottom() + vec2(0.0, 10.0), vec2(card.width(), BUTTON_H_2));
        let mut at = ui.new_child(UiBuilder::new().id_salt("not now").max_rect(row));
        if widgets::button(&mut at, "Not now", None, Kind::Secondary, None, true).clicked() {
            self.answer_offer(false);
        }
        ui.allocate_rect(row, Sense::hover());
    }
}

/// The copy of a file that was not shared goes, and the folder made for it if that is now empty.
fn forget(path: &str) {
    if path.is_empty() {
        return;
    }
    let _ = std::fs::remove_file(path);
    if let Some(folder) = std::path::Path::new(path).parent() {
        let _ = std::fs::remove_dir(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;
    use std::path::PathBuf;

    const LINES: &str = "1\n00:00:01,000 --> 00:00:02,000\nHi\n";

    fn app(tag: &str) -> (App, PathBuf) {
        let folder = std::env::temp_dir().join(format!("lamma-offer-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        (App::new(&Context::default(), Err("no player here".into()), folder.clone()), folder)
    }

    /// As Android's side does it: each file another app sends gets a folder of its own.
    fn sent(folder: &std::path::Path, turn: u32, name: &str, content: &str) -> String {
        let place = folder.join("offered").join(turn.to_string());
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join(name), content).unwrap();
        place.join(name).to_string_lossy().into_owned()
    }

    #[test]
    fn a_file_another_app_sends_waits_for_a_yes() {
        let (mut app, folder) = app("yes");
        let file = sent(&folder, 1, "Film.srt", LINES);
        app.offered(&file);
        assert!(app.session.subtitle.is_none(), "it was shared before anyone said yes");
        assert!(app.overs.open == Some(Over::Share), "nothing asks about it");
        app.answer_offer(true);
        assert_eq!(app.session.subtitle.as_ref().map(|s| s.name.as_str()), Some("Film.srt"));
        assert!(app.overs.open.is_none());
        assert!(std::path::Path::new(&file).exists(), "the player still reads it from there");
        // A second yes for the same file does nothing more.
        app.session.subtitle = None;
        app.answer_offer(true);
        assert!(app.session.subtitle.is_none());

        let skips = sent(&folder, 2, "Film.mcf", "WEBVTT MovieContentFilter 1.1.0\n\n00:10:00.000 --> 00:10:20.000\nviolence=high\n");
        app.offered(&skips);
        assert!(app.session.skips.is_none() && app.overs.open == Some(Over::Share));
        app.answer_offer(true);
        assert!(app.session.skips.is_some());
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_nobody_said_yes_to_is_neither_shared_nor_kept() {
        let (mut app, folder) = app("no");
        // A no on the sheet.
        let file = sent(&folder, 1, "Film.srt", LINES);
        app.offered(&file);
        app.answer_offer(false);
        assert!(app.session.subtitle.is_none() && app.overs.open.is_none());
        assert!(!std::path::Path::new(&file).exists() && !folder.join("offered").join("1").exists(), "its copy stayed");
        // The sheet put away some other way: the back button, a swipe, another sheet over it.
        let file = sent(&folder, 2, "Film.srt", LINES);
        app.offered(&file);
        app.close_over();
        app.put_away_offer();
        app.answer_offer(true);
        assert!(app.session.subtitle.is_none(), "a yes after the sheet was gone still shared it");
        assert!(!std::path::Path::new(&file).exists());
        // A newer file takes the place of one still waiting.
        let (first, second) = (sent(&folder, 3, "One.srt", LINES), sent(&folder, 4, "Two.srt", LINES));
        app.offered(&first);
        app.offered(&second);
        assert!(!std::path::Path::new(&first).exists() && std::path::Path::new(&second).exists());
        app.answer_offer(true);
        assert_eq!(app.session.subtitle.as_ref().map(|s| s.name.as_str()), Some("Two.srt"));
        // Some other kind of file, or one that could not be read: no sheet, and no copy.
        app.session.subtitle = None;
        let other = sent(&folder, 5, "notes.txt", "hello");
        app.offered(&other);
        app.offered("");
        assert!(app.overs.open.is_none() && app.session.subtitle.is_none() && !std::path::Path::new(&other).exists());
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_picked_in_lamma_is_shared_as_before() {
        let (mut app, folder) = app("picked");
        std::fs::create_dir_all(folder.join("files")).unwrap();
        let file = folder.join("files").join("Film.srt");
        std::fs::write(&file, LINES).unwrap();
        app.picked(&file.to_string_lossy());
        assert_eq!(app.session.subtitle.as_ref().map(|s| s.name.as_str()), Some("Film.srt"));
        assert!(app.overs.open.is_none() && app.offer.is_none());
        // What the picker hands over that is neither kind stays where it is, as before.
        let other = folder.join("files").join("notes.txt");
        std::fs::write(&other, "hello").unwrap();
        app.picked(&other.to_string_lossy());
        assert!(other.exists());
        std::fs::remove_dir_all(&folder).ok();
    }
}
