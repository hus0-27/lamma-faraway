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
        // The box shows the address without its token: once saved, a token stays out of sight.
        self.relay = Relay { words: net::relay_shown(&self.session.prefs.relay).to_string(), ..Default::default() };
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
            let (address, ctx) = (net::relay_to_keep(&self.relay.words, &self.session.prefs.relay), ui.ctx().clone());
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
        let address = net::relay_to_keep(&self.relay.words, &self.session.prefs.relay);
        if widgets::button(&mut at, "Save", None, Kind::Primary, None, address != self.session.prefs.relay).clicked() {
            self.typing.close(&mut self.asks);
            self.relay.said = Some(self.save_relay(address));
        }
        ui.allocate_rect(save, Sense::hover());
    }

    /// Keeps the address, and takes a token that was typed back out of the box.
    fn save_relay(&mut self, address: String) -> (bool, String) {
        if !address.is_empty() && !address.starts_with("https://") {
            return (false, "A relay address starts with https://".into());
        }
        let hidden = address.contains("?token=");
        self.relay.words = net::relay_shown(&address).to_string();
        self.session.prefs.relay = address;
        self.session.save_prefs();
        (true, if hidden { "Saved, with its token kept out of sight. It's used the next time Lamma starts." } else { "Saved. It's used the next time Lamma starts." }.into())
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

    /// The box opens without the token, and a relay saved again as the box shows it keeps the
    /// token it had. A token that is typed leaves the box once it is saved.
    #[test]
    fn the_box_never_shows_a_saved_token() {
        let folder = std::env::temp_dir().join(format!("lamma-relay-box-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = App::new(&egui::Context::default(), Err("no player here".into()), folder.clone());
        app.session.prefs.relay = "https://relay.example.com/?token=abc".into();
        app.open_relay();
        assert_eq!(app.relay.words, "https://relay.example.com");
        let kept = net::relay_to_keep(&app.relay.words, &app.session.prefs.relay);
        assert_eq!(app.save_relay(kept).0, true);
        assert_eq!(app.session.prefs.relay, "https://relay.example.com/?token=abc");
        // Another relay, typed with its token.
        let said = app.save_relay("https://other.example.com/?token=xyz".into());
        assert!(said.0 && said.1.contains("out of sight") && !said.1.contains("xyz"), "{}", said.1);
        assert_eq!(app.relay.words, "https://other.example.com");
        assert_eq!(app.session.prefs.relay, "https://other.example.com/?token=xyz");
        assert_eq!(app.save_relay("relay.example.com".into()).0, false);
        assert_eq!(app.session.prefs.relay, "https://other.example.com/?token=xyz");
        assert_eq!(app.save_relay(String::new()).0, true);
        assert_eq!(app.session.prefs.relay, "");
        std::fs::remove_dir_all(&folder).ok();
    }
}
