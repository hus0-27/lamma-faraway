//! The join sheet: a code in, a name on it, and into the room.

use crate::app::{App, Ask};
use crate::field::Writing;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Context, Rect, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2};
use lamma_core::net::{self, Cmd};
use lamma_core::session::Link;
use lamma_design::icons::{self, Icon};
use lamma_design::mobile::sheet::{Floor, Sheet, SheetEvent};
use lamma_design::mobile::tokens::text;
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{bidi, theme, tokens::color, tokens::radius};

/// What comes before the code in an invite link, on the website and in `lamma://join/` alike.
const LINK: &str = "/join/";

/// Whether a text that is about to be copied holds an invite link. The link is the room's
/// key, so Android is asked to keep it out of its preview of what was copied.
pub fn holds_invite(text: &str) -> bool {
    text.contains(LINK)
}

pub struct Join {
    pub open: bool,
    sheet: Sheet,
    /// As pasted or typed; once it holds a room's code, just that.
    words: String,
    /// The name being typed, while it is.
    name: Option<String>,
    /// Waiting for the clipboard, and whether there turned out to be nothing on it.
    pasting: bool,
    empty_paste: bool,
}

impl Default for Join {
    fn default() -> Self {
        Self { open: false, sheet: Sheet::new("join"), words: String::new(), name: None, pasting: false, empty_paste: false }
    }
}

/// The room's code inside what someone pasted: on its own, broken over lines, in an invite
/// link, or in the middle of a message. The core checks it, so a half-copied code is `None`.
pub fn code_in(words: &str) -> Option<String> {
    // After the code, a link from the website says who invites, to which film.
    let after = words.find(LINK).map_or(words, |at| words[at + LINK.len()..].split(['?', '#', '/']).next().unwrap_or_default());
    // One word at a time first: a word after the code, glued to it, would pass for part of it.
    after.split_whitespace().chain(std::iter::once(after)).find_map(|part| {
        let code: String = part.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        // 33 bytes are a room with nobody to find it by: that is not an invite.
        (code.len() > 53 && net::rejoin_code(&code, &[]).is_some_and(|again| again.len() > 53)).then_some(code)
    })
}

/// A code is far longer than the box, so it shows its two ends.
pub fn short(code: &str) -> String {
    let code = code.to_ascii_uppercase();
    if code.len() <= 12 || !code.is_ascii() { code } else { format!("{}…{}", &code[..4], &code[code.len() - 4..]) }
}

impl Join {
    /// Open the sheet, filled in if there is something to fill in.
    fn open_with(&mut self, words: &str) {
        self.open = true;
        self.name = None;
        self.empty_paste = false;
        self.words = code_in(words).unwrap_or_else(|| words.trim().to_string());
    }

    pub fn pasted(&mut self, words: &str) {
        if std::mem::take(&mut self.pasting) {
            self.empty_paste = words.trim().is_empty();
            if self.empty_paste {
                return;
            }
            self.words = code_in(words).unwrap_or_else(|| words.trim().to_string());
        }
    }
}

impl App {
    /// A friend's invite link was tapped somewhere on the phone. It only fills the sheet in:
    /// going into the room stays this person's own tap.
    pub fn invited(&mut self, link: &str) {
        if self.session.in_room() || matches!(self.session.link, Link::Connecting) {
            self.session.toasts.info("You're in a room. Leave it first to join another.");
            return;
        }
        self.typing.close(&mut self.asks);
        self.open_join(link);
    }

    pub fn open_join(&mut self, words: &str) {
        // What went wrong last time says nothing about this time.
        self.session.net_error = None;
        // The room comes next, so it must not open behind the You page.
        if self.me.open {
            self.close_me();
        }
        // Already open: the picture behind it stays as it is.
        self.veil_wanted = !self.join.open;
        self.join.open_with(words);
    }

    /// Put the sheet away; a try still going on is called off, as on the desktop.
    pub fn close_join(&mut self) {
        self.join.open = false;
        self.typing.close(&mut self.asks);
        self.keep_name();
        if matches!(self.session.link, Link::Connecting) {
            self.session.ignore_join = true;
            self.session.creating = false;
            self.session.net.send(Cmd::Leave);
            self.session.link = Link::Solo;
        }
    }

    fn keep_name(&mut self) {
        let Some(name) = self.join.name.take() else { return };
        self.rename(&name);
    }

    fn named(&self) -> bool {
        !self.session.prefs.name.is_empty()
    }

    pub fn join_sheet(&mut self, ctx: &Context, floor: &Floor, open: bool) {
        // In: the room's own screen takes over.
        if self.session.in_room() && self.join.open {
            self.join.open = false;
            self.join.words.clear();
            self.typing.close(&mut self.asks);
        }
        if self.join.open && self.session.net_error.is_some() {
            // The sheet says it itself.
            self.session.toasts.resolve("net");
        }
        let motion = self.motion;
        let mut sheet = std::mem::replace(&mut self.join.sheet, Sheet::new("join"));
        let event = sheet.show(ctx, floor, open && self.join.open, &motion, |ui| self.join_inside(ui));
        self.join.sheet = sheet;
        if event == SheetEvent::Dismissed {
            self.close_join();
        }
    }

