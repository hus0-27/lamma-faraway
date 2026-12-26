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
use crate::knock::{self, Door, FriendShare};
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
    /// How to reach me directly, so friends can find me again outside a room (see `knock`).
    Address { code: String },
    /// The room owner covers (or uncovers) the picture for everyone.
    Cover { on: bool },
    /// One piece of the room's skip file (see `skips`).
    Skips { id: u64, name: String, index: u16, total: u16, data: Vec<u8> },
    /// What the room skips: kinds as bits, from which level, times shifted (tenths of a second).
    SkipFilter { kinds: u8, from_level: u8, shift: i32 },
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

/// The way into a room nobody has opened yet, for all these people: whoever is there first
/// waits for the rest.
pub fn new_room_code(people: &[String]) -> String {
    let peers = people.iter().filter_map(|p| p.parse::<EndpointId>().ok()).map(EndpointAddr::new).collect();
    Ticket { topic: TopicId::from_bytes(rand::random()), peers }.encode()
}

/// Whether two codes lead to the same room.
pub fn same_room(a: &str, b: &str) -> bool {
    matches!((Ticket::decode(a), Ticket::decode(b)), (Ok(a), Ok(b)) if a.topic == b.topic)
}

/// The website that shows invite links (`/join/<code>`). A build can point elsewhere with
/// LAMMA_SITE_URL.
pub const SITE: &str = match option_env!("LAMMA_SITE_URL") {
    Some(url) => url,
    None => "https://lamma-faraway.vercel.app",
};

/// The room code inside an invite: the text itself, or the part after "/join/" when a whole
/// invite link was pasted.
fn code_part(text: &str) -> &str {
    match text.find("/join/") {
        Some(at) => {
            let rest = &text[at + 6..];
            let end = rest.find(|c: char| c == '?' || c == '#' || c == '/' || c.is_whitespace()).unwrap_or(rest.len());
            &rest[..end]
        }
        None => text,
    }
}

/// The link friends get when "Copy invite" is pressed: it opens a page with the invite card,
/// and pasting the whole link into Lamma's Join box works as well as the bare code.
/// Only the host's name, the film's title and how many are in go with it, so the card can
/// show them; nothing is stored on the website.
pub fn invite_link(code: &str, host: &str, film: Option<&str>, people: usize) -> String {
    invite_link_with_poster(code, host, film, people, None)
}

/// The same link, also carrying the film's TMDB poster path (like "/abc123.jpg") so the invite
/// page and its preview can show the film's own poster.
pub fn invite_link_with_poster(code: &str, host: &str, film: Option<&str>, people: usize, poster: Option<&str>) -> String {
    let enc = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    };
    let mut link = format!("{SITE}/join/{code}");
    let mut parts = Vec::new();
    let host: String = host.trim().chars().take(40).collect();
    if !host.is_empty() {
        parts.push(format!("h={}", enc(&host)));
    }
    if let Some(film) = film.map(str::trim).filter(|f| !f.is_empty()) {
        let film: String = film.chars().take(90).collect();
        parts.push(format!("f={}", enc(&film)));
    }
    if people > 0 {
        parts.push(format!("n={people}"));
    }
    // Only a plain TMDB path goes along: a slash, letters and digits, and .jpg or .png.
    if let Some(path) = poster.filter(|p| {
        let name = p.strip_prefix('/').and_then(|r| r.strip_suffix(".jpg").or_else(|| r.strip_suffix(".png")));
        name.is_some_and(|n| (6..=40).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric()))
    }) {
        parts.push(format!("p={}", enc(path)));
    }
    if !parts.is_empty() {
        link.push('?');
        link.push_str(&parts.join("&"));
    }
    link
}

impl Ticket {
    fn encode(&self) -> String {
        let bytes = postcard::to_stdvec(self).expect("ticket encodes");
        data_encoding::BASE32_NOPAD.encode(&bytes).to_ascii_lowercase()
    }

