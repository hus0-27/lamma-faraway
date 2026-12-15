//! Rooms: a small peer-to-peer group with no server of our own.
//!
//! Each app is an iroh endpoint. A room is a gossip topic; the invite code
//! carries the topic and the address of whoever shared it. Everything a room
//! member sends (presence, chat, reactions) is broadcast to the whole room.
//!
//! The network runs on its own thread. The UI talks to it through `Net`:
//! commands go in, events come out, and `wake` is called so the UI repaints.

use bytes::Bytes;
use iroh::address_lookup::memory::MemoryLookup;
use iroh::endpoint::presets;
use iroh::protocol::Router;
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey};
use iroh_gossip::{ALPN, Event, Gossip, GossipSender, TopicId};
use n0_future::StreamExt;
use serde::{Deserialize, Serialize};
use crate::fetch::{self, Download, FileServer, FileShare};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// What room members say to each other.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Body {
    /// Sent about once a second: who I am and where I am in the movie.
    Presence {
        name: String,
        position: Option<f64>,
        paused: bool,
        /// The video this member has open, if any.
        file: Option<FileInfo>,
        /// Pressed "I'm ready" in the lobby.
        ready: bool,
        /// Past the lobby and in the movie.
        watching: bool,
        /// The character, colour and face this member picked, and when.
        identity: lamma_design::identity::Identity,
        since_ms: u64,
    },
    Chat {
        /// Chosen by the sender, so every member files the message under the same id.
        id: u64,
        /// The sender's lasting id on their own computer (not the room id).
        author: String,
        text: String,
        movie_time: f64,
        /// When it was sent, Unix seconds.
        at: i64,
    },
    Reaction { sticker: Sticker },
    /// A reaction pinned to a second of the film.
    Moment { id: u64, at: f64, sticker: Sticker },
    Ping,
    Pong { to: EndpointId, ping: u64 },
    Bye,
    /// Play, pause and seek apply to the whole room.
    Play,
    Pause,
    Seek { position: f64 },
    /// Someone pressed "Sync now": whoever is ahead waits for the others.
    SyncNow,
    /// Everyone in the lobby is ready: count down, then play from here.
    Start { position: f64 },
    /// The movie's details, looked up by a member who has a TMDB key.
    Movie(crate::tmdb::MovieCard),
    /// One piece of a shared subtitle file (see `subs`).
    Subtitle { id: u64, name: String, index: u16, total: u16, data: Vec<u8> },
    /// The room's shared settings, sent whenever someone changes one.
    Settings(crate::settings::RoomSettings),
    /// The series or anime episode being watched, looked up by a member.
    Show(crate::tmdb::ShowCard),
    /// Where this show's opening titles are, marked by a member.
    Intro { start: f64, length: f64 },
    /// "Skip intro": a seek that also puts the button away for everyone.
    SkipIntro { position: f64 },
    /// Someone moved the room on to another episode (numbered as their file names it).
    NextEpisode { season: u32, episode: u32 },
    /// Who started this room: they wear the crown, also after everyone rejoins.
    Host { id: String },
    /// I am leaving the room: this is where I stopped in the film.
    LastPlace { at: f64 },
    /// Where everyone last left this film, for a newcomer who was not there:
    /// (member id, name, character, film time, unix time).
    LastPlaces { places: Vec<(String, String, lamma_design::identity::Identity, f64, i64)> },
    /// The room starts (or continues) from here when everyone is ready.
    StartAt { position: f64 },
}

/// A reaction sent over the film: the sender's character doing one of its
/// twelve reactions, or an emoji.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Sticker {
    Character(lamma_design::identity::Reaction),
    Emoji(String),
}

/// Enough about a member's video file to tell whether it matches ours.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub fingerprint: String,
    pub duration: f64,
    /// Set while this member is still fetching the file from friends: the
    /// percentage that has arrived. `None` means they have the whole file.
    pub fetching: Option<u8>,
    /// Whether this member lets room members fetch the file from them.
    pub sharing: bool,
}

