//! Knocking on a friend's door: is their Lamma open, are they in a room, and "come and watch".
//!
//! No server of ours: each app dials its friends directly by their lasting id, the same way
//! rooms connect. Only friends are answered (people you have watched with), and only while
//! you let them see you. Nothing is stored or passed on.

use crate::net::{NetEvent, Out};
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler};
use iroh::{Endpoint, EndpointId};
use crate::lists::WatchList;
use crate::tonight::{self, Evening};
use lamma_design::identity::Identity;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ALPN: &[u8] = b"lamma/friend/1";

/// What a friend sees of you.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Status {
    pub name: String,
    pub identity: Identity,
    pub room: Option<RoomPeek>,
}

/// The room you are in, for a friend: the film, who is there, and the code to come in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoomPeek {
    pub film: String,
    pub people: Vec<String>,
    pub invite: String,
}

#[derive(Serialize, Deserialize)]
enum Knock {
    Hello,
    Invite { film: String, invite: String },
    /// Hello, with the watch lists we share; the answer brings theirs.
    Lists { lists: Vec<WatchList> },
    /// The evenings we share (`tonight::pack`); the answer brings theirs, packed the same way.
    /// A knock of its own: a Lamma older than 0.4 doesn't answer it at all.
    Tonight { evenings: String },
}

/// Largest knock or answer (watch lists can be a few hundred entries).
const MAX_BYTES: usize = 1024 * 1024;
/// A friend's Lamma knocks about twice a minute, and once more for each change to a shared
/// list. Each friend is answered this many times in a row, and once more every few seconds:
/// a knock can carry a megabyte of lists, and one that never stops is not taken in each time.
const KNOCKS_AT_ONCE: f32 = 12.0;
const ONE_MORE_KNOCK_EVERY: Duration = Duration::from_secs(3);
/// Room for the lists in one knock or answer; the rest is for the greeting itself.
const LISTS_BYTES: usize = MAX_BYTES - 64 * 1024;

/// The lists that go into one knock or answer: all of them, nearly always. If they would
/// make it larger than a friend's Lamma takes (a list grown very large), the smaller ones
/// go and the others wait, so that friends still find each other.
fn fitting(lists: Vec<WatchList>, room: usize) -> Vec<WatchList> {
    let size = |list: &WatchList| postcard::to_stdvec(list).map_or(usize::MAX, |bytes| bytes.len());
    let sizes: Vec<usize> = lists.iter().map(size).collect();
    if sizes.iter().fold(0usize, |sum, size| sum.saturating_add(*size)) <= room {
        return lists;
    }
    let mut smallest_first: Vec<usize> = (0..lists.len()).collect();
    smallest_first.sort_by_key(|at| sizes[*at]);
    let mut left = room;
    let mut going = vec![false; lists.len()];
    for at in smallest_first {
        if sizes[at] > left {
            break;
        }
        left -= sizes[at];
        going[at] = true;
    }
    lists.into_iter().zip(going).filter_map(|(list, goes)| goes.then_some(list)).collect()
}

/// Who may knock, and what they are told.
#[derive(Debug, Default)]
pub struct FriendShare {
    pub friends: Mutex<HashSet<EndpointId>>,
    /// `None` while you don't want friends to see you: knocks then get no answer.
    pub status: Mutex<Option<Status>>,
    /// Every watch list, to hand each friend the ones they're in.
    pub lists: Mutex<Vec<WatchList>>,
    /// How many more knocks each friend is answered right now, and as of when.
    answered: Mutex<HashMap<EndpointId, (f32, Instant)>>,
    /// Every evening, to tell each person in it.
    pub evenings: Mutex<Vec<Evening>>,
}

