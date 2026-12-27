//! Whose words a room message is.
//!
//! Each app signs what it says in a room with the key that already is its id, so a line
//! "from Karim" really left Karim's Lamma. The signature rides after the message: an app
//! from before signing (0.3.0 and older) does not read that far, and carries on as before.
//!
//! A signature alone would let someone keep a message and send it again another evening.
//! So each message also says which stay in the room it belongs to (a number its sender
//! picks on coming in) and its number in that stay. A stay only counts once its sender has
//! answered a ping of ours, which shows they are here now, and then each message is taken
//! once. What a sender said in the moment before that answer is kept and heard after it.
//!
//! After a message comes: the stay (8 bytes), the number (8 bytes), anything a later Lamma
//! adds, and last the signature (64 bytes) over the room, the message and all of that.

use iroh::{PublicKey, SecretKey, Signature};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Signed together with the room and the message, so a signature made for anything else
/// (a release, another room) is never one for a room message.
const SIGNED_AS: &[u8] = b"Lamma Faraway room message 1\n";
/// The least that follows a signed message.
pub const TAIL: usize = 8 + 8 + 64;

/// A message may arrive this many numbers late and still be taken.
const LATE: u64 = 4096;
/// What its sender said just before showing they are here still counts: this many messages.
const JUST_BEFORE: u64 = 256;
/// Kept while a sender has not shown they are here: this many messages each, from this
/// many senders, this many bytes in all, for this long.
const HELD_EACH: usize = 256;
const HELD_STAYS: usize = 64;
const HELD_BYTES: usize = 2 * 1024 * 1024;
const HELD_FOR: Duration = Duration::from_secs(10);

fn what_is_signed(room: &[u8; 32], before_the_signature: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(SIGNED_AS.len() + room.len() + before_the_signature.len());
    bytes.extend_from_slice(SIGNED_AS);
    bytes.extend_from_slice(room);
    bytes.extend_from_slice(before_the_signature);
    bytes
}

/// Put the stay, the number and the signature after an encoded message.
pub fn sign(key: &SecretKey, room: &[u8; 32], message: &mut Vec<u8>, stay: u64, number: u64) {
    message.extend_from_slice(&stay.to_le_bytes());
    message.extend_from_slice(&number.to_le_bytes());
    let signature = key.sign(&what_is_signed(room, message));
    message.extend_from_slice(&signature.to_bytes());
}

/// What follows a message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tail {
    /// Nothing that could be a signature: an app from before signing.
    Unsigned,
    /// Signed by the sender it names: their stay in the room, and its number in that stay.
    Signed { stay: u64, number: u64 },
    /// There is a signature, and it is not that sender's over this message in this room.
    Wrong,
}

/// Read what follows the message that takes the first `message_len` bytes of `all`.
pub fn read(from: &PublicKey, room: &[u8; 32], all: &[u8], message_len: usize) -> Tail {
    let Some(tail) = all.get(message_len..) else { return Tail::Wrong };
    if tail.len() < TAIL {
        return Tail::Unsigned;
    }
    let (before, signature) = all.split_at(all.len() - 64);
    let signature: [u8; 64] = signature.try_into().expect("64 bytes");
    if from.verify(&what_is_signed(room, before), &Signature::from_bytes(&signature)).is_err() {
        return Tail::Wrong;
    }
    let number = |at: usize| u64::from_le_bytes(tail[at..at + 8].try_into().expect("8 bytes"));
    Tail::Signed { stay: number(0), number: number(8) }
}

/// One sender's stay that has shown itself alive, and what was taken from it.
struct Alive {
    stay: u64,
    /// Nothing numbered below this counts: it was said before they showed they are here.
    from: u64,
    newest: u64,
    taken: BTreeSet<u64>,
}

impl Alive {
    /// True the first time a number is seen, if it is not too old.
    fn take(&mut self, number: u64) -> bool {
        if number < self.from || number.saturating_add(LATE) <= self.newest || !self.taken.insert(number) {
            return false;
        }
        self.newest = self.newest.max(number);
        while self.taken.first().is_some_and(|oldest| oldest.saturating_add(LATE) <= self.newest) {
            self.taken.pop_first();
        }
        true
    }
}

struct Held<T> {
    since: Instant,
    /// (number, size, the message)
    items: Vec<(u64, usize, T)>,
}

/// What to do with a signed message.
#[derive(Debug, PartialEq)]
pub enum Verdict<T> {
    /// Hear it now.
    Now(T),
    /// Its sender has not shown they are here: it waits (a ping of ours will ask them).
    Waits,
    /// Heard before, too old, or no room left to keep it.
    No,
}