    fn join_inside(&mut self, ui: &mut Ui) {
        let page = ui.max_rect();
        let (left, right, top) = (page.left(), page.right(), page.top());
        let p = ui.painter().clone();
        let joining = matches!(self.session.link, Link::Connecting);

        widgets::heading(&p, pos2(left, top + 35.0), "Join a room", text::HEADLINE, color::WOOL);
        // Sideways there is no room for the explanation; the rest moves up.
        let top = if ui.ctx().screen_rect().height() < 480.0 {
            top - 54.0
        } else {
            let mut job = LayoutJob::default();
            job.wrap.max_width = right - left;
            job.append("Paste the code a friend sent you. Invite links open this sheet already filled in.", 0.0, TextFormat { font_id: theme::body(text::SMALL), color: color::TEXT_3, line_height: Some(21.0), ..Default::default() });
            p.galley(pos2(left, top + 67.5), p.layout_job(job), color::TEXT_3);
            top
        };

        // --- The code ---
        let field = Rect::from_min_max(pos2(left, top + 127.0), pos2(right, top + 191.0));
        p.rect_filled(field, radius::L, color::NIGHT);
        p.rect_stroke(field, radius::L, Stroke::new(2.0_f32, color::AMBER), StrokeKind::Inside);
        let paste = Rect::from_min_max(pos2(right - 96.0, field.center().y - 20.0), pos2(right - 10.0, field.center().y + 20.0));
        let inner = Rect::from_min_max(pos2(left + 20.0, field.top()), pos2(paste.left() - 10.0, field.bottom()));
        let hit = Rect::from_min_max(field.min, pos2(paste.left() - 4.0, field.bottom()));
        let mut go = false;
        if joining {
            // Nothing to change while the room is being found.
        } else {
            let before = self.join.words.clone();
            let (sent, open) = self.typing.words(ui, &mut self.asks, hit, inner, "code", &mut self.join.words, "Room code", Writing::Code);
            if before != self.join.words || open {
                self.session.net_error = None;
                self.join.empty_paste = false;
            }
            if !open {
                if let Some(code) = code_in(&self.join.words) {
                    self.join.words = code;
                }
            }
            go = sent;
            if open {
                // Android draws the letters.
            } else if self.join.words.is_empty() {
                p.text(inner.left_center(), Align2::LEFT_CENTER, "Room code", theme::mono_medium(text::HEADLINE), color::TEXT_3);
            }
            if widgets::pill(ui, paste, "Paste", Some(Icon::Paste)).clicked() {
                self.typing.close(&mut self.asks);
                self.join.pasting = true;
                self.session.net_error = None;
                self.asks.push(Ask::Paste);
            }
        }
        let typing = self.typing.is_open();
        if !self.join.words.is_empty() && (!typing || self.join.name.is_some()) {
            let mut job = LayoutJob::default();
            job.append(&bidi::visual(&short(&self.join.words)), 0.0, TextFormat { font_id: theme::mono_medium(22.0), color: color::WOOL, extra_letter_spacing: 0.88, ..Default::default() });
            let words = p.layout_job(job);
            p.with_clip_rect(inner.intersect(ui.clip_rect())).galley(pos2(inner.left(), field.center().y - words.size().y / 2.0), words, color::WOOL);
        }

        let card = Rect::from_min_max(pos2(left, top + 238.0), pos2(right, top + 310.0));
        // --- What we know about it ---
        let good = code_in(&self.join.words).is_some();
        let (icon, words, tone) = if joining {
            (None, "Looking for the room…".to_string(), color::TEXT_2)
        } else if let Some(error) = &self.session.net_error {
            (None, error.clone(), color::BAD)
        } else if self.join.empty_paste {
            (None, "Nothing is copied yet. Copy the code first.".to_string(), color::WARN)
        } else if good {
            (Some(Icon::Check), "That's a room code".to_string(), color::TEAL)
        } else if !self.join.words.is_empty() && !typing {
            (None, "That's not a whole room code. Copy it again?".to_string(), color::BAD)
        } else {
            (None, String::new(), color::TEXT_3)
        };
        let middle = top + 210.5;
        let x = if let Some(icon) = icon {
            icons::paint(&p, Rect::from_center_size(pos2(left + 8.5, middle), Vec2::splat(17.0)), icon, tone);
            left + 24.5
        } else {
            left
        };
        let words = p.layout(words, theme::body(13.0), tone, right - x);
        // Two lines just fit between the field and the card.
        let y = (middle - words.size().y / 2.0).min(card.top() - 7.0 - words.size().y).max(field.bottom() + 5.0);
        p.galley(pos2(x, y), words, tone);

        // --- Who comes in ---
        p.rect_filled(card, radius::L, color::NIGHT_2.lerp_to_gamma(color::SMOKE, 0.64));
        let face = Rect::from_center_size(pos2(card.left() + 38.0, card.center().y), Vec2::splat(46.0));
        let me = self.session.my_identity();
        self.avatars.paint_identity(&p, face, &me);
        let change = Rect::from_min_max(pos2(card.right() - 90.0, card.center().y - 20.0), pos2(card.right() - 14.0, card.center().y + 20.0));
        let words = Rect::from_min_max(pos2(card.left() + 74.0, card.top()), pos2(change.left() - 10.0, card.bottom()));
        let clip = p.with_clip_rect(words.intersect(ui.clip_rect()));
        if let Some(mut name) = self.join.name.take() {
            let (sent, open) = self.typing.words(ui, &mut self.asks, words, words, "name", &mut name, "Your name", Writing::Name);
            self.join.name = Some(name);
            if sent || !open {
                self.keep_name();
            }
        } else {
            let (title, note) = if self.named() { (format!("You join as {}", self.session.name), me.describe()) } else { ("What's your name?".to_string(), "So friends know who came in".to_string()) };
            clip.text(pos2(words.left(), card.center().y - 8.0), Align2::LEFT_CENTER, bidi::visual(&title), theme::medium(15.0), color::WOOL);
            clip.text(pos2(words.left(), card.center().y + 10.0), Align2::LEFT_CENTER, note, theme::body(13.0), color::TEXT_3);
        }
        let label = if self.join.name.is_some() { "Done" } else { "Change" };
        if widgets::pill(ui, change, label, None).clicked() {
            if self.join.name.is_some() {
                self.typing.close(&mut self.asks);
                self.keep_name();
            } else {
                self.ask_name();
            }
        }

        // --- In ---
        let button = Rect::from_min_max(pos2(left, top + 330.0), pos2(right, top + 386.0));
        let mut row = ui.new_child(UiBuilder::new().max_rect(button));
        let label = if joining { "Joining…" } else { "Join room" };
        go |= widgets::button(&mut row, label, None, Kind::Primary, None, good && !joining).clicked();
        if go && good && !joining {
            if self.join.name.is_some() {
                self.typing.close(&mut self.asks);
                self.keep_name();
            }
            if self.named() {
                self.typing.close(&mut self.asks);
                self.session.join_code = code_in(&self.join.words).unwrap_or_default();
                self.session.join_room();
            } else {
                // Nobody should come in as a stranger.
                self.ask_name();
            }
        }
        ui.allocate_rect(Rect::from_min_max(page.min, pos2(right, button.bottom())), egui::Sense::hover());
    }