impl FriendShare {
    pub fn set_friends(&self, ids: &[String]) {
        let friends: HashSet<EndpointId> = ids.iter().filter_map(|id| id.parse().ok()).collect();
        self.answered.lock().unwrap().retain(|id, _| friends.contains(id) || self.evenings_for(&id.to_string()).is_some());
        *self.friends.lock().unwrap() = friends;
    }
    /// Whether this friend's knock is answered now (see `KNOCKS_AT_ONCE`).
    pub fn answers(&self, friend: EndpointId, now: Instant) -> bool {
        let mut answered = self.answered.lock().unwrap();
        let (left, as_of) = answered.entry(friend).or_insert((KNOCKS_AT_ONCE, now));
        *left = (*left + now.saturating_duration_since(*as_of).as_secs_f32() / ONE_MORE_KNOCK_EVERY.as_secs_f32()).min(KNOCKS_AT_ONCE);
        *as_of = now;
        if *left < 1.0 {
            return false;
        }
        *left -= 1.0;
        true
    }
    pub fn set_status(&self, status: Option<Status>) {
        *self.status.lock().unwrap() = status;
    }
    pub fn set_lists(&self, lists: Vec<WatchList>) {
        *self.lists.lock().unwrap() = lists;
    }
    pub fn set_evenings(&self, evenings: Vec<Evening>) {
        *self.evenings.lock().unwrap() = evenings;
    }
    /// The evenings this person is in, as they travel; `None`: they are in none.
    pub fn evenings_for(&self, person: &str) -> Option<String> {
        let theirs: Vec<Evening> = self.evenings.lock().unwrap().iter().filter(|e| e.person(person).is_some()).cloned().collect();
        (!theirs.is_empty()).then(|| tonight::pack(&theirs))
    }
    /// The lists this friend is in.
    pub fn lists_for(&self, friend: &str) -> Vec<WatchList> {
        self.lists.lock().unwrap().iter().filter(|l| l.members.iter().any(|p| p.id == friend)).cloned().collect()
    }
}

#[derive(Clone)]
pub(crate) struct Door {
    pub(crate) share: Arc<FriendShare>,
    pub(crate) out: Arc<Out>,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Door")
    }
}

impl ProtocolHandler for Door {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let remote = connection.remote_id();
        let known = self.share.friends.lock().unwrap().contains(&remote);
        let status = self.share.status.lock().unwrap().clone().filter(|_| known);
        // Someone we share an evening with is told about it, friend or not, and also while
        // friends can't see us: we said yes to that evening.
        if status.is_none() && self.share.evenings_for(&remote.to_string()).is_none() {
            connection.close(1u32.into(), b"not now");
            return Ok(());
        }
        if !self.share.answers(remote, Instant::now()) {
            connection.close(1u32.into(), b"not now");
            return Ok(());
        }
        if let Ok((mut send, mut recv)) = connection.accept_bi().await {
            let asked = tokio::time::timeout(Duration::from_secs(8), recv.read_to_end(MAX_BYTES)).await;
            if let Ok(Ok(bytes)) = asked {
                let from = remote.to_string();
                let knock = postcard::from_bytes::<Knock>(&bytes);
                if let Ok(Knock::Tonight { evenings }) = knock {
                    let ours = self.share.evenings_for(&from).unwrap_or_else(|| tonight::pack(&[]));
                    self.out.emit(NetEvent::Tonight { from, evenings: Some(evenings) });
                    let _ = send.write_all(ours.as_bytes()).await;
                    let _ = send.finish();
                    let _ = tokio::time::timeout(Duration::from_secs(3), connection.closed()).await;
                    return Ok(());
                }
                let Some(status) = status else { return Ok(()) };
                let answer = match knock {
                    Ok(Knock::Invite { film, invite }) => {
                        self.out.emit(NetEvent::Invited { from, film: film.chars().take(200).collect(), invite });
                        postcard::to_stdvec(&status)
                    }
                    Ok(Knock::Hello) => {
                        self.out.emit(NetEvent::Knocked { from });
                        postcard::to_stdvec(&status)
                    }
                    Ok(Knock::Lists { lists }) => {
                        let ours = fitting(self.share.lists_for(&from), LISTS_BYTES);
                        self.out.emit(NetEvent::Knocked { from: from.clone() });
                        if !lists.is_empty() {
                            self.out.emit(NetEvent::Lists { from, lists });
                        }
                        postcard::to_stdvec(&(status, ours))
                    }
                    Ok(Knock::Tonight { .. }) | Err(_) => return Ok(()),
                };
                if let Ok(answer) = answer {
                    let _ = send.write_all(&answer).await;
                }
                let _ = send.finish();
                // Let the answer leave before the connection goes.
                let _ = tokio::time::timeout(Duration::from_secs(3), connection.closed()).await;
            }
        }
        Ok(())
    }
}