#[derive(Serialize, Deserialize)]
struct Wire {
    from: EndpointId,
    /// Makes every message unique; gossip drops exact duplicates.
    nonce: u64,
    body: Body,
}

#[derive(Serialize, Deserialize)]
struct Ticket {
    topic: TopicId,
    peers: Vec<EndpointAddr>,
}

/// The code to come back to a room later: the room itself, and everyone who was in it
/// (found again by their lasting ids). Whoever is there first waits for the rest.
pub fn rejoin_code(invite: &str, members: &[String]) -> Option<String> {
    let mut ticket = Ticket::decode(invite).ok()?;
    for id in members.iter().filter_map(|m| m.parse::<EndpointId>().ok()) {
        if !ticket.peers.iter().any(|p| p.id == id) {
            ticket.peers.push(EndpointAddr::new(id));
        }
    }
    Some(ticket.encode())
}

impl Ticket {
    fn encode(&self) -> String {
        let bytes = postcard::to_stdvec(self).expect("ticket encodes");
        data_encoding::BASE32_NOPAD.encode(&bytes).to_ascii_lowercase()
    }

    fn decode(text: &str) -> Result<Self, String> {
        let clean: String = text.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let bytes = data_encoding::BASE32_NOPAD
            .decode(clean.to_ascii_uppercase().as_bytes())
            .map_err(|_| "That invite code is not valid.".to_string())?;
        postcard::from_bytes(&bytes).map_err(|_| "That invite code is not valid.".to_string())
    }
}

pub enum Cmd {
    /// Create a room (`invite: None`) or join one.
    Open { invite: Option<String> },
    Send(Body),
    /// Fetch a movie file from the room members listed in `providers`.
    Fetch { download: Arc<Download>, providers: Arc<Mutex<Vec<EndpointId>>> },
    Leave,
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum NetEvent {
    /// We are in a room. `invite` is the code others can join with.
    Joined { me: String, invite: String },
    /// A direct link to another member came up; a good moment to say hello.
    Linked,
    Message { from: String, body: Body, at: Instant },
    /// Round-trip time to a member, in milliseconds.
    Rtt { peer: String, ms: f32 },
    Error(String),
    Left,
}

pub struct Net {
    cmd: mpsc::UnboundedSender<Cmd>,
    pub events: std_mpsc::Receiver<NetEvent>,
    /// What we are willing to send to friends who fetch the movie from us.
    pub share: Arc<FileShare>,
}

impl Net {
    /// `key`: this person's lasting network key, so friends can find them again in a
    /// room they shared before. `None` makes a new one for this run.
    pub fn start(wake: impl Fn() + Send + Sync + 'static, key: Option<[u8; 32]>) -> Self {
        let (cmd, cmd_rx) = mpsc::unbounded_channel();
        let (ev_tx, events) = std_mpsc::channel();
        let share = Arc::new(FileShare::default());
        let served = share.clone();
        std::thread::Builder::new()
            .name("lamma-net".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime");
                let out = Out { tx: ev_tx, wake: Box::new(wake) };
                runtime.block_on(run(cmd_rx, out, served, key));
            })
            .expect("network thread");
        Self { cmd, events, share }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.cmd.send(cmd);
    }
}