/// Everyone who signs in one room, as this app hears them. `T` is a message being kept.
pub struct Heard<T> {
    alive: HashMap<PublicKey, Alive>,
    held: HashMap<(PublicKey, u64), Held<T>>,
    held_bytes: usize,
}

impl<T> Default for Heard<T> {
    fn default() -> Self {
        Self { alive: HashMap::new(), held: HashMap::new(), held_bytes: 0 }
    }
}

impl<T> Heard<T> {
    /// A signed message of `size` bytes: is it heard now?
    pub fn hear(&mut self, from: PublicKey, stay: u64, number: u64, size: usize, message: T, now: Instant) -> Verdict<T> {
        if let Some(alive) = self.alive.get_mut(&from).filter(|a| a.stay == stay) {
            return if alive.take(number) { Verdict::Now(message) } else { Verdict::No };
        }
        let room_left = self.held_bytes + size <= HELD_BYTES;
        let known = self.held.contains_key(&(from, stay));
        if !room_left || (!known && self.held.len() >= HELD_STAYS) {
            return Verdict::No;
        }
        let held = self.held.entry((from, stay)).or_insert_with(|| Held { since: now, items: Vec::new() });
        if held.items.len() >= HELD_EACH || held.items.iter().any(|(n, _, _)| *n == number) {
            return Verdict::No;
        }
        held.items.push((number, size, message));
        self.held_bytes += size;
        Verdict::Waits
    }

    /// `from` answered a ping we sent a moment ago, in a signed message with this stay and
    /// number: they are here now. `None` when that very answer was heard before; otherwise
    /// what was waiting for it, in the order it was said.
    pub fn here_now(&mut self, from: PublicKey, stay: u64, number: u64) -> Option<Vec<T>> {
        if let Some(alive) = self.alive.get_mut(&from).filter(|a| a.stay == stay) {
            return alive.take(number).then(Vec::new);
        }
        let mut alive = Alive { stay, from: number.saturating_sub(JUST_BEFORE), newest: number, taken: BTreeSet::from([number]) };
        let mut waiting = self.held.remove(&(from, stay)).map(|held| held.items).unwrap_or_default();
        // Any other stay of theirs is over: they are in this one.
        let over: Vec<(PublicKey, u64)> = self.held.keys().filter(|(who, _)| *who == from).copied().collect();
        for key in over {
            if let Some(held) = self.held.remove(&key) {
                self.held_bytes -= held.items.iter().map(|(_, size, _)| size).sum::<usize>();
            }
        }
        self.held_bytes -= waiting.iter().map(|(_, size, _)| size).sum::<usize>();
        waiting.sort_by_key(|(number, _, _)| *number);
        let heard = waiting.into_iter().filter_map(|(number, _, message)| alive.take(number).then_some(message)).collect();
        self.alive.insert(from, alive);
        Some(heard)
    }

    /// They left, or their place in the room is gone: nothing is kept of them. To be heard
    /// again they show that they are here again.
    pub fn forget(&mut self, from: &PublicKey) {
        self.alive.remove(from);
        let theirs: Vec<(PublicKey, u64)> = self.held.keys().filter(|(who, _)| who == from).copied().collect();
        for key in theirs {
            if let Some(held) = self.held.remove(&key) {
                self.held_bytes -= held.items.iter().map(|(_, size, _)| size).sum::<usize>();
            }
        }
    }

    /// Whether this sender has shown they are here, in the stay we hear them in.
    pub fn is_here(&self, from: &PublicKey) -> bool {
        self.alive.contains_key(from)
    }

    /// Whether anything waits for its sender to show they are here.
    pub fn anything_waits(&self) -> bool {
        !self.held.is_empty()
    }

    /// Let go of what has waited too long.
    pub fn tidy(&mut self, now: Instant) {
        let mut freed = 0;
        self.held.retain(|_, held| {
            let keep = now.saturating_duration_since(held.since) < HELD_FOR;
            if !keep {
                freed += held.items.iter().map(|(_, size, _)| size).sum::<usize>();
            }
            keep
        });
        self.held_bytes -= freed;
    }
}

/// The people whose Lamma signs. Once someone's app has signed, nothing unsigned is taken
/// in their name again: in any room, and (kept with the friend) after a restart.
#[derive(Debug, Default)]
pub struct Signers(Mutex<HashSet<PublicKey>>);

