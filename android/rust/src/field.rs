//! A text box. Android's own text box sits exactly over it while someone types, so the
//! keyboard, autocorrect, emoji, the cursor and Arabic all behave as everywhere else on the
//! phone; the rest of the time we draw the words ourselves.

use crate::app::Ask;
use egui::{Id, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};
use lamma_design::{bidi, theme, tokens::color};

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
}

impl Typing {
    pub fn take_in(&mut self, typed: Vec<Typed>) {
        self.inbox.extend(typed.into_iter().filter(|t| t.turn == self.turn));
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

    /// Draws the box in `rect` and keeps `text` current. True when the send key is pressed.
    pub fn field(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>, rect: Rect, name: &str, text: &mut String, hint: &str) -> bool {
        let id = ui.id().with(("field", name));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, hint));
        let p = ui.painter();
        p.rect_filled(rect, rect.height() / 2.0, color::SMOKE);
        let inner = rect.shrink2(vec2(18.0, 0.0));
        let mut sent = false;
        if self.open.is_some_and(|(open, _)| open == id) {
            let mut left = false;
            for typed in self.inbox.drain(..) {
                *text = typed.text;
                sent |= typed.sent;
                left |= typed.done;
            }
            if left {
                self.close(asks);
            } else if self.open != Some((id, rect)) {
                self.open = Some((id, rect));
                asks.push(Ask::MoveTyping { rect: inner });
            }
        } else if response.clicked() {
            self.turn += 1;
            self.inbox.clear();
            self.open = Some((id, rect));
            asks.push(Ask::Type { turn: self.turn, rect: inner, text: text.clone(), hint: hint.to_string() });
        }
        if !self.open.is_some_and(|(open, _)| open == id) {
            let (words, tone) = if text.is_empty() { (hint, color::TEXT_3) } else { (text.as_str(), color::WOOL) };
            let clip = p.with_clip_rect(inner.intersect(ui.clip_rect()));
            let galley = clip.layout_no_wrap(bidi::visual(words).into_owned(), theme::body(16.0), tone);
            let x = if bidi::starts_rtl(words) { inner.right() - galley.size().x } else { inner.left() };
            clip.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, tone);
        }
        sent
    }
}
