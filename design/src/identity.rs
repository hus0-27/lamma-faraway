//! Who you are in a room: character + colour badge + profile face, and the rule that keeps
//! every person distinct.
//!
//! Rooms are peer to peer, so there is no host to decide. Every app runs the same
//! [`resolve`] over the same claims and gets the same answer: the earliest claim on a
//! character keeps it; a later one is moved to the nearest free character (or, with the
//! strict rule off, the nearest free colour). Send your [`Claim`] in presence messages.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

macro_rules! named_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident => $key:literal, $label:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $name { $($v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            /// Stable key used in files and on the wire.
            pub fn key(self) -> &'static str { match self { $($name::$v => $key),* } }
            /// Words for people (tooltips, screen readers).
            pub fn label(self) -> &'static str { match self { $($name::$v => $label),* } }
            pub fn from_key(key: &str) -> Option<Self> { match key { $($key => Some($name::$v),)* _ => None } }
            pub fn index(self) -> usize { self as usize }
        }
    };
}

named_enum!(
    /// The 20 characters, in picker order.
    Character {
        Llama => "llama", "Llama",
        Popcorn => "popcorn", "Popcorn",
        Ticket => "ticket", "Ticket",
        Tv => "tv", "TV",
        Ghost => "ghost", "Ghost",
        Cat => "cat", "Cat",
        Bear => "bear", "Bear",
        Penguin => "penguin", "Penguin",
        Cloud => "cloud", "Cloud",
        Moon => "moon", "Moon",
        Cactus => "cactus", "Cactus",
        Shroom => "shroom", "Mushroom",
        Soda => "soda", "Soda",
        Owl => "owl", "Owl",
        Spark => "spark", "Spark",
        Bean => "bean", "Bean",
        Sun => "sun", "Sun",
        Wolf => "wolf", "Wolf",
        Sheep => "sheep", "Sheep",
        Glove => "glove", "Glove",
    }
);

named_enum!(
    /// The colour badges. New ones only ever go at the end (the room's messages number them).
    Badge {
        Red => "red", "Red",
        Orange => "orange", "Orange",
        Yellow => "yellow", "Yellow",
        Green => "green", "Green",
        Blue => "blue", "Blue",
        Pink => "pink", "Pink",
        Purple => "purple", "Purple",
        Cyan => "cyan", "Cyan",
        Lime => "lime", "Lime",
        Caramel => "caramel", "Caramel",
    }
);

named_enum!(
    /// Profile faces: your picture, your seat, your chat lines.
    Face {
        Idle => "idle", "Calm",
        Happy => "happy", "Happy",
        Laugh => "laugh", "Laughing",
        Wow => "wow", "Surprised",
        Sleepy => "sleepy", "Sleepy",
        Love => "love", "In love",
        Sad => "sad", "Sad",
        Blank => "blank", "No face",
    }
);

named_enum!(
    /// The 12 reactions in the tray, in tray order (6 × 2).
    Reaction {
        Lol => "lol", "Crying laughing",
        Adore => "adore", "Adore",
        Shook => "shook", "Shook",
        Sob => "sob", "Sobbing",
        Mindblown => "mindblown", "Mind blown",
        Hype => "hype", "Hyped",
        Angry => "angry", "Angry",
        Sus => "sus", "Suspicious",
        Smirk => "smirk", "Smirk",
        Dislike => "dislike", "Disgusted",
        Shy => "shy", "Shy",
        Evil => "evil", "Evil grin",
    }
);

impl Badge {
    pub fn color(self) -> egui::Color32 {
        use egui::Color32 as C;
        match self {
            Badge::Red => C::from_rgb(0xFF, 0x5A, 0x5F),
            Badge::Orange => C::from_rgb(0xFF, 0x9F, 0x43),
            Badge::Yellow => C::from_rgb(0xFF, 0xD4, 0x3B),
            Badge::Green => C::from_rgb(0x2F, 0xD0, 0x8A),
            Badge::Blue => C::from_rgb(0x4C, 0x8D, 0xFF),
            Badge::Pink => C::from_rgb(0xFF, 0x6F, 0xC8),
            Badge::Purple => C::from_rgb(0xA7, 0x7B, 0xFF),
            Badge::Cyan => C::from_rgb(0x2E, 0xC9, 0xD9),
            Badge::Lime => C::from_rgb(0x9B, 0xD6, 0x2F),
            Badge::Caramel => C::from_rgb(0xD0, 0x8A, 0x55),
        }
    }
}