    fn decode(text: &str) -> Result<Self, String> {
        let clean: String = code_part(text).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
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
    /// Ask these friends whether their Lamma is open: (id, where they were last seen).
    Knock { friends: Vec<(String, Option<String>)> },
    /// Ask a friend over to this room.
    Invite { friend: String, hint: Option<String>, film: String, invite: String },
    /// Tell these people about the evenings we share: (id, where they were last seen).
    Tonight { people: Vec<(String, Option<String>)> },
    /// Fetch an evening's film. Unlike `Fetch` it goes on whatever room is opened or left,
    /// until it is whole or stopped.
    FetchAway { download: Arc<Download>, providers: Arc<Mutex<Vec<EndpointId>>> },
    /// See how fast an evening's film would come from this person.
    Measure { evening: String, from: String, fingerprint: String, size: u64 },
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
    /// A friend's answer to a knock; `None`: not reachable now.
    FriendStatus { id: String, status: Option<knock::Status> },
    /// A friend asks you over to their room.
    Invited { from: String, film: String, invite: String },
    /// A friend knocked on our door: their Lamma is open, worth knocking back.
    Knocked { from: String },
    /// A friend's copies of the watch lists we share with them.
    Lists { from: String, lists: Vec<crate::lists::WatchList> },
    /// Whether an invitation reached the friend.
    InviteSent { friend: String, reached: bool },
    /// Someone's word on the evenings we share; `None`: they can't be reached now, or their
    /// Lamma doesn't know evenings yet.
    Tonight { from: String, evenings: Option<String> },
    /// How fast an evening's film would come (bytes a second), and whether through a relay.
    Measured { evening: String, found: Option<(f64, bool)> },
}

pub struct Net {
    cmd: mpsc::UnboundedSender<Cmd>,
    pub events: std_mpsc::Receiver<NetEvent>,
    /// What we are willing to send to friends who fetch the movie from us.
    pub share: Arc<FileShare>,
    /// Who may knock on our door, and what they are told.
    pub friends: Arc<FriendShare>,
}

impl Net {
    /// `key`: this person's lasting network key, so friends can find them again in a
    /// room they shared before. `None` makes a new one for this run.
    pub fn start(wake: impl Fn() + Send + Sync + 'static, key: Option<[u8; 32]>) -> Self {
        let (cmd, cmd_rx) = mpsc::unbounded_channel();
        let (ev_tx, events) = std_mpsc::channel();
        let share = Arc::new(FileShare::default());
        let served = share.clone();
        let friends = Arc::new(FriendShare::default());
        let door = friends.clone();
        std::thread::Builder::new()
            .name("lamma-net".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime");
                let out = Arc::new(Out { tx: ev_tx, wake: Box::new(wake) });
                runtime.block_on(run(cmd_rx, out, served, door, key));
            })
            .expect("network thread");
        Self { cmd, events, share, friends }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.cmd.send(cmd);
    }
}