struct Out {
    tx: std_mpsc::Sender<NetEvent>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Out {
    fn emit(&self, event: NetEvent) {
        let _ = self.tx.send(event);
        (self.wake)();
    }
}

async fn run(mut cmds: mpsc::UnboundedReceiver<Cmd>, out: Out, share: Arc<FileShare>, key: Option<[u8; 32]>) {
    while let Some(cmd) = cmds.recv().await {
        if let Cmd::Open { invite } = cmd {
            if let Err(error) = room(invite, &mut cmds, &out, &share, key).await {
                out.emit(NetEvent::Error(error));
            }
            share.leave_room();
            out.emit(NetEvent::Left);
        }
    }
}

fn text<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

async fn room(invite: Option<String>, cmds: &mut mpsc::UnboundedReceiver<Cmd>, out: &Out, share: &Arc<FileShare>, key: Option<[u8; 32]>) -> Result<(), String> {
    // LAMMA_CONNECT_DELAY=<ms> makes opening a room slow, to look at the waiting screen.
    if let Some(ms) = std::env::var("LAMMA_CONNECT_DELAY").ok().and_then(|v| v.parse::<u64>().ok()) {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
    }
    // LAMMA_NO_RELAY keeps everything on the local network (used for tests).
    let no_relay = std::env::var_os("LAMMA_NO_RELAY").is_some();
    let known = MemoryLookup::new();
    let mut builder = Endpoint::builder(presets::N0).address_lookup(known.clone());
    if let Some(key) = key {
        builder = builder.secret_key(SecretKey::from_bytes(&key));
    }
    if no_relay {
        builder = builder.relay_mode(RelayMode::Disabled);
    }
    let endpoint = builder.bind().await.map_err(text("Could not start networking"))?;
    let gossip = Gossip::builder().spawn(endpoint.clone());
    let router = Router::builder(endpoint.clone()).accept(ALPN, gossip.clone()).accept(fetch::ALPN, FileServer(share.clone())).spawn();

    // Wait until others can reach us, so the invite we hand out works.
    if no_relay {
        tokio::time::sleep(Duration::from_millis(300)).await;
    } else if tokio::time::timeout(Duration::from_secs(15), endpoint.online()).await.is_err() {
        router.shutdown().await.ok();
        return Err("Could not reach the internet relay. Check your connection and try again.".into());
    }

    let (topic, peers) = match invite {
        Some(code) => {
            let ticket = Ticket::decode(&code)?;
            (ticket.topic, ticket.peers)
        }
        None => (TopicId::from_bytes(rand::random()), Vec::new()),
    };
    let me = endpoint.id();
    let peer_ids: Vec<EndpointId> = peers.iter().map(|p| p.id).filter(|id| *id != me).collect();
    for peer in peers {
        known.add_endpoint_info(peer);
    }
    let my_invite = Ticket { topic, peers: vec![endpoint.addr()] }.encode();

    let (sender, mut receiver) = gossip.subscribe(topic, peer_ids).await.map_err(text("Could not open the room"))?.split();
    out.emit(NetEvent::Joined { me: me.to_string(), invite: my_invite });

    let mut fetches: Vec<tokio::task::JoinHandle<()>> = Vec::new();
    let mut pings: HashMap<u64, Instant> = HashMap::new();
    let mut ping_timer = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            cmd = cmds.recv() => match cmd {
                Some(Cmd::Send(body)) => broadcast(&sender, me, rand::random(), body).await,
                Some(Cmd::Fetch { download, providers }) => fetches.push(tokio::spawn(fetch::run(endpoint.clone(), download, providers))),
                Some(Cmd::Open { .. }) => {}
                Some(Cmd::Leave) | None => break,
            },
            event = receiver.next() => match event {
                Some(Ok(Event::Received(message))) => {
                    let at = Instant::now();
                    let Ok(wire) = postcard::from_bytes::<Wire>(&message.content) else { continue };
                    if wire.from == me {
                        continue;
                    }
                    // Only people heard in this room may fetch the movie from us.
                    share.admit(wire.from);
                    match wire.body {
                        Body::Ping => broadcast(&sender, me, rand::random(), Body::Pong { to: wire.from, ping: wire.nonce }).await,
                        Body::Pong { to, ping } => {
                            if let (true, Some(sent)) = (to == me, pings.get(&ping)) {
                                out.emit(NetEvent::Rtt { peer: wire.from.to_string(), ms: sent.elapsed().as_secs_f32() * 1000.0 });
                            }
                        }
                        body => out.emit(NetEvent::Message { from: wire.from.to_string(), body, at }),
                    }
                }
                Some(Ok(Event::NeighborUp(_))) => out.emit(NetEvent::Linked),
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    router.shutdown().await.ok();
                    return Err(format!("The room connection failed: {error}"));
                }
                None => break,
            },
            _ = ping_timer.tick() => {
                pings.retain(|_, sent| sent.elapsed() < Duration::from_secs(10));
                let nonce = rand::random();
                pings.insert(nonce, Instant::now());
                broadcast(&sender, me, nonce, Body::Ping).await;
            }
        }
    }

    for task in fetches {
        task.abort();
    }
    broadcast(&sender, me, rand::random(), Body::Bye).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    router.shutdown().await.ok();
    Ok(())
}

