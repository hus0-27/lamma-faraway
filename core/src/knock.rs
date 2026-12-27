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
}

/// Largest knock or answer (watch lists can be a few hundred entries).
const MAX_BYTES: usize = 1024 * 1024;
/// A friend's Lamma knocks about twice a minute, and once more for each change to a shared
/// list. Each friend is answered this many times in a row, and once more every few seconds:
/// a knock can carry a megabyte of lists, and one that never stops is not taken in each time.
const KNOCKS_AT_ONCE: f32 = 12.0;
const ONE_MORE_KNOCK_EVERY: Duration = Duration::from_secs(3);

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
}

impl FriendShare {
    pub fn set_friends(&self, ids: &[String]) {
        let friends: HashSet<EndpointId> = ids.iter().filter_map(|id| id.parse().ok()).collect();
        self.answered.lock().unwrap().retain(|id, _| friends.contains(id));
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
        let status = self.share.status.lock().unwrap().clone();
        let (true, Some(status)) = (known, status) else {
            connection.close(1u32.into(), b"not now");
            return Ok(());
        };
        if !self.share.answers(remote, Instant::now()) {
            connection.close(1u32.into(), b"not now");
            return Ok(());
        }
        if let Ok((mut send, mut recv)) = connection.accept_bi().await {
            let asked = tokio::time::timeout(Duration::from_secs(8), recv.read_to_end(MAX_BYTES)).await;
            if let Ok(Ok(bytes)) = asked {
                let from = remote.to_string();
                let answer = match postcard::from_bytes::<Knock>(&bytes) {
                    Ok(Knock::Invite { film, invite }) => {
                        self.out.emit(NetEvent::Invited { from, film: film.chars().take(200).collect(), invite });
                        postcard::to_stdvec(&status)
                    }
                    Ok(Knock::Hello) => {
                        self.out.emit(NetEvent::Knocked { from });
                        postcard::to_stdvec(&status)
                    }
                    Ok(Knock::Lists { lists }) => {
                        let ours = self.share.lists_for(&from);
                        self.out.emit(NetEvent::Knocked { from: from.clone() });
                        if !lists.is_empty() {
                            self.out.emit(NetEvent::Lists { from, lists });
                        }
                        postcard::to_stdvec(&(status, ours))
                    }
                    Err(_) => return Ok(()),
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
    let ask = match invite {
        Some((film, invite)) => Knock::Invite { film, invite },
        None if with_lists => Knock::Lists { lists },
        None => Knock::Hello,
    };
    let exchange = async {
        let connection = endpoint.connect(friend, ALPN).await.ok()?;
        let (mut send, mut recv) = connection.open_bi().await.ok()?;
        send.write_all(&postcard::to_stdvec(&ask).ok()?).await.ok()?;
        send.finish().ok()?;
        let bytes = recv.read_to_end(MAX_BYTES).await.ok()?;
        connection.close(0u32.into(), b"thanks");
        if with_lists {
            postcard::from_bytes::<(Status, Vec<WatchList>)>(&bytes).ok()
        } else {
            postcard::from_bytes::<Status>(&bytes).ok().map(|s| (s, Vec::new()))
        }
    };
    tokio::time::timeout(Duration::from_secs(12), exchange).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