/// Knock on one friend's door; with `invite`, ask them over as well; with `lists`, bring the
/// watch lists you share. Their answer (and their copies of those lists), or `None` when they
/// can't be reached or don't answer.
pub async fn knock(endpoint: &Endpoint, friend: EndpointId, invite: Option<(String, String)>, lists: Vec<WatchList>) -> Option<(Status, Vec<WatchList>)> {
    let with_lists = invite.is_none() && !lists.is_empty();
    let lists = fitting(lists, LISTS_BYTES);
    let ask = match invite {
        Some((film, invite)) => Knock::Invite { film, invite },
        None if with_lists => Knock::Lists { lists },
        None => Knock::Hello,
    };
    let bytes = exchange(endpoint, friend, &ask).await?;
    if with_lists {
        postcard::from_bytes::<(Status, Vec<WatchList>)>(&bytes).ok()
    } else {
        postcard::from_bytes::<Status>(&bytes).ok().map(|s| (s, Vec::new()))
    }
}

/// Tell someone about the evenings we share; their own word on them, or `None` when they
/// can't be reached or their Lamma is too old to answer.
pub async fn tell_evenings(endpoint: &Endpoint, person: EndpointId, evenings: String) -> Option<String> {
    let bytes = exchange(endpoint, person, &Knock::Tonight { evenings }).await?;
    String::from_utf8(bytes).ok().filter(|answer| !answer.is_empty())
}