async fn broadcast(sender: &GossipSender, from: EndpointId, nonce: u64, body: Body) {
    let wire = Wire { from, nonce, body };
    if let Ok(bytes) = postcard::to_stdvec(&wire) {
        let _ = sender.broadcast(Bytes::from(bytes)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait<T>(net: &Net, what: &str, mut pick: impl FnMut(NetEvent) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let left = deadline.checked_duration_since(Instant::now()).unwrap_or_else(|| panic!("timed out waiting for {what}"));
            let event = net.events.recv_timeout(left).unwrap_or_else(|_| panic!("timed out waiting for {what}"));
            if let NetEvent::Error(e) = &event {
                panic!("network error while waiting for {what}: {e}");
            }
            if let Some(found) = pick(event) {
                return found;
            }
        }
    }

    /// Two apps on one machine: one creates a room, the other joins with the
    /// invite code, and chat, reactions and ping times arrive both ways.
    #[test]
    fn two_members_can_talk() {
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let host = Net::start(|| {}, None);
        host.send(Cmd::Open { invite: None });
        let (host_id, invite) = wait(&host, "host to open a room", |e| match e {
            NetEvent::Joined { me, invite } => Some((me, invite)),
            _ => None,
        });

        let guest = Net::start(|| {}, None);
        guest.send(Cmd::Open { invite: Some(invite) });
        let guest_id = wait(&guest, "guest to join", |e| match e {
            NetEvent::Joined { me, .. } => Some(me),
            _ => None,
        });
        wait(&guest, "guest link", |e| matches!(e, NetEvent::Linked).then_some(()));
        wait(&host, "host link", |e| matches!(e, NetEvent::Linked).then_some(()));

        let chat = Body::Chat { id: 7, author: "karim".into(), text: "salam".into(), movie_time: 12.5, at: 1_797_000_000 };
        guest.send(Cmd::Send(chat.clone()));
        let (from, body) = wait(&host, "chat at host", |e| match e {
            NetEvent::Message { from, body: body @ Body::Chat { .. }, .. } => Some((from, body)),
            _ => None,
        });
        assert_eq!(from, guest_id);
        assert_eq!(body, chat);

        host.send(Cmd::Send(Body::Reaction { sticker: Sticker::Character(lamma_design::identity::Reaction::Lol) }));
        let from = wait(&guest, "reaction at guest", |e| match e {
            NetEvent::Message { from, body: Body::Reaction { .. }, .. } => Some(from),
            _ => None,
        });
        assert_eq!(from, host_id);

        let ms = wait(&host, "ping time", |e| match e {
            NetEvent::Rtt { ms, .. } => Some(ms),
            _ => None,
        });
        assert!(ms < 2000.0, "ping time {ms} ms");

        guest.send(Cmd::Leave);
        wait(&host, "guest goodbye", |e| matches!(e, NetEvent::Message { body: Body::Bye, .. }).then_some(()));
    }

    #[test]
    fn a_rejoin_code_lists_everyone_who_was_there() {
        let me = SecretKey::from_bytes(&[7u8; 32]).public();
        let friend = SecretKey::from_bytes(&[9u8; 32]).public();
        let invite = Ticket { topic: TopicId::from_bytes([3u8; 32]), peers: vec![EndpointAddr::new(me)] }.encode();
        let code = rejoin_code(&invite, &[friend.to_string(), me.to_string(), "not an id".into()]).unwrap();
        let back = Ticket::decode(&code).unwrap();
        assert_eq!(back.topic, TopicId::from_bytes([3u8; 32]));
        let ids: Vec<EndpointId> = back.peers.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![me, friend]);
    }

    #[test]
    fn bad_invite_is_rejected() {
        assert!(Ticket::decode("not a real code").is_err());
    }
}
