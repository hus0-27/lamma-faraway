//! A text box. Android's own text box sits exactly over it while someone types, so the
//! keyboard, autocorrect, emoji, the cursor and Arabic all behave as everywhere else on the
//! phone; the rest of the time we draw the words ourselves.

use crate::app::Ask;
use egui::{Id, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};
use lamma_design::{bidi, theme, tokens::color};

/// What is typed in a box: its letters, and what the keyboard offers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Writing {
    Message,
    /// A room's code: evenly spaced letters, no corrections.
    Code,
    Name,
    /// A film's title or a link to look up.
    Search,
    /// A web address.
    Address,
}

impl Writing {
    /// As `MainActivity.startTyping` knows it.
    pub fn number(self) -> i32 {
        self as i32
    }
}

/// What Android's text box told us.
pub struct Typed {
    /// Which opening of the box this belongs to.
    pub turn: i32,
    pub text: String,
    /// The keyboard's send key, or the box was left.
    pub done: bool,
    pub sent: bool,
}

#[derive(Default)]
pub struct Typing {
    open: Option<(Id, Rect)>,
    turn: i32,
    inbox: Vec<Typed>,
    /// Open this box the next time it is drawn.
    wanted: Option<&'static str>,
}

impl Typing {
    pub fn take_in(&mut self, typed: Vec<Typed>) {
        self.inbox.extend(typed.into_iter().filter(|t| t.turn == self.turn));
    }

    /// Open the box called `name` without a tap on it.
    pub fn open(&mut self, name: &'static str) {
        self.wanted = Some(name);
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self, asks: &mut Vec<Ask>) {
        if self.open.take().is_some() {
            self.turn += 1;
            asks.push(Ask::StopTyping);
        }
    }

    /// Empty the open box for the next message; the keyboard stays.
    pub fn start_over(&mut self, asks: &mut Vec<Ask>, hint: &str) {
        let Some((_, rect)) = self.open else { return };
        self.turn += 1;
        self.inbox.clear();
        asks.push(Ask::Type { turn: self.turn, rect, text: String::new(), hint: hint.to_string(), writing: Writing::Message });
    }

    /// A message box in `rect`, kept in `text`. True when the send key is pressed.
    pub fn field(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>, rect: Rect, name: &str, text: &mut String, hint: &str) -> bool {
        let (sent, open) = self.boxed(ui, asks, rect, name, text, hint, Writing::Message);
        if sent && open {
            self.start_over(asks, hint);
        }
        sent
    }

    /// A round text box in `rect` for any kind of writing. As `words`, it returns whether the
    /// keyboard's main key was pressed, and whether the box is open.
    #[allow(clippy::too_many_arguments)]
    pub fn boxed(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>, rect: Rect, name: &str, text: &mut String, hint: &str, writing: Writing) -> (bool, bool) {
        ui.painter().rect_filled(rect, rect.height() / 2.0, color::SMOKE);
        let inner = rect.shrink2(vec2(18.0, 0.0));
        let (sent, open) = self.words(ui, asks, rect, inner, name, text, hint, writing);
        if !open {
            let (words, tone) = if text.is_empty() { (hint, color::TEXT_3) } else { (text.as_str(), color::WOOL) };
            let clip = ui.painter().with_clip_rect(inner.intersect(ui.clip_rect()));
            let galley = clip.layout_no_wrap(bidi::visual(words).into_owned(), theme::body(16.0), tone);
            let x = if bidi::starts_rtl(words) { inner.right() - galley.size().x } else { inner.left() };
            clip.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, tone);
        }
        (sent, open)
    }

    /// The typing alone, with nothing drawn: tapping `hit` puts Android's box over `inner`.
    /// Returns whether the keyboard's send key was pressed, and whether the box is open now
    /// (while it is, Android draws the words).
    #[allow(clippy::too_many_arguments)]
    pub fn words(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>, hit: Rect, inner: Rect, name: &str, text: &mut String, hint: &str, writing: Writing) -> (bool, bool) {
        let id = ui.id().with(("field", name));
        let response = ui.interact(hit, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, hint));
        let wanted = self.wanted == Some(name);
        if wanted {
            self.wanted = None;
        }
        let mut sent = false;
        if self.open.is_some_and(|(open, _)| open == id) {
            let mut left = false;
            for typed in self.inbox.drain(..) {
                *text = typed.text;
                sent |= typed.sent;
                // In a chat the keyboard stays for the next message.
                left |= typed.done && !(typed.sent && writing == Writing::Message);
            }
            if left {
                self.close(asks);
            } else if self.open != Some((id, inner)) {
                self.open = Some((id, inner));
                asks.push(Ask::MoveTyping { rect: inner });
            }
        } else if response.clicked() || wanted {
            self.turn += 1;
            self.inbox.clear();
            self.open = Some((id, inner));
            asks.push(Ask::Type { turn: self.turn, rect: inner, text: text.clone(), hint: hint.to_string(), writing });
        }
        (sent, self.open.is_some_and(|(open, _)| open == id))
    }
}