/// Any picture of a character: a profile face or a reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Expression {
    Face(Face),
    Reaction(Reaction),
}

impl Expression {
    /// Slot in the avatar atlases (8 faces, then 12 reactions; 5 columns × 4 rows).
    pub fn slot(self) -> usize {
        match self {
            Expression::Face(f) => f.index(),
            Expression::Reaction(r) => Face::ALL.len() + r.index(),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Expression::Face(f) => f.label(),
            Expression::Reaction(r) => r.label(),
        }
    }
}

impl From<Face> for Expression {
    fn from(f: Face) -> Self {
        Expression::Face(f)
    }
}
impl From<Reaction> for Expression {
    fn from(r: Reaction) -> Self {
        Expression::Reaction(r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Identity {
    pub character: Character,
    pub badge: Badge,
    pub face: Face,
}

impl Default for Identity {
    fn default() -> Self {
        Identity {
            character: Character::Llama,
            badge: Badge::Orange,
            face: Face::Happy,
        }
    }
}

impl Identity {
    /// "Owl, blue, sleepy" for screen readers and tooltips.
    pub fn describe(&self) -> String {
        format!(
            "{}, {}, {}",
            self.character.label(),
            self.badge.label().to_lowercase(),
            self.face.label().to_lowercase()
        )
    }
}

/// One person's wish, as sent in presence messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// Stable member id (the iroh node id string works).
    pub member: String,
    pub identity: Identity,
    /// When this identity was picked, in ms since the Unix epoch. Earlier keeps it.
    pub since_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub member: String,
    pub identity: Identity,
    /// True when the room moved this person off what they asked for.
    pub adjusted: bool,
}

/// The room's rule. `strict` = one character per person (the default room setting).
/// Off: characters may repeat, but never the same character in the same colour.
/// Either way each person has a colour of their own while there are colours to go round:
/// it is their colour in the player (the play button, fetch progress, who pressed what).
pub fn resolve(claims: &[Claim], strict: bool) -> Vec<Resolved> {
    let mut order: Vec<&Claim> = claims.iter().collect();
    order.sort_by(|a, b| {
        a.since_ms
            .cmp(&b.since_ms)
            .then_with(|| a.member.cmp(&b.member))
    });
    let mut taken_chars: HashSet<Character> = HashSet::new();
    let mut taken_pairs: HashSet<(Character, Badge)> = HashSet::new();
    let mut taken_badges: HashSet<Badge> = HashSet::new();
    let mut out = Vec::with_capacity(order.len());
    for c in order {
        let want = c.identity;
        let mut got = want;
        let free_strict = |ch: Character, chars: &HashSet<Character>| !chars.contains(&ch);
        if strict && taken_chars.len() < Character::ALL.len() {
            if !free_strict(want.character, &taken_chars) {
                got.character = nearest(Character::ALL, want.character, |ch| {
                    free_strict(ch, &taken_chars)
                });
            }
        }
        let colours_left = taken_badges.len() < Badge::ALL.len();
        if colours_left && taken_badges.contains(&got.badge) {
            got.badge = nearest(Badge::ALL, want.badge, |b| !taken_badges.contains(&b));
        } else if !colours_left && taken_pairs.contains(&(got.character, got.badge)) {
            // Keep the character and move the colour; when every colour of it is used,
            // move to the next character (same colour first).
            let nc = Character::ALL.len();
            let nb = Badge::ALL.len();
            let (c0, b0) = (got.character.index(), got.badge.index());
            if let Some((c, b)) = (0..nc)
                .flat_map(|ci| {
                    (0..nb)
                        .map(move |bi| (Character::ALL[(c0 + ci) % nc], Badge::ALL[(b0 + bi) % nb]))
                })
                .find(|pair| !taken_pairs.contains(pair))
            {
                got.character = c;
                got.badge = b;
            }
        }
        taken_chars.insert(got.character);
        taken_badges.insert(got.badge);
        taken_pairs.insert((got.character, got.badge));
        out.push(Resolved {
            member: c.member.clone(),
            identity: got,
            adjusted: got != want,
        });
    }
    out
}

/// Characters someone else in the room already holds (for greying them out in the picker).
pub fn taken_by_others(resolved: &[Resolved], me: &str) -> Vec<Character> {
    resolved
        .iter()
        .filter(|r| r.member != me)
        .map(|r| r.identity.character)
        .collect()
}

fn nearest<T: Copy + PartialEq>(all: &[T], from: T, free: impl Fn(T) -> bool) -> T {
    let start = all.iter().position(|x| *x == from).unwrap_or(0);
    (1..all.len())
        .map(|i| all[(start + i) % all.len()])
        .find(|x| free(*x))
        .unwrap_or(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(m: &str, ch: Character, b: Badge, t: u64) -> Claim {
        Claim {
            member: m.into(),
            identity: Identity {
                character: ch,
                badge: b,
                face: Face::Happy,
            },
            since_ms: t,
        }
    }

    #[test]
    fn earliest_keeps_character() {
        let r = resolve(
            &[
                claim("b", Character::Owl, Badge::Blue, 20),
                claim("a", Character::Owl, Badge::Red, 10),
            ],
            true,
        );
        let a = r.iter().find(|x| x.member == "a").unwrap();
        let b = r.iter().find(|x| x.member == "b").unwrap();
        assert_eq!(a.identity.character, Character::Owl);
        assert!(!a.adjusted);
        assert_eq!(b.identity.character, Character::Spark); // next in picker order
        assert!(b.adjusted);
    }

    #[test]
    fn same_answer_in_any_order() {
        let cs = vec![
            claim("x", Character::Cat, Badge::Pink, 5),
            claim("y", Character::Cat, Badge::Pink, 5),
            claim("z", Character::Cat, Badge::Pink, 1),
        ];
        let mut rev = cs.clone();
        rev.reverse();
        assert_eq!(resolve(&cs, true), resolve(&rev, true));
        assert_eq!(resolve(&cs, false), resolve(&rev, false));
    }

    #[test]
    fn relaxed_rule_moves_colour_first() {
        let r = resolve(
            &[
                claim("a", Character::Sun, Badge::Red, 1),
                claim("b", Character::Sun, Badge::Red, 2),
            ],
            false,
        );
        assert_eq!(r[1].identity.character, Character::Sun);
        assert_eq!(r[1].identity.badge, Badge::Orange);
    }

    #[test]
    fn everyone_distinct_with_many_people() {
        let cs: Vec<Claim> = (0..30)
            .map(|i| claim(&format!("m{i:02}"), Character::Llama, Badge::Red, i))
            .collect();
        let r = resolve(&cs, true);
        let set: HashSet<(Character, Badge)> = r
            .iter()
            .map(|x| (x.identity.character, x.identity.badge))
            .collect();
        assert_eq!(set.len(), 30);
    }

    #[test]
    fn each_person_gets_a_colour_of_their_own() {
        for strict in [true, false] {
            let cs = vec![
                claim("a", Character::Owl, Badge::Blue, 1),
                claim("b", Character::Cat, Badge::Blue, 2),
                claim("c", Character::Sun, Badge::Blue, 3),
            ];
            let r = resolve(&cs, strict);
            let colours: HashSet<Badge> = r.iter().map(|x| x.identity.badge).collect();
            assert_eq!(colours.len(), 3, "strict {strict}");
            assert_eq!(r[0].identity.badge, Badge::Blue);
            assert_eq!(r[1].identity.character, Character::Cat, "keeps the character");
        }
    }

    #[test]
    fn keys_round_trip() {
        for c in Character::ALL {
            assert_eq!(Character::from_key(c.key()), Some(*c));
        }
        assert_eq!(Expression::Reaction(Reaction::Evil).slot(), 19);
    }
}