    fn ask_name(&mut self) {
        self.typing.close(&mut self.asks);
        self.join.name = Some(self.session.prefs.name.clone());
        self.typing.open("name");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room nobody is in, plus one friend known only by an id anyone may use in a test.
    fn code() -> String {
        let friend = format!("58{}", "66".repeat(31));
        net::rejoin_code(&"a".repeat(53), &[friend]).unwrap()
    }

    /// What "Copy invite" copies is marked private on the phone; other words would not be.
    #[test]
    fn a_copied_invite_is_told_apart_from_other_words() {
        let link = net::invite_link_with_poster(&code(), "Ana", Some("The Long Ridge"), 2, None);
        assert!(holds_invite(&link), "{link}");
        assert!(holds_invite(&format!("lamma://join/{}", code())));
        for words in ["", "Film at nine!", "https://relay.example.com", "The Long Ridge (2024)"] {
            assert!(!holds_invite(words), "{words}");
        }
    }

    #[test]
    fn a_code_is_found_however_it_was_copied() {
        let code = code();
        for words in [code.clone(), format!("  {code}\n"), code.to_uppercase(), format!("{}\n{}", &code[..40], &code[40..]), format!("Film at nine! {code} see you"), format!("{code} now"), format!("lamma://join/{code}"), format!("Tap this: lamma://join/{code} 👋"), net::invite_link(&code, "Sara & co", Some("The Long Ridge?"), 3), format!("Come! {} now", net::invite_link(&code, "", None, 0))] {
            assert_eq!(code_in(&words).as_deref(), Some(code.as_str()), "{words}");
        }
    }

    #[test]
    fn anything_else_is_not_a_code() {
        let code = code();
        for words in ["", "hello", "السلام عليكم", &code[..code.len() - 20], &"a".repeat(53), &"a".repeat(200), "https://example.com/a/very/long/address/that/goes/on/and/on/for/quite/a/while/without/a/room"] {
            assert_eq!(code_in(words), None, "{words}");
        }
    }

    #[test]
    fn a_long_code_shows_its_ends() {
        assert_eq!(short("xlrvxm22adtgvf2mxbmhpe33"), "XLRV…PE33");
        assert_eq!(short("مرحبا بكم في لمة"), "مرحبا بكم في لمة");
    }
}
