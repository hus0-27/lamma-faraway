//! The relay of one's own: where films pass when two people can't connect directly.

use crate::app::App;
use crate::field::Writing;
use crate::room::top;
use egui::{Rect, Sense, Ui, UiBuilder, pos2, vec2};
use lamma_core::net;
use lamma_design::mobile::tokens::{BUTTON_H, BUTTON_H_2, text};
use lamma_design::mobile::widgets::{self, Kind};
use lamma_design::{theme, tokens::color};
use std::sync::mpsc::{Receiver, channel};

#[derive(Default)]
pub struct Relay {
    words: String,
    /// The last check or save: good or bad, and what to say.
    said: Option<(bool, String)>,
    asking: Option<Receiver<(bool, String)>>,
}

/// The address as it is kept.
fn tidy(words: &str) -> String {
    words.trim().trim_end_matches('/').to_string()
}

/// The address as it may be shown: what lets us in to a private relay stays out of sight.
pub fn shown(address: &str) -> &str {
    address.split("?token=").next().unwrap_or_default().trim_end_matches('/').trim_start_matches("https://")
}

impl App {
    pub fn open_relay(&mut self) {
        self.relay = Relay { words: self.session.prefs.relay.clone(), ..Default::default() };
        self.open_over(crate::room::Over::Relay);
    }

    pub fn relay_inside(&mut self, ui: &mut Ui) {
        let row = top(ui, "Your own relay", "Films pass here when phones can't connect");
        let p = ui.painter().clone();
        let field = Rect::from_min_size(row.min - vec2(0.0, 6.0), vec2(row.width(), BUTTON_H_2));
        let before = self.relay.words.clone();
        self.typing.boxed(ui, &mut self.asks, field, "relay", &mut self.relay.words, "https://relay.example.com", Writing::Address);
        if before != self.relay.words {
            (self.relay.said, self.relay.asking) = (None, None);
        }
        if let Some(said) = self.relay.asking.as_ref().and_then(|a| a.try_recv().ok()) {
            (self.relay.said, self.relay.asking) = (Some(said), None);
        }
        let asking = self.relay.asking.is_some();
        let (words, tone) = match &self.relay.said {
            _ if asking => ("Asking the relay…".to_string(), color::TEXT_2),
            Some((good, words)) => (words.clone(), if *good { color::TEAL } else { color::WARN }),
            None if tidy(&self.relay.words).is_empty() => (if net::BUILT_IN_RELAY.is_some_and(|r| !r.is_empty()) { "Empty: Lamma's own relay is used." } else { "Empty: a free public relay is used, which is slow." }.into(), color::TEXT_3),
            None => ("It is used first, then the public ones.".into(), color::TEXT_3),
        };
        let words = p.layout(words, theme::body(text::SMALL), tone, row.width());
        p.galley(pos2(row.left(), field.bottom() + 12.0), words.clone(), tone);
        // Room for two lines, so the buttons stay put when the words change.
        let buttons = field.bottom() + 24.0 + words.size().y.max(38.0);
        let check = Rect::from_min_size(pos2(row.left(), buttons), vec2(row.width(), BUTTON_H_2));
        let mut at = ui.new_child(UiBuilder::new().max_rect(check));
        if widgets::button(&mut at, "Check it", None, Kind::Secondary, None, !asking && !tidy(&self.relay.words).is_empty()).clicked() {
            self.typing.close(&mut self.asks);
            let (tell, answer) = channel();
            let (address, ctx) = (tidy(&self.relay.words), ui.ctx().clone());
            // It may take some seconds to answer, or never do.
            std::thread::spawn(move || {
                let said = match net::check_relay(&address) {
                    Ok(()) => (true, format!("{} answered. Save it to use it.", shown(&address))),
                    Err(error) => (false, error),
                };
                let _ = tell.send(said);
                ctx.request_repaint();
            });
            self.relay.asking = Some(answer);
        }
        let save = Rect::from_min_size(check.left_bottom() + vec2(0.0, 10.0), vec2(row.width(), BUTTON_H));
        let mut at = ui.new_child(UiBuilder::new().id_salt("save").max_rect(save));
        let address = tidy(&self.relay.words);
        if widgets::button(&mut at, "Save", None, Kind::Primary, None, address != self.session.prefs.relay).clicked() {
            self.typing.close(&mut self.asks);
            self.relay.said = Some(if address.is_empty() || address.starts_with("https://") {
                self.session.prefs.relay = address;
                self.session.save_prefs();
                (true, "Saved. It's used the next time Lamma starts.".into())
            } else {
                (false, "A relay address starts with https://".into())
            });
        }
        ui.allocate_rect(save, Sense::hover());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relays_token_is_never_shown() {
        assert_eq!(tidy(" https://relay.example.com/ "), "https://relay.example.com");
        assert_eq!(shown("https://relay.example.com/?token=abc"), "relay.example.com");
        assert_eq!(shown(""), "");
    }
}