async fn exchange(endpoint: &Endpoint, friend: EndpointId, ask: &Knock) -> Option<Vec<u8>> {
    let exchange = async {
        let connection = endpoint.connect(friend, ALPN).await.ok()?;
        let (mut send, mut recv) = connection.open_bi().await.ok()?;
        send.write_all(&postcard::to_stdvec(ask).ok()?).await.ok()?;
        send.finish().ok()?;
        let bytes = recv.read_to_end(MAX_BYTES).await.ok()?;
        connection.close(0u32.into(), b"thanks");
        Some(bytes)
    };
    tokio::time::timeout(Duration::from_secs(12), exchange).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever bytes come through a friend's door, as a knock or as an answer, reading them
    /// brings nothing down. Real ones with bytes changed, cut short or grown, and plain
    /// noise; the same ones every run.
    #[test]
    fn odd_knocks_and_answers_are_read_or_left() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut roll = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let list = WatchList { id: "l1".into(), name: "Friday".into(), name_at: 5, members: Vec::new(), left: Vec::new(), entries: Vec::new(), has: Default::default() };
        let status = Status { name: "Ana".into(), identity: Default::default(), room: Some(RoomPeek { film: "Some Film".into(), people: vec!["Ben".into()], invite: "abcd".into() }) };
        let real = [
            postcard::to_stdvec(&Knock::Hello).unwrap(),
            postcard::to_stdvec(&Knock::Invite { film: "Some Film".into(), invite: "abcd".into() }).unwrap(),
            postcard::to_stdvec(&Knock::Lists { lists: vec![list.clone(), list.clone()] }).unwrap(),
            postcard::to_stdvec(&status).unwrap(),
            postcard::to_stdvec(&(status, vec![list])).unwrap(),
        ];
        let mut read = 0;
        for round in 0..60_000 {
            let mut bytes: Vec<u8> = if round % 5 == 0 { (0..roll() % 200).map(|_| roll() as u8).collect() } else { real[roll() % real.len()].clone() };
            for _ in 0..roll() % 4 {
                match roll() % 3 {
                    0 if !bytes.is_empty() => {
                        let at = roll() % bytes.len();
                        bytes[at] = roll() as u8;
                    }
                    1 => bytes.truncate(roll() % (bytes.len() + 1)),
                    _ => bytes.extend((0..roll() % 40).map(|_| roll() as u8)),
                }
            }
            read += usize::from(postcard::from_bytes::<Knock>(&bytes).is_ok());
            read += usize::from(postcard::from_bytes::<(Status, Vec<WatchList>)>(&bytes).is_ok());
            read += usize::from(postcard::from_bytes::<Status>(&bytes).is_ok());
        }
        assert!(read > 10_000, "only {read} were read at all");
    }

    /// A friend's app that knocks a thousand times in a second is answered twelve times, and
    /// then once every three seconds. The usual knock, twice a minute, is always answered.
    #[test]
    fn a_friend_who_knocks_without_end_is_answered_only_so_often() {
        let share = FriendShare::default();
        let friend = iroh::SecretKey::from_bytes(&[5; 32]).public();
        let start = Instant::now();
        let answered = (0..1000u64).filter(|ms| share.answers(friend, start + Duration::from_millis(*ms))).count();
        assert_eq!(answered, 12);
        assert!(!share.answers(friend, start + Duration::from_secs(2)));
        assert!(share.answers(friend, start + Duration::from_secs(5)));

        let usual = FriendShare::default();
        assert!((0..1000u64).all(|round| usual.answers(friend, start + Duration::from_secs(30 * round))));
    }

    /// A list grown too large for one knock does not keep friends from finding each other:
    /// the knock goes with the lists that fit, in the order they were.
    #[test]
    fn a_knock_goes_even_when_a_list_has_grown_too_large() {
        let list = |id: &str, letters: usize| {
            let mut list = WatchList::new(id.into(), "Us", Vec::new(), 1);
            list.name = "n".repeat(letters);
            list
        };
        let all = vec![list("small", 100), list("huge", 2 * MAX_BYTES), list("middling", 300_000), list("large", 600_000)];
        let ids = |lists: &[WatchList]| lists.iter().map(|l| l.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&fitting(all[..1].to_vec(), LISTS_BYTES)), ["small"]);
        let going = fitting(all.clone(), LISTS_BYTES);
        assert_eq!(ids(&going), ["small", "middling", "large"]);
        assert!(postcard::to_stdvec(&Knock::Lists { lists: going }).unwrap().len() < MAX_BYTES);
        assert_eq!(ids(&fitting(all, 400_000)), ["small", "middling"]);
    }

    /// What a friend's older Lamma knows of a knock.
    #[derive(Deserialize, Debug, PartialEq)]
    enum OldKnock {
        Hello,
        Invite { film: String, invite: String },
        Lists { lists: Vec<WatchList> },
    }

    #[test]
    fn friends_on_an_older_lamma_still_understand_the_other_knocks() {
        let read = |knock: &Knock| postcard::from_bytes::<OldKnock>(&postcard::to_stdvec(knock).unwrap());
        assert_eq!(read(&Knock::Hello).unwrap(), OldKnock::Hello);
        assert_eq!(read(&Knock::Invite { film: "a".into(), invite: "b".into() }).unwrap(), OldKnock::Invite { film: "a".into(), invite: "b".into() });
        assert_eq!(read(&Knock::Lists { lists: Vec::new() }).unwrap(), OldKnock::Lists { lists: Vec::new() });
        assert!(read(&Knock::Tonight { evenings: "[]".into() }).is_err(), "and leave this one alone");
    }
}