pub(crate) struct Out {
    tx: std_mpsc::Sender<NetEvent>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Out {
    pub(crate) fn emit(&self, event: NetEvent) {
        let _ = self.tx.send(event);
        (self.wake)();
    }
}

/// The relay this build came with (set when building: LAMMA_RELAY_URL), used before the
/// public ones.
pub const BUILT_IN_RELAY: Option<&str> = option_env!("LAMMA_RELAY_URL");

static RELAY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Use our own relay (an https address) before the free public ones; empty: the built-in
/// one, if this build has one. Takes effect when the network starts.
pub fn use_relay(url: &str) {
    let url = url.trim();
    *RELAY.lock().unwrap() = (!url.is_empty()).then(|| url.to_string());
}

/// The relay in use: the person's own choice, then the built-in one.
pub fn chosen_relay() -> Option<String> {
    std::env::var("LAMMA_RELAY").ok().filter(|v| !v.is_empty()).or_else(|| RELAY.lock().unwrap().clone()).or_else(|| BUILT_IN_RELAY.filter(|v| !v.is_empty()).map(str::to_string))
}

/// Our relay first, then n0's public relays as a fallback (iroh picks whichever answers
/// best, and keeps the other in reserve).
fn relay_mode() -> Result<Option<RelayMode>, String> {
    let Some(url) = chosen_relay() else { return Ok(None) };
    // A relay that only lets Lamma in takes a token: https://relay.example.com/?token=…
    let (address, token) = match url.split_once("?token=") {
        Some((address, token)) => (address.to_string(), Some(token.to_string())),
        None => (url.clone(), None),
    };
    let ours: iroh::RelayUrl = address.parse().map_err(|_| format!("The relay address {address} isn't valid. It looks like https://relay.example.com"))?;
    let mut config = iroh::RelayConfig::new(ours.clone(), None);
    if let Some(token) = token.filter(|t| !t.is_empty()) {
        config = config.with_auth_token(token);
    }
    let map = iroh::defaults::prod::default_relay_map();
    map.insert(ours, std::sync::Arc::new(config));
    Ok(Some(RelayMode::Custom(map)))
}

/// Ask a relay whether it's up (its health page), for the Settings check.
pub fn check_relay(url: &str) -> Result<(), String> {
    let base = url.trim().split("?token=").next().unwrap_or("").trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err("A relay address starts with https://".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(8)).build();
    match agent.get(&format!("{base}/ping")).call() {
        Ok(_) => Ok(()),
        Err(error) => Err(format!("No answer from {base}: {error}")),
    }
}

/// The app's one endpoint, for its whole life: rooms come and go on it, and friends can
/// knock on it at any time.
struct Station {
    endpoint: Endpoint,
    gossip: Gossip,
    known: MemoryLookup,
    router: Router,
    share: Arc<FileShare>,
    door: Arc<FriendShare>,
}

async fn station(share: &Arc<FileShare>, door: &Arc<FriendShare>, out: &Arc<Out>, key: Option<[u8; 32]>) -> Result<Station, String> {
    // LAMMA_NO_RELAY keeps everything on the local network (used for tests).
    let no_relay = std::env::var_os("LAMMA_NO_RELAY").is_some();
    let known = MemoryLookup::new();
    let mut builder = Endpoint::builder(presets::N0).address_lookup(known.clone());
    if let Some(key) = key {
        builder = builder.secret_key(SecretKey::from_bytes(&key));
    }
    if no_relay {
        builder = builder.relay_mode(RelayMode::Disabled);
    } else {
        match relay_mode() {
            Ok(Some(mode)) => builder = builder.relay_mode(mode),
            Ok(None) => {}
            Err(error) => out.emit(NetEvent::Error(error)),
        }
    }
    let endpoint = builder.bind().await.map_err(text("Could not start networking"))?;
    let gossip = Gossip::builder().spawn(endpoint.clone());
    let router = Router::builder(endpoint.clone())
        .accept(ALPN, gossip.clone())
        .accept(fetch::ALPN, FileServer(share.clone()))
        .accept(knock::ALPN, Door { share: door.clone(), out: out.clone() })
        .spawn();
    Ok(Station { endpoint, gossip, known, router, share: share.clone(), door: door.clone() })
}

/// Knocks and invitations run beside everything else, in a room or not.
fn friends_cmd(cmd: Cmd, station: &Station, out: &Arc<Out>) {
    let hint = |code: &Option<String>| {
        if let Some(addr) = code.as_deref().and_then(addr_from_code) {
            station.known.add_endpoint_info(addr);
        }
    };
    match cmd {
        Cmd::Knock { friends } => {
            for (id, code) in friends {
                let Ok(friend) = id.parse::<EndpointId>() else { continue };
                hint(&code);
                let (endpoint, out) = (station.endpoint.clone(), out.clone());
                let lists = station.door.lists_for(&id);
                tokio::spawn(async move {
                    let answer = knock::knock(&endpoint, friend, None, lists).await;
                    let (status, lists) = match answer {
                        Some((status, lists)) => (Some(status), lists),
                        None => (None, Vec::new()),
                    };
                    if !lists.is_empty() {
                        out.emit(NetEvent::Lists { from: id.clone(), lists });
                    }
                    out.emit(NetEvent::FriendStatus { id, status });
                });
            }
        }
        Cmd::Invite { friend: id, hint: code, film, invite } => {
            let Ok(friend) = id.parse::<EndpointId>() else { return };
            hint(&code);
            let (endpoint, out) = (station.endpoint.clone(), out.clone());
            tokio::spawn(async move {
                let status = knock::knock(&endpoint, friend, Some((film, invite)), Vec::new()).await.map(|(s, _)| s);
                let reached = status.is_some();
                out.emit(NetEvent::FriendStatus { id: id.clone(), status });
                out.emit(NetEvent::InviteSent { friend: id, reached });
            });
        }
        Cmd::Tonight { people } => {
            for (id, code) in people {
                let Ok(person) = id.parse::<EndpointId>() else { continue };
                let Some(evenings) = station.door.evenings_for(&id) else { continue };
                hint(&code);
                let (endpoint, out) = (station.endpoint.clone(), out.clone());
                tokio::spawn(async move {
                    let evenings = knock::tell_evenings(&endpoint, person, evenings).await;
                    out.emit(NetEvent::Tonight { from: id, evenings });
                });
            }
        }
        Cmd::FetchAway { download, providers } => {
            tokio::spawn(fetch::run(station.endpoint.clone(), download, providers));
        }
        Cmd::Measure { evening, from, fingerprint, size } => {
            let Ok(from) = from.parse::<EndpointId>() else { return };
            let (endpoint, out) = (station.endpoint.clone(), out.clone());
            tokio::spawn(async move {
                let found = fetch::measure(&endpoint, from, &fingerprint, size).await;
                out.emit(NetEvent::Measured { evening, found });
            });
        }
        _ => {}
    }
}

async fn run(mut cmds: mpsc::UnboundedReceiver<Cmd>, out: Arc<Out>, share: Arc<FileShare>, door: Arc<FriendShare>, key: Option<[u8; 32]>) {
    let mut ready: Option<Station> = None;
    while let Some(cmd) = cmds.recv().await {
        if ready.is_none() {
            match station(&share, &door, &out, key).await {
                Ok(s) => ready = Some(s),
                Err(error) => {
                    if matches!(cmd, Cmd::Open { .. }) {
                        out.emit(NetEvent::Error(error));
                        out.emit(NetEvent::Left);
                    }
                    continue;
                }
            }
        }
        let station = ready.as_ref().expect("set above");
        match cmd {
            Cmd::Open { invite } => {
                if let Err(error) = room(invite, &mut cmds, &out, station).await {
                    out.emit(NetEvent::Error(error));
                }
                share.leave_room();
                out.emit(NetEvent::Left);
            }
            other => friends_cmd(other, station, &out),
        }
    }
    if let Some(station) = ready {
        station.router.shutdown().await.ok();
    }
}

/// How to reach the person who made this invite (their part of it), for friends to keep.
pub fn addr_code_of_invite(invite: &str) -> Option<String> {
    let ticket = Ticket::decode(invite).ok()?;
    let addr = ticket.peers.first()?;
    let bytes = postcard::to_stdvec(addr).ok()?;
    Some(data_encoding::BASE32_NOPAD.encode(&bytes).to_ascii_lowercase())
}

fn addr_from_code(code: &str) -> Option<EndpointAddr> {
    let bytes = data_encoding::BASE32_NOPAD.decode(code.to_ascii_uppercase().as_bytes()).ok()?;
    postcard::from_bytes(&bytes).ok()
}

fn text<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

async fn room(invite: Option<String>, cmds: &mut mpsc::UnboundedReceiver<Cmd>, out: &Arc<Out>, station: &Station) -> Result<(), String> {
    // LAMMA_CONNECT_DELAY=<ms> makes opening a room slow, to look at the waiting screen.
    if let Some(ms) = std::env::var("LAMMA_CONNECT_DELAY").ok().and_then(|v| v.parse::<u64>().ok()) {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
    }
    let no_relay = std::env::var_os("LAMMA_NO_RELAY").is_some();
    let (endpoint, gossip, known) = (&station.endpoint, &station.gossip, &station.known);

    // Wait until others can reach us, so the invite we hand out works.
    if no_relay {
        tokio::time::sleep(Duration::from_millis(300)).await;
    } else if tokio::time::timeout(Duration::from_secs(15), endpoint.online()).await.is_err() {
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
    let mut my_addr = endpoint.addr();
    if no_relay {
        // Tests, on one computer: this computer's own address always reaches us.
        for bound in endpoint.bound_sockets().into_iter().filter(|a| a.is_ipv4()) {
            my_addr = my_addr.with_ip_addr(std::net::SocketAddr::from(([127, 0, 0, 1], bound.port())));
        }
    }
    let my_invite = Ticket { topic, peers: vec![my_addr] }.encode();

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
                Some(cmd) => friends_cmd(cmd, station, out),
            },
            event = receiver.next() => match event {
                Some(Ok(Event::Received(message))) => {
                    let at = Instant::now();
                    let Ok(wire) = postcard::from_bytes::<Wire>(&message.content) else { continue };
                    if wire.from == me {
                        continue;
                    }
                    // Only people heard in this room may fetch the movie from us.
                    station.share.admit(wire.from);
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
    // Say goodbye, but never keep someone who is leaving waiting for the network.
    let _ = tokio::time::timeout(Duration::from_secs(1), broadcast(&sender, me, rand::random(), Body::Bye)).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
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
        // A whole invite link works as well as the bare code.
        let link = invite_link(&code, "Hussam Kechid", Some("Past Lives & more"), 2);
        assert!(link.contains("h=Hussam%20Kechid") && link.contains("f=Past%20Lives%20%26%20more") && link.ends_with("n=2"));
        let with_poster = invite_link_with_poster(&code, "Hussam", None, 0, Some("/kqjL17yufvn9OVLy.jpg"));
        assert!(with_poster.ends_with("p=%2FkqjL17yufvn9OVLy.jpg"));
        assert!(!invite_link_with_poster(&code, "Hussam", None, 0, Some("https://example.com/x.jpg")).contains("p="));
        let again = Ticket::decode(&format!("watch with us: {link} see you")).unwrap();
        assert_eq!(again.topic, back.topic);
    }

    #[test]
    fn an_evenings_room_is_the_same_for_everyone_and_nobody_elses() {
        let people: Vec<String> = (0..2).map(|_| SecretKey::generate().public().to_string()).collect();
        let (one, other) = (new_room_code(&people), new_room_code(&people));
        let ticket = Ticket::decode(&one).unwrap();
        assert_eq!(ticket.peers.iter().map(|p| p.id.to_string()).collect::<Vec<_>>(), people);
        // Whoever is in it hands out a code of their own, to the same room.
        let theirs = rejoin_code(&one, &[SecretKey::generate().public().to_string()]).unwrap();
        assert!(same_room(&one, &theirs) && !same_room(&one, &other) && !same_room(&one, "nonsense"));
    }

    #[test]
    fn bad_invite_is_rejected() {
        assert!(Ticket::decode("not a real code").is_err());
    }
}