impl Signers {
    /// Friends known from earlier evenings to sign.
    pub fn remember(&self, ids: &[String]) {
        self.0.lock().unwrap().extend(ids.iter().filter_map(|id| id.parse::<PublicKey>().ok()));
    }

    pub(crate) fn note(&self, id: PublicKey) {
        self.0.lock().unwrap().insert(id);
    }

    pub(crate) fn signs(&self, id: &PublicKey) -> bool {
        self.0.lock().unwrap().contains(id)
    }

    /// Whether this person's Lamma has signed what it says.
    pub fn knows(&self, id: &str) -> bool {
        id.parse::<PublicKey>().is_ok_and(|id| self.signs(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> SecretKey {
        SecretKey::from_bytes(&[n; 32])
    }

    const ROOM: [u8; 32] = [3; 32];

    #[test]
    fn a_signature_is_only_its_senders_and_only_for_this_message_in_this_room() {
        let (karim, other) = (key(1), key(2));
        let message = b"what Karim said".to_vec();
        let mut signed = message.clone();
        sign(&karim, &ROOM, &mut signed, 77, 5);
        assert_eq!(signed.len(), message.len() + TAIL);
        assert_eq!(&signed[..message.len()], &message[..], "the message itself is as it was");

        assert_eq!(read(&karim.public(), &ROOM, &signed, message.len()), Tail::Signed { stay: 77, number: 5 });
        // Someone else's name on it, another room, or one changed letter: not Karim's.
        assert_eq!(read(&other.public(), &ROOM, &signed, message.len()), Tail::Wrong);
        assert_eq!(read(&karim.public(), &[4; 32], &signed, message.len()), Tail::Wrong);
        for at in [0, message.len() - 1, message.len(), message.len() + 9, signed.len() - 1] {
            let mut changed = signed.clone();
            changed[at] ^= 1;
            assert_eq!(read(&karim.public(), &ROOM, &changed, message.len()), Tail::Wrong, "byte {at} was changed");
        }
        // Signed by someone else in Karim's name.
        let mut forged = message.clone();
        sign(&other, &ROOM, &mut forged, 77, 5);
        assert_eq!(read(&karim.public(), &ROOM, &forged, message.len()), Tail::Wrong);

        // An app from before signing sends nothing after the message.
        assert_eq!(read(&karim.public(), &ROOM, &message, message.len()), Tail::Unsigned);
        assert_eq!(read(&karim.public(), &ROOM, &signed[..message.len() + 20], message.len()), Tail::Unsigned);
        assert_eq!(read(&karim.public(), &ROOM, &message, message.len() + 1), Tail::Wrong);

        // A later Lamma may put more between the number and the signature: still read.
        let mut longer = message.clone();
        longer.extend_from_slice(&77u64.to_le_bytes());
        longer.extend_from_slice(&6u64.to_le_bytes());
        longer.extend_from_slice(b"something new");
        let signature = karim.sign(&what_is_signed(&ROOM, &longer));
        longer.extend_from_slice(&signature.to_bytes());
        assert_eq!(read(&karim.public(), &ROOM, &longer, message.len()), Tail::Signed { stay: 77, number: 6 });
    }

    #[test]
    fn a_message_is_heard_once_and_only_while_its_sender_is_here() {
        let karim = key(1).public();
        let now = Instant::now();
        let mut heard: Heard<&str> = Heard::default();

        // Before Karim has answered a ping, what he says waits.
        assert_eq!(heard.hear(karim, 77, 1, 10, "hello", now), Verdict::Waits);
        assert_eq!(heard.hear(karim, 77, 3, 10, "third", now), Verdict::Waits);
        assert_eq!(heard.hear(karim, 77, 2, 10, "second", now), Verdict::Waits);
        assert_eq!(heard.hear(karim, 77, 2, 10, "second again", now), Verdict::No);
        assert!(heard.anything_waits() && !heard.is_here(&karim));

        // His answer (message 4 of the stay) shows he is here: the three are heard, in order.
        assert_eq!(heard.here_now(karim, 77, 4), Some(vec!["hello", "second", "third"]));
        assert!(heard.is_here(&karim) && !heard.anything_waits());
        assert_eq!(heard.held_bytes, 0);

        // From now on he is heard at once, and each message once.
        assert_eq!(heard.hear(karim, 77, 5, 10, "play", now), Verdict::Now("play"));
        assert_eq!(heard.hear(karim, 77, 5, 10, "play", now), Verdict::No, "the same message sent again");
        assert_eq!(heard.hear(karim, 77, 2, 10, "second", now), Verdict::No);
        assert_eq!(heard.here_now(karim, 77, 4), None, "the same answer sent again");
        // A little out of order is fine.
        assert_eq!(heard.hear(karim, 77, 9, 10, "nine", now), Verdict::Now("nine"));
        assert_eq!(heard.hear(karim, 77, 7, 10, "seven", now), Verdict::Now("seven"));

        // What he said on another evening (another stay) is kept by someone and sent again:
        // it waits for an answer that never comes, and is let go.
        assert_eq!(heard.hear(karim, 11, 40, 10, "pause, from last week", now), Verdict::Waits);
        heard.tidy(now + HELD_FOR + Duration::from_secs(1));
        assert!(!heard.anything_waits());
        assert_eq!(heard.held_bytes, 0);

        // Karim closes Lamma and comes back: a new stay, heard once he answers in it.
        assert_eq!(heard.hear(karim, 99, 1, 10, "back", now), Verdict::Waits);
        assert_eq!(heard.hear(karim, 11, 41, 10, "from last week", now), Verdict::Waits);
        assert_eq!(heard.here_now(karim, 99, 2), Some(vec!["back"]));
        assert!(!heard.anything_waits(), "the other stay is over");
        assert_eq!(heard.held_bytes, 0);
        // And nothing from the stay before counts any more.
        assert_eq!(heard.hear(karim, 77, 10, 10, "ten", now), Verdict::Waits);
    }

    #[test]
    fn what_was_said_long_before_someone_showed_up_does_not_count() {
        let karim = key(1).public();
        let now = Instant::now();
        let mut heard: Heard<u64> = Heard::default();
        // We came into the room when Karim was at message 5000 of his stay.
        assert_eq!(heard.here_now(karim, 77, 5000), Some(vec![]));
        assert_eq!(heard.hear(karim, 77, 5000 - JUST_BEFORE, 1, 1, now), Verdict::Now(1), "said just before his answer");
        assert_eq!(heard.hear(karim, 77, 5000 - JUST_BEFORE - 1, 1, 2, now), Verdict::No, "said before we were here");
        assert_eq!(heard.hear(karim, 77, 12, 1, 3, now), Verdict::No);
        // Far later, an old number that was never seen is too old as well.
        assert_eq!(heard.hear(karim, 77, 5000 + 2 * LATE, 1, 4, now), Verdict::Now(4));
        assert_eq!(heard.hear(karim, 77, 5000 + LATE, 1, 5, now), Verdict::No);
        assert_eq!(heard.hear(karim, 77, 5000 + LATE + 1, 1, 6, now), Verdict::Now(6));
        assert!(heard.alive[&karim].taken.len() <= LATE as usize + 1, "what is remembered stays small");
    }

    #[test]
    fn only_so_much_is_kept_for_people_who_have_not_shown_up() {
        let now = Instant::now();
        let mut heard: Heard<()> = Heard::default();
        let karim = key(1).public();
        for number in 0..HELD_EACH as u64 {
            assert_eq!(heard.hear(karim, 1, number, 100, (), now), Verdict::Waits);
        }
        assert_eq!(heard.hear(karim, 1, 100_000, 100, (), now), Verdict::No, "one sender's share is full");
        // Many senders (or one with many keys): only so many are kept at all.
        for n in 2..=250u8 {
            let _ = heard.hear(key(n).public(), 1, 1, 100, (), now);
        }
        assert_eq!(heard.held.len(), HELD_STAYS);
        // And only so many bytes.
        let mut heard: Heard<()> = Heard::default();
        assert_eq!(heard.hear(karim, 1, 1, HELD_BYTES, (), now), Verdict::Waits);
        assert_eq!(heard.hear(karim, 1, 2, 1, (), now), Verdict::No);
        // None of it stops someone from being heard once they answer.
        assert_eq!(heard.here_now(key(9).public(), 5, 1), Some(vec![]));
        assert_eq!(heard.hear(key(9).public(), 5, 2, 10, (), now), Verdict::Now(()));
    }

    #[test]
    fn who_signs_is_remembered() {
        let signers = Signers::default();
        let (karim, lina) = (key(1).public(), key(2).public());
        assert!(!signers.signs(&karim));
        signers.note(karim);
        signers.remember(&[lina.to_string(), "not an id".into()]);
        assert!(signers.signs(&karim) && signers.knows(&lina.to_string()) && !signers.knows("not an id"));
        assert!(!signers.knows(&key(3).public().to_string()));
    }
}
