//! Where things go on a phone, as rects. Pure functions: give the screen and its insets,
//! get every region. Matches the Android boards on the canvas.

use super::insets::Insets;
use super::tokens::*;
use egui::{Pos2, Rect, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Upright,
    Sideways,
}

impl Orientation {
    pub fn of(screen: Rect) -> Self {
        if screen.width() > screen.height() {
            Orientation::Sideways
        } else {
            Orientation::Upright
        }
    }
}

/// Watching upright: film on top at full width, room strip, title, chat, message box.
#[derive(Clone, Copy, Debug)]
pub struct Upright {
    /// The film, 16:9, full width, just under the status bar.
    pub film: Rect,
    /// Controls over the film (tap to show).
    pub film_controls: FilmControls,
    /// Faces, room name, ping and drift, Sync.
    pub room_strip: Rect,
    pub sync_button: Rect,
    /// Show title and episode, then the chat thread (scrolls).
    pub thread: Rect,
    /// Reaction button, message box, send.
    pub composer: Rect,
    pub react_button: Rect,
    pub message_box: Rect,
    pub send_button: Rect,
    /// The reaction tray when open: floats over the thread, above the composer.
    pub tray: Rect,
}

/// Controls laid over the film in the upright layout.
#[derive(Clone, Copy, Debug)]
pub struct FilmControls {
    pub back10: Rect,
    pub play: Rect,
    pub forward10: Rect,
    /// Time, seek rail, time, full screen.
    pub seek_row: Rect,
    pub fullscreen: Rect,
    /// "Skip intro", bottom right, above the seek row.
    pub skip_intro: Rect,
    /// Where reactions rise from.
    pub float_lane: Rect,
    /// Toast spot ("Yacine paused"): top centre of the film.
    pub toast_anchor: Pos2,
}

pub fn upright(screen: Rect, insets: Insets) -> Upright {
    let safe = insets.shrink(screen);
    let w = safe.width();
    let film = Rect::from_min_size(safe.min, vec2(w, (w * 9.0 / 16.0).round()));
    // The play row sits a little above centre, leaving room for Skip intro and the seek row.
    let c = film.center() - vec2(0.0, 14.0);
    let play = Rect::from_center_size(c, Vec2::splat(PLAY));
    let back10 = Rect::from_center_size(
        c - vec2(PLAY / 2.0 + 34.0 + TOUCH / 2.0, 0.0),
        Vec2::splat(TOUCH),
    );
    let forward10 = Rect::from_center_size(
        c + vec2(PLAY / 2.0 + 34.0 + TOUCH / 2.0, 0.0),
        Vec2::splat(TOUCH),
    );
    let seek_row = Rect::from_min_max(
        pos2(film.left() + 12.0, film.bottom() - 40.0),
        pos2(film.right() - 12.0, film.bottom() - 6.0),
    );
    let fullscreen = Rect::from_center_size(
        pos2(seek_row.right() - 16.0, seek_row.center().y),
        Vec2::splat(32.0),
    );
    let skip_intro = Rect::from_min_size(
        pos2(film.right() - 12.0 - 116.0, seek_row.top() - 40.0),
        vec2(116.0, 36.0),
    );
    let float_lane = Rect::from_min_max(
        pos2(film.left() + w * 0.5, film.top()),
        pos2(film.right() - 16.0, film.bottom() - 40.0),
    );
    let film_controls = FilmControls {
        back10,
        play,
        forward10,
        seek_row,
        fullscreen,
        skip_intro,
        float_lane,
        toast_anchor: pos2(c.x, film.top() + 12.0),
    };

    let room_strip = Rect::from_min_size(pos2(safe.left(), film.bottom()), vec2(w, ROOM_STRIP_H));
    let sync_button = Rect::from_min_size(
        pos2(
            room_strip.right() - EDGE_TIGHT - 92.0,
            room_strip.center().y - 20.0,
        ),
        vec2(92.0, 40.0),
    );
    let composer = Rect::from_min_max(
        pos2(safe.left(), safe.bottom() - COMPOSER_H),
        safe.right_bottom(),
    );
    let row_y = composer.top() + 12.0;
    let react_button = Rect::from_min_size(pos2(composer.left() + 12.0, row_y), Vec2::splat(TOUCH));
    let send_button = Rect::from_min_size(
        pos2(composer.right() - 12.0 - TOUCH, row_y),
        Vec2::splat(TOUCH),
    );
    let message_box = Rect::from_min_max(
        pos2(react_button.right() + 8.0, row_y),
        pos2(send_button.left() - 8.0, row_y + BUTTON_H_2),
    );
    let thread = Rect::from_min_max(
        pos2(safe.left(), room_strip.bottom()),
        pos2(safe.right(), composer.top()),
    );
    let tray_h = TRAY_CELL * 2.0 + 4.0 + 12.0 * 2.0 + 30.0;
    let tray = Rect::from_min_max(
        pos2(safe.left() + 10.0, composer.top() - 12.0 - tray_h),
        pos2(safe.right() - 10.0, composer.top() - 12.0),
    );
    Upright {
        film,
        film_controls,
        room_strip,
        sync_button,
        thread,
        composer,
        react_button,
        message_box,
        send_button,
        tray,
    }
}

