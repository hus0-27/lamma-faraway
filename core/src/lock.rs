//! Getting films from friends is locked for now.
//!
//! One switch for both apps. With it locked, Lamma gives no film, asks for none and carries on
//! with none, in a room and for an evening (Tonight) alike, whatever a friend's app asks. The
//! buttons stay where they are, dimmed (`SOON`), and pressing one only says `WORDS`.
//!
//! Nothing was taken out: to open it again, set `OPEN` to `true`.

/// The switch.
const OPEN: bool = false;

/// The test switch: with `LAMMA_GET_FILMS=1` this one Lamma is open, to try it before everyone
/// has it. Both sides need it.
const TEST: &str = "LAMMA_GET_FILMS";

/// Shown on every locked button.
pub const SOON: &str = "Coming soon";

/// What pressing one says.
pub const WORDS: &str = "Getting films from friends is coming soon. For now, everyone needs their own copy.";

/// Whether films may go from friend to friend. Asked once, when Lamma's network starts
/// (`fetch::FileShare`): everything else goes by the answer kept there.
pub fn open() -> bool {
    unlocked(OPEN, std::env::var(TEST).ok().as_deref())
}

fn unlocked(switch: bool, test: Option<&str>) -> bool {
    switch || test == Some("1")
}

/// A film of which only a part arrived, before the lock.
pub fn only_a_part() -> String {
    format!("Only a part of that film arrived, so it can't play. {WORDS}")
}

/// A locked button's name for screen readers.
pub fn name_of(button: &str) -> String {
    format!("{button}, {}", SOON.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_switch_opens_it() {
        assert!(!unlocked(false, None) && !unlocked(false, Some("0")) && !unlocked(false, Some("")));
        assert!(unlocked(false, Some("1")) && unlocked(true, None) && unlocked(true, Some("0")));
    }
}
