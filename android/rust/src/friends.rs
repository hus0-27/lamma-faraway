//! Who this person has been in a room with, and when. The history keeps names only; the
//! phone's home screen shows faces, so it remembers those here. Kept in a file on this
//! phone and never sent anywhere.

use chrono::{DateTime, Datelike, Local};
use lamma_design::identity::Identity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Friend {
    pub name: String,
    pub identity: Identity,
    /// Unix time we were last in a room together, seconds.
    pub last: i64,
}

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Friends {
    /// By their lasting network id.
    people: BTreeMap<String, Friend>,
}

/// Being together is written down again after this many seconds.
const AGAIN: i64 = 60;

impl Friends {
    pub fn load(folder: &Path) -> Self {
        std::fs::read(folder.join("friends.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    /// Written to a side file first, so a crash halfway cannot leave a broken list.
    fn save(&self, folder: &Path) -> std::io::Result<()> {
        let side = folder.join("friends.json.new");
        std::fs::write(&side, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(side, folder.join("friends.json"))
    }

    /// This person is in the room with us now.
    pub fn met(&mut self, folder: &Path, id: &str, name: &str, identity: Identity, now: i64) {
        let known = self.people.get(id).is_some_and(|f| f.name == name && f.identity == identity && now - f.last < AGAIN);
        if known || name.is_empty() {
            return;
        }
        self.people.insert(id.to_string(), Friend { name: name.to_string(), identity, last: now });
        // Nothing to do about a full disk here: the list is a convenience.
        let _ = self.save(folder);
    }

    /// Latest first.
    pub fn latest(&self) -> Vec<&Friend> {
        let mut all: Vec<&Friend> = self.people.values().collect();
        all.sort_by_key(|f| std::cmp::Reverse(f.last));
        all
    }

    /// The face of the latest person we met under this name.
    pub fn face(&self, name: &str) -> Option<Identity> {
        self.latest().iter().find(|f| f.name == name).map(|f| f.identity)
    }
}

/// "Today", "Yesterday", "Friday" within the week, then "12 Dec".
pub fn day(at: i64, now: DateTime<Local>) -> String {
    let Some(at) = DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&Local)) else { return String::new() };
    match (now.date_naive() - at.date_naive()).num_days() {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => at.format("%A").to_string(),
        _ if at.year() == now.year() => at.format("%-d %b").to_string(),
        _ => at.format("%b %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use lamma_design::identity::{Badge, Character, Face};

    #[test]
    fn faces_are_kept_and_the_latest_comes_first() {
        let folder = std::env::temp_dir().join(format!("lamma-friends-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let cat = Identity { character: Character::Cat, badge: Badge::Orange, face: Face::Laugh };
        let owl = Identity { character: Character::Owl, ..cat };
        let mut friends = Friends::load(&folder);
        friends.met(&folder, "a", "Yacine", cat, 1_000);
        friends.met(&folder, "b", "Sara", owl, 2_000);
        friends.met(&folder, "c", "", owl, 3_000);
        assert_eq!(Friends::load(&folder), friends);
        assert_eq!(friends.latest().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Sara", "Yacine"]);
        // The same evening does not move them; a new face or a later time does.
        friends.met(&folder, "a", "Yacine", cat, 1_030);
        assert_eq!(friends.latest()[1].last, 1_000);
        friends.met(&folder, "a", "Yacine", owl, 2_040);
        assert_eq!(friends.face("Yacine"), Some(owl));
        assert_eq!(friends.face("Nobody"), None);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn days_read_the_way_people_say_them() {
        let now = Local.with_ymd_and_hms(2026, 12, 15, 0, 30, 0).unwrap();
        let back = |days: i64, hour: u32| (Local.with_ymd_and_hms(2026, 12, 15, hour, 0, 0).unwrap() - chrono::Duration::days(days)).timestamp();
        assert_eq!(day(back(0, 0), now), "Today");
        assert_eq!(day(back(1, 23), now), "Yesterday");
        assert_eq!(day(back(4, 21), now), "Friday");
        assert_eq!(day(back(14, 21), now), "1 Dec");
        assert_eq!(day(back(400, 21), now), "Nov 2025");
    }
}