/// Watching sideways: the film fills the screen; controls float over it.
#[derive(Clone, Copy, Debug)]
pub struct Sideways {
    pub film: Rect,
    /// Back, title, then the room pill (faces, ping, drift, Sync) on the right.
    pub top_bar: Rect,
    pub room_pill: Rect,
    /// "Next episode" card, top left, near the end of an episode.
    pub next_card: Rect,
    pub seek_row: Rect,
    /// Play, ±10, Skip intro on the left; subtitles, reactions, chat, fit on the right.
    pub dock: Rect,
    pub lock: Rect,
    /// Chat over the right side (the film stays full size behind it).
    pub chat: Rect,
    /// Double-tap zones.
    pub left_zone: Rect,
    pub right_zone: Rect,
    pub float_lane: Rect,
    pub toast_anchor: Pos2,
}

pub fn sideways(screen: Rect, insets: Insets) -> Sideways {
    let film = screen; // full bleed; controls respect the insets instead
    let edge_l = EDGE_SIDEWAYS.max(insets.left);
    let edge_r = EDGE_SIDEWAYS.max(insets.right);
    let inner = Rect::from_min_max(
        pos2(screen.left() + edge_l, screen.top() + insets.top.max(16.0)),
        pos2(
            screen.right() - edge_r,
            screen.bottom() - insets.bottom.max(16.0),
        ),
    );
    let top_bar = Rect::from_min_size(inner.min, vec2(inner.width(), TOUCH - 4.0));
    let room_pill = Rect::from_min_max(
        pos2(inner.right() - 330.0, top_bar.top()),
        top_bar.right_bottom(),
    );
    let next_card = Rect::from_min_size(inner.min, vec2(300.0, 72.0));
    let dock = Rect::from_min_max(
        pos2(inner.left(), inner.bottom() - PLAY_SIDEWAYS),
        inner.right_bottom(),
    );
    let seek_row = Rect::from_min_max(
        pos2(inner.left(), dock.top() - 36.0),
        pos2(inner.right(), dock.top() - 8.0),
    );
    let lock = Rect::from_center_size(
        pos2(inner.left() + TOUCH / 2.0, screen.center().y),
        Vec2::splat(TOUCH),
    );
    let chat = Rect::from_min_max(
        pos2(
            screen.right() - insets.right - 10.0 - CHAT_SIDEWAYS_W,
            screen.top() + 10.0,
        ),
        pos2(screen.right() - insets.right - 10.0, screen.bottom() - 10.0),
    );
    let zone = screen.width() * super::tokens::gesture::SIDE_ZONE;
    let left_zone = Rect::from_min_max(screen.min, pos2(screen.left() + zone, screen.bottom()));
    let right_zone = Rect::from_min_max(pos2(screen.right() - zone, screen.top()), screen.max);
    let float_lane = Rect::from_min_max(
        pos2(screen.center().x, top_bar.bottom() + 20.0),
        pos2(screen.right() - edge_r - 40.0, seek_row.top() - 10.0),
    );
    Sideways {
        film,
        top_bar,
        room_pill,
        next_card,
        seek_row,
        dock,
        lock,
        chat,
        left_zone,
        right_zone,
        float_lane,
        toast_anchor: pos2(screen.center().x, top_bar.bottom() + 12.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(360.0, 780.0))
    }

    #[test]
    fn upright_regions_stack_without_overlap() {
        let l = upright(phone(), Insets::phone_default());
        assert_eq!(l.film.top(), 34.0);
        assert!((l.film.width() / l.film.height() - 16.0 / 9.0).abs() < 0.02);
        assert!(l.room_strip.top() >= l.film.bottom());
        assert!(l.thread.top() >= l.room_strip.bottom());
        assert!(l.composer.top() >= l.thread.top());
        assert_eq!(l.composer.bottom(), 780.0 - 24.0);
        assert!(l.message_box.width() > 150.0);
        for r in [
            l.react_button,
            l.send_button,
            l.film_controls.back10,
            l.film_controls.forward10,
        ] {
            assert!(r.width() >= TOUCH && r.height() >= TOUCH);
        }
        assert!(l.tray.bottom() < l.composer.top());
        let fc = l.film_controls;
        assert!(!fc.skip_intro.intersects(fc.forward10) && !fc.skip_intro.intersects(fc.seek_row));
    }

    #[test]
    fn sideways_keeps_clear_of_the_edges() {
        let s = Rect::from_min_size(Pos2::ZERO, vec2(780.0, 360.0));
        let l = sideways(s, Insets::sideways_default());
        assert_eq!(l.film, s);
        assert!(l.dock.left() >= EDGE_SIDEWAYS && l.dock.right() <= 780.0 - EDGE_SIDEWAYS);
        assert!(l.seek_row.bottom() <= l.dock.top());
        assert!(l.chat.width() == CHAT_SIDEWAYS_W);
        assert_eq!(Orientation::of(s), Orientation::Sideways);
    }
}
