//! Phone sizes. Colours, radii and motion come from `crate::tokens`; these are the
//! numbers that change because a thumb is not a mouse.

/// Smallest thing anyone taps. Material and Apple both land here.
pub const TOUCH: f32 = 48.0;
/// The play button over the film (upright).
pub const PLAY: f32 = 60.0;
/// The play button in the sideways dock.
pub const PLAY_SIDEWAYS: f32 = 54.0;
/// Primary buttons (Start a room, I'm ready, Join room).
pub const BUTTON_H: f32 = 56.0;
/// Start a room, on Home.
pub const BUTTON_H_HOME: f32 = 50.0;
/// Secondary buttons and the message box.
pub const BUTTON_H_2: f32 = 48.0;

/// Gap between the content and the screen's side edges, upright.
pub const EDGE: f32 = 20.0;
/// Upright, inside lists and the chat thread.
pub const EDGE_TIGHT: f32 = 16.0;
/// Sideways: controls keep this far from the long edges so they clear the camera cut-out
/// and the rounded corners, even where the system reports no cut-out.
pub const EDGE_SIDEWAYS: f32 = 44.0;

/// The bottom bar above the gesture area (the guides show 84 with a 20 pt gesture area).
pub const NAVBAR_H: f32 = 64.0;
pub const COMPOSER_H: f32 = 72.0;
pub const ROOM_STRIP_H: f32 = 64.0;
pub const SHEET_RADIUS: u8 = 28;
pub const SHEET_HANDLE: egui::Vec2 = egui::vec2(36.0, 4.0);
pub const CHAT_SIDEWAYS_W: f32 = 300.0;
pub const TRAY_CELL: f32 = 48.0;
/// A lobby seat: the face, and the ring around it.
pub const SEAT_AVATAR: f32 = 49.0;
pub const SEAT_RING: f32 = 60.0;
pub const REACTION_FLOAT: f32 = 48.0;

/// Phone type scale (points). Body is 16, never below 12.
pub mod text {
    pub const CAPTION: f32 = 12.0;
    pub const SMALL: f32 = 14.0;
    pub const BODY: f32 = 16.0;
    pub const TITLE: f32 = 17.0;
    pub const HEADLINE: f32 = 22.0;
    pub const SCREEN: f32 = 26.0;
    pub const POSTER: f32 = 30.0;
    pub const COUNTDOWN: f32 = 120.0;
}

/// Gesture thresholds.
pub mod gesture {
    use std::time::Duration;
    /// Two taps closer than this are a double tap.
    pub const DOUBLE_TAP: Duration = Duration::from_millis(300);
    /// Holding this long opens the reactions.
    pub const HOLD: Duration = Duration::from_millis(450);
    /// A finger that moves less than this is still a tap.
    pub const SLOP: f32 = 10.0;
    /// Distance for a swipe.
    pub const SWIPE: f32 = 64.0;
    /// Side zones for double-tap seeking: the outer third on each side.
    pub const SIDE_ZONE: f32 = 1.0 / 3.0;
    /// Each extra tap in a run adds this many seconds.
    pub const SEEK_STEP: f64 = 10.0;
}
