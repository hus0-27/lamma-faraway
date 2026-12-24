//! LAMMA: frames the graphics driver refused to show. See `LAMMA.md`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// This many refused in a row (over a second) means the window is lost.
const LOST: u32 = 120;

static IN_A_ROW: AtomicU32 = AtomicU32::new(0);
static TOTAL: AtomicU32 = AtomicU32::new(0);
static REASON: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn shown() {
    IN_A_ROW.store(0, Ordering::Relaxed);
}

/// Note a refused frame. True when it is time to give up.
pub(crate) fn missed(reason: &str) -> bool {
    TOTAL.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut kept) = REASON.lock() {
        *kept = Some(reason.to_owned());
    }
    IN_A_ROW.fetch_add(1, Ordering::Relaxed) + 1 >= LOST
}

/// How many frames were refused so far, and the driver's latest reason.
pub fn missed_frames() -> (u32, Option<String>) {
    (
        TOTAL.load(Ordering::Relaxed),
        REASON.lock().ok().and_then(|kept| kept.clone()),
    )
}
