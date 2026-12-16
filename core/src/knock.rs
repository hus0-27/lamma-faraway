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
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Who may knock, and what they are told.
#[derive(Debug, Default)]
pub struct FriendShare {
    pub friends: Mutex<HashSet<EndpointId>>,
    /// `None` while you don't want friends to see you: knocks then get no answer.
    pub status: Mutex<Option<Status>>,
    /// Every watch list, to hand each friend the ones they're in.
    pub lists: Mutex<Vec<WatchList>>,
}

impl FriendShare {
    pub fn set_friends(&self, ids: &[String]) {
        *self.friends.lock().unwrap() = ids.iter().filter_map(|id| id.parse().ok()).collect();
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
