//! Rooms: a small peer-to-peer group with no server of our own.
//!
//! Each app is an iroh endpoint. A room is a gossip topic; the invite code
//! carries the topic and the address of whoever shared it. Everything a room
//! member sends (presence, chat, reactions) is broadcast to the whole room, signed by
//! the app that sends it (see `signed`), so nobody speaks in someone else's name.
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
use crate::places::Places;
use crate::signed::{self, Heard, Signers, Tail, Verdict};
use std::collections::{HashMap, HashSet};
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
    /// Who opened this room, with the proof: the room's own name is made from the two (see
    /// `opened_by`), so anyone in the room can check it, whoever passes it on. From 0.3.1.
    OpenedBy { id: String, proof: Vec<u8> },
}

/// No film is this long, in seconds (about four months). A film time beyond it is no film time.
const LONGEST: f64 = 1.0e7;

impl Body {
    /// Whether its numbers are numbers a film can have: a film time is a real number, not
    /// "not a number" and not endless, and stars go from 0 to 10. A message that fails is
    /// not heard at all, so nothing odd reaches the player, the screen or a saved file.
    /// (Every kind is named here on purpose: a new kind has to be thought about too.)
    pub fn numbers_make_sense(&self) -> bool {
        let time = |t: &f64| t.is_finite() && t.abs() <= LONGEST;
        let stars = |r: &f32| (0.0..=10.0).contains(r);
        match self {
            Body::Presence { position, file, .. } => position.as_ref().is_none_or(time) && file.as_ref().is_none_or(|f| time(&f.duration)),
            Body::Chat { movie_time, .. } => time(movie_time),
            Body::Moment { at, .. } | Body::LastPlace { at } => time(at),
            Body::Seek { position } | Body::Start { position } | Body::SkipIntro { position } | Body::StartAt { position } => time(position),
            Body::Intro { start, length } => time(start) && time(length),
            Body::LastPlaces { places } => places.iter().all(|place| time(&place.3)),
            Body::Movie(card) => stars(&card.rating),
            Body::Show(card) => stars(&card.rating),
            Body::Reaction { .. } | Body::Ping | Body::Pong { .. } | Body::Bye | Body::Play | Body::Pause | Body::SyncNow => true,
            Body::Subtitle { .. } | Body::Settings(_) | Body::NextEpisode { .. } | Body::Host { .. } | Body::Address { .. } => true,
            Body::Cover { .. } | Body::Skips { .. } | Body::SkipFilter { .. } | Body::OpenedBy { .. } => true,
        }
    }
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
///
/// The room is named after `opener`, and the proof of that goes with the code (see `opened_by`).
pub fn new_room_code(opener: &str, people: &[String]) -> (String, Vec<u8>) {
    let peers = people.iter().filter_map(|p| p.parse::<EndpointId>().ok()).map(EndpointAddr::new).collect();
    let proof: [u8; PROOF] = rand::random();
    let topic = opener.parse::<EndpointId>().map_or_else(|_| TopicId::from_bytes(rand::random()), |opener| room_of(&opener, &proof));
    (Ticket { topic, peers }.encode(), proof.to_vec())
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

/// A room opened by Lamma 0.3.1 or later is named after its opener: the name is worked out
/// from the opener's id and a number drawn for that room (the proof). Nobody else can show a
/// proof that leads to the same name, so "who opened this room" cannot be taken by saying so.
fn room_of(opener: &EndpointId, proof: &[u8]) -> TopicId {
    let mut name = blake3::Hasher::new_derive_key("Lamma Faraway 0.3.1: a room and who opened it");
    name.update(opener.as_bytes());
    name.update(proof);
    TopicId::from_bytes(*name.finalize().as_bytes())
}

/// How long a room's proof is, in bytes.
const PROOF: usize = 16;

/// Whether the room this invite leads to was opened by `id`. Never true for a room opened by
/// an older Lamma: its name was drawn by chance and says nothing about who opened it.
pub fn opened_by(invite: &str, id: &str, proof: &[u8]) -> bool {
    let (Ok(ticket), Ok(opener)) = (Ticket::decode(invite), id.parse::<EndpointId>()) else { return false };
    proof.len() == PROOF && ticket.topic == room_of(&opener, proof)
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
    /// `opened`: the room is new and ours, and this is its proof (see `opened_by`).
    Joined { me: String, invite: String, opened: Option<Vec<u8>> },
    /// A direct link to another member came up; a good moment to say hello.
    Linked,
    /// `signed`: their Lamma signed it, so it is theirs. Without: it came from a Lamma from
    /// before signing (0.3.0 or older), which someone else in the room could imitate.
    Message { from: String, body: Body, at: Instant, signed: bool },
    /// Someone whose Lamma is known to sign came in with one that does not (an older one):
    /// they are not heard until they update.
    OlderLamma { from: String },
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
    /// Whose Lamma signs what it says: nothing unsigned is taken in their name.
    pub signers: Arc<Signers>,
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
        let signers = Arc::new(Signers::default());
        let signing = signers.clone();
        std::thread::Builder::new()
            .name("lamma-net".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime");
                let out = Arc::new(Out { tx: ev_tx, wake: Box::new(wake) });
                runtime.block_on(run(cmd_rx, out, served, door, signing, key));
            })
            .expect("network thread");
        Self { cmd, events, share, friends, signers }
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
/// A relay's address as it may be shown, or put in the box in Settings: without the token
/// that lets Lamma in to a private relay.
pub fn relay_shown(address: &str) -> &str {
    address.trim().split("?token=").next().unwrap_or_default().trim_end_matches('/')
}

/// What to keep when `typed` is saved over the address kept so far. The same relay typed
/// without a token keeps the token it had, so the box never has to show it again. Another
/// relay, or this one typed with a token of its own, is kept as typed.
pub fn relay_to_keep(typed: &str, kept: &str) -> String {
    let typed = typed.trim().trim_end_matches('/');
    // "?token=" with nothing after it takes a token away.
    if let Some(address) = typed.strip_suffix("?token=") {
        return address.trim_end_matches('/').to_string();
    }
    if !typed.is_empty() && !typed.contains("?token=") && typed == relay_shown(kept) { kept.to_string() } else { typed.to_string() }
}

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
    signers: Arc<Signers>,
}

async fn station(share: &Arc<FileShare>, door: &Arc<FriendShare>, signers: &Arc<Signers>, out: &Arc<Out>, key: Option<[u8; 32]>) -> Result<Station, String> {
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
    Ok(Station { endpoint, gossip, known, router, share: share.clone(), door: door.clone(), signers: signers.clone() })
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
        // Locked: no fetch starts, whoever asks for one (see `lock`).
        Cmd::Fetch { .. } | Cmd::FetchAway { .. } | Cmd::Measure { .. } if !station.share.is_open() => {}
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

async fn run(mut cmds: mpsc::UnboundedReceiver<Cmd>, out: Arc<Out>, share: Arc<FileShare>, door: Arc<FriendShare>, signers: Arc<Signers>, key: Option<[u8; 32]>) {
    let mut ready: Option<Station> = None;
    while let Some(cmd) = cmds.recv().await {
        if ready.is_none() {
            match station(&share, &door, &signers, &out, key).await {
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

    let me = endpoint.id();
    let (topic, peers, opened) = match invite {
        Some(code) => {
            let ticket = Ticket::decode(&code)?;
            (ticket.topic, ticket.peers, None)
        }
        None => {
            let proof: [u8; PROOF] = rand::random();
            (room_of(&me, &proof), Vec::new(), Some(proof.to_vec()))
        }
    };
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
    out.emit(NetEvent::Joined { me: me.to_string(), invite: my_invite, opened });

    // What we say is signed with our key, as one stay in this room (see `signed`).
    let mut voice = Voice { sender, me, key: endpoint.secret_key().clone(), room: *topic.as_bytes(), stay: rand::random(), number: 0 };
    let mut heard: Heard<(Body, Instant)> = Heard::default();
    // A room holds so many people; whoever has no place is not heard at all (see `places`).
    let mut places: Places<EndpointId> = Places::new(Instant::now());
    let mut told_older: HashSet<EndpointId> = HashSet::new();
    let mut fetches: Vec<tokio::task::JoinHandle<()>> = Vec::new();
    let mut pings: HashMap<u64, Instant> = HashMap::new();
    let mut asked: Option<Instant> = None;
    let mut ping_timer = tokio::time::interval(Duration::from_secs(2));
    loop {
        // Someone new is there, or someone's words wait for them to show they are here:
        // ask with a ping now, not only at the next round.
        let mut ask = false;
        tokio::select! {
            cmd = cmds.recv() => match cmd {
                Some(Cmd::Send(body)) => voice.say(rand::random(), body).await,
                Some(Cmd::Fetch { download, providers }) if station.share.is_open() => fetches.push(tokio::spawn(fetch::run(endpoint.clone(), download, providers))),
                Some(Cmd::Open { .. }) => {}
                Some(Cmd::Leave) | None => break,
                Some(cmd) => friends_cmd(cmd, station, out),
            },
            event = receiver.next() => match event {
                Some(Ok(Event::Received(message))) => {
                    let at = Instant::now();
                    let Ok((wire, rest)) = postcard::take_from_bytes::<Wire>(&message.content) else { continue };
                    if wire.from == me || !wire.body.numbers_make_sense() {
                        continue;
                    }
                    let from = wire.from;
                    let signed = match signed::read(&from, &voice.room, &message.content, message.content.len() - rest.len()) {
                        // Not signed by the one it names: not theirs.
                        Tail::Wrong => continue,
                        Tail::Unsigned if station.signers.signs(&from) => {
                            // Their Lamma signs. This is someone else, or an older Lamma of theirs.
                            if matches!(wire.body, Body::Presence { .. }) && !heard.is_here(&from) && told_older.insert(from) {
                                out.emit(NetEvent::OlderLamma { from: from.to_string() });
                            }
                            continue;
                        }
                        Tail::Unsigned => None,
                        Tail::Signed { stay, number } => Some((stay, number)),
                    };
                    let friend = station.door.friends.lock().unwrap().contains(&from);
                    let asked = places.asks(&from, friend, at);
                    for id in asked.gone.iter().chain(&asked.made_room) {
                        heard.forget(id);
                        station.share.forget(id);
                    }
                    if let Some(stranger) = asked.made_room {
                        // A friend took the last stranger's place: for the room they have left.
                        out.emit(NetEvent::Message { from: stranger.to_string(), body: Body::Bye, at, signed: true });
                    }
                    if !asked.has_place {
                        continue;
                    }
                    if signed.is_some() {
                        station.signers.note(from);
                    }
                    let mut now_heard: Vec<(Body, Instant)> = Vec::new();
                    match (wire.body, signed) {
                        // Answered: the answer is how the two of us show each other we are here.
                        // (Everyone hears every answer, so each person gets only so many.)
                        (Body::Ping, _) => {
                            if places.answers(&from, at) {
                                voice.say(rand::random(), Body::Pong { to: from, ping: wire.nonce }).await;
                            }
                        }
                        (Body::Pong { to, ping }, signed) => {
                            let Some(sent) = pings.get(&ping).filter(|_| to == me) else { continue };
                            let ms = sent.elapsed().as_secs_f32() * 1000.0;
                            if let Some((stay, number)) = signed {
                                // An answer to a ping of a moment ago: they are here now.
                                match heard.here_now(from, stay, number) {
                                    Some(waiting) => now_heard = waiting,
                                    None => continue,
                                }
                            }
                            out.emit(NetEvent::Rtt { peer: from.to_string(), ms });
                        }
                        (body, Some((stay, number))) => match heard.hear(from, stay, number, message.content.len(), (body, at), at) {
                            Verdict::Now(message) => now_heard.push(message),
                            Verdict::Waits => ask = true,
                            Verdict::No => {}
                        },
                        (body, None) => now_heard.push((body, at)),
                    }
                    for (body, at) in now_heard {
                        // Only people with a seat in this room may fetch the movie from us:
                        // saying who you are takes the seat, leaving gives it up.
                        match body {
                            Body::Presence { .. } => {
                                places.seen(&from);
                                station.share.admit(from);
                            }
                            Body::Bye => {
                                places.left(&from);
                                heard.forget(&from);
                                station.share.forget(&from);
                            }
                            _ => {}
                        }
                        out.emit(NetEvent::Message { from: from.to_string(), body, at, signed: signed.is_some() });
                    }
                }
                Some(Ok(Event::NeighborUp(_))) => {
                    ask = true;
                    out.emit(NetEvent::Linked);
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    return Err(format!("The room connection failed: {error}"));
                }
                None => break,
            },
            _ = ping_timer.tick() => {
                pings.retain(|_, sent| sent.elapsed() < Duration::from_secs(10));
                heard.tidy(Instant::now());
                let nonce = rand::random();
                pings.insert(nonce, Instant::now());
                voice.say(nonce, Body::Ping).await;
            }
        }
        if ask && asked.is_none_or(|at| at.elapsed() > Duration::from_millis(300)) {
            asked = Some(Instant::now());
            let nonce = rand::random();
            pings.insert(nonce, Instant::now());
            voice.say(nonce, Body::Ping).await;
        }
    }

    for task in fetches {
        task.abort();
    }
    // Say goodbye, but never keep someone who is leaving waiting for the network.
    let _ = tokio::time::timeout(Duration::from_secs(1), voice.say(rand::random(), Body::Bye)).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    Ok(())
}

/// How this app speaks in one room: every message signed, and numbered within this stay.
struct Voice {
    sender: GossipSender,
    me: EndpointId,
    key: SecretKey,
    room: [u8; 32],
    stay: u64,
    number: u64,
}

impl Voice {
    async fn say(&mut self, nonce: u64, body: Body) {
        let wire = Wire { from: self.me, nonce, body };
        if let Ok(mut bytes) = postcard::to_stdvec(&wire) {
            self.number += 1;
            signed::sign(&self.key, &self.room, &mut bytes, self.stay, self.number);
            let _ = self.sender.broadcast(Bytes::from(bytes)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box in Settings shows a relay without its token, and saving what the box shows
    /// keeps the token. Only another relay, or a token typed anew, changes what is kept.
    #[test]
    fn a_saved_relays_token_stays_out_of_the_box() {
        let kept = "https://relay.example.com/?token=Ab12cd34";
        assert_eq!(relay_shown(kept), "https://relay.example.com");
        assert_eq!(relay_shown(" https://relay.example.com/ "), "https://relay.example.com");
        assert_eq!(relay_shown(""), "");
        for typed in ["https://relay.example.com", " https://relay.example.com/ "] {
            assert_eq!(relay_to_keep(typed, kept), kept, "{typed:?}");
        }
        assert_eq!(relay_to_keep("https://relay.example.com/?token=New99", kept), "https://relay.example.com/?token=New99");
        assert_eq!(relay_to_keep("https://relay.example.com/?token=", kept), "https://relay.example.com", "a token is taken away by typing none");
        assert_eq!(relay_to_keep("https://other.example.com/", kept), "https://other.example.com");
        assert_eq!(relay_to_keep("", kept), "", "an empty box means no relay of one's own");
        assert_eq!(relay_to_keep("https://relay.example.com/", ""), "https://relay.example.com");
        assert_eq!(relay_to_keep("", ""), "");
    }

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
            NetEvent::Joined { me, invite, .. } => Some((me, invite)),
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
        let (from, body, signed) = wait(&host, "chat at host", |e| match e {
            NetEvent::Message { from, body: body @ Body::Chat { .. }, signed, .. } => Some((from, body, signed)),
            _ => None,
        });
        assert_eq!(from, guest_id);
        assert_eq!(body, chat);
        assert!(signed, "what our own app says is signed");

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
    fn a_new_room_is_named_after_whoever_opened_it() {
        let ana = SecretKey::from_bytes(&[21u8; 32]).public();
        let carl = SecretKey::from_bytes(&[22u8; 32]).public();
        let proof = [5u8; PROOF];
        let invite = Ticket { topic: room_of(&ana, &proof), peers: vec![EndpointAddr::new(ana)] }.encode();
        assert!(opened_by(&invite, &ana.to_string(), &proof));
        // Not by anyone else, not with another proof, and half a proof is none.
        assert!(!opened_by(&invite, &carl.to_string(), &proof));
        assert!(!opened_by(&invite, &ana.to_string(), &[6u8; PROOF]));
        assert!(!opened_by(&invite, &ana.to_string(), &proof[..8]) && !opened_by(&invite, &ana.to_string(), &[]));
        assert!(!opened_by(&invite, "not an id", &proof) && !opened_by("not an invite", &ana.to_string(), &proof));
        // The code to come back with leads to the same room, so it proves the same.
        let back = rejoin_code(&invite, &[carl.to_string()]).unwrap();
        assert!(opened_by(&back, &ana.to_string(), &proof) && !opened_by(&back, &carl.to_string(), &proof));
        // A room from an older Lamma has a name drawn by chance: nothing proves who opened it.
        let older = Ticket { topic: TopicId::from_bytes([3u8; 32]), peers: vec![EndpointAddr::new(ana)] }.encode();
        assert!(!opened_by(&older, &ana.to_string(), &proof));
        // Two rooms of one person are two rooms.
        assert_ne!(room_of(&ana, &proof), room_of(&ana, &[6u8; PROOF]));
    }

    #[test]
    fn an_evenings_room_is_the_same_for_everyone_and_nobody_elses() {
        let people: Vec<String> = (0..2).map(|_| SecretKey::generate().public().to_string()).collect();
        let ((one, proof), (other, _)) = (new_room_code(&people[0], &people), new_room_code(&people[0], &people));
        assert!(opened_by(&one, &people[0], &proof) && !opened_by(&one, &people[1], &proof) && !opened_by(&other, &people[0], &proof));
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

    fn open_room(net: &Net, invite: Option<String>) -> (String, String) {
        net.send(Cmd::Open { invite });
        wait(net, "a room to open", |e| match e {
            NetEvent::Joined { me, invite, .. } => Some((me, invite)),
            _ => None,
        })
    }

    /// In the room with the invite, and not one of our apps: it sends whatever bytes it
    /// likes. Sending nothing after a message, it is also what a Lamma from before signing
    /// (0.3.0) looks like to the room, and it reads the room the way that Lamma does.
    struct Outsider {
        id: EndpointId,
        key: SecretKey,
        room: [u8; 32],
        sender: GossipSender,
        receiver: iroh_gossip::GossipReceiver,
        _router: Router,
    }

    impl Outsider {
        async fn join(invite: &str) -> Self {
            let ticket = Ticket::decode(invite).unwrap();
            let known = MemoryLookup::new();
            for peer in &ticket.peers {
                known.add_endpoint_info(peer.clone());
            }
            let endpoint = Endpoint::builder(presets::N0).address_lookup(known).relay_mode(RelayMode::Disabled).bind().await.unwrap();
            let gossip = Gossip::builder().spawn(endpoint.clone());
            let router = Router::builder(endpoint.clone()).accept(ALPN, gossip.clone()).spawn();
            let (sender, mut receiver) = gossip.subscribe(ticket.topic, ticket.peers.iter().map(|p| p.id).collect()).await.unwrap().split();
            while let Some(Ok(event)) = receiver.next().await {
                if matches!(event, Event::NeighborUp(_)) {
                    break;
                }
            }
            Self { id: endpoint.id(), key: endpoint.secret_key().clone(), room: *ticket.topic.as_bytes(), sender, receiver, _router: router }
        }

        /// A message as 0.3.0 sends it: nothing after it.
        fn message(from: EndpointId, nonce: u64, body: Body) -> Vec<u8> {
            postcard::to_stdvec(&Wire { from, nonce, body }).unwrap()
        }

        async fn send(&self, bytes: Vec<u8>) {
            self.sender.broadcast(Bytes::from(bytes)).await.unwrap();
        }

        /// The next message from the room for which `pick` has an answer, read exactly as
        /// 0.3.0 reads it; with the bytes as they arrived.
        async fn hear<T>(&mut self, what: &str, mut pick: impl FnMut(&Wire) -> Option<T>) -> (T, Vec<u8>) {
            let heard = async {
                loop {
                    if let Some(Ok(Event::Received(message))) = self.receiver.next().await {
                        let wire: Wire = postcard::from_bytes(&message.content).expect("a message 0.3.0 can read");
                        if let Some(found) = pick(&wire) {
                            return (found, message.content.to_vec());
                        }
                    }
                }
            };
            tokio::time::timeout(Duration::from_secs(20), heard).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"))
        }
    }

    fn chat(id: u64, text: &str) -> Body {
        Body::Chat { id, author: "x".into(), text: text.into(), movie_time: 0.0, at: 0 }
    }

    /// One program that comes into the room as hundreds of people gets as many places as a
    /// room holds. The rest are not heard and their pings get no answer, and a friend who
    /// arrives after them still gets in.
    #[test]
    fn a_crowd_gets_only_as_many_places_as_a_room_holds() {
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let host = Net::start(|| {}, None);
        let (_, invite) = open_room(&host, None);
        let seat = |name: &str| Body::Presence { name: name.into(), position: None, paused: true, file: None, ready: false, watching: false, identity: Default::default(), since_ms: 1 };
        let person = |n: u32| {
            let mut key = [7u8; 32];
            key[..4].copy_from_slice(&n.to_le_bytes());
            SecretKey::from_bytes(&key).public()
        };
        let friend = SecretKey::from_bytes(&[9; 32]).public();
        host.friends.set_friends(&[friend.to_string()]);

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let mut crowd = Outsider::join(&invite).await;
            let people: HashSet<EndpointId> = (0..300).map(person).collect();
            for n in 0..300 {
                crowd.send(Outsider::message(person(n), u64::from(n), seat("One of many"))).await;
                crowd.send(Outsider::message(person(n), 1000 + u64::from(n), Body::Ping)).await;
            }
            crowd.send(Outsider::message(friend, 1, seat("A friend"))).await;
            crowd.send(Outsider::message(friend, 2, chat(96, "here at last"))).await;

            let (mut seated, mut made_room) = (HashSet::new(), Vec::new());
            wait(&host, "the friend's line", |e| match e {
                NetEvent::Message { from, body: Body::Presence { .. }, .. } => {
                    seated.insert(from);
                    None
                }
                NetEvent::Message { from, body: Body::Bye, .. } => {
                    made_room.push(from);
                    None
                }
                NetEvent::Message { from, body: Body::Chat { id: 96, .. }, .. } => Some(assert_eq!(from, friend.to_string())),
                _ => None,
            });
            assert!(seated.remove(&friend.to_string()), "the friend was kept out by the crowd");
            assert_eq!(seated.len(), crate::places::MOST, "the crowd got more places than a room holds");
            assert_eq!(made_room.len(), 1, "one of the crowd makes room for the friend");
            assert!(seated.contains(&made_room[0]));

            // Each ping is answered to the whole room: only people with a place get an answer.
            let mut answered = HashSet::new();
            while let Ok(Some(Ok(event))) = tokio::time::timeout(Duration::from_secs(1), crowd.receiver.next()).await {
                if let Event::Received(message) = event {
                    if let Ok(Wire { body: Body::Pong { to, .. }, .. }) = postcard::from_bytes(&message.content) {
                        answered.extend(people.contains(&to).then_some(to));
                    }
                }
            }
            assert!(answered.len() <= crate::places::MOST, "{} of the crowd got an answer to their ping", answered.len());
        });
    }

    /// Someone else in the room fills in a friend's id as the sender. Nothing they write
    /// arrives as that friend's: not bare, not signed with their own key, not a friend's
    /// real message with the words changed.
    #[test]
    fn nobody_speaks_in_a_friends_name() {
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let host = Net::start(|| {}, None);
        let (host_id, invite) = open_room(&host, None);
        let guest = Net::start(|| {}, None);
        let (guest_id, _) = open_room(&guest, Some(invite.clone()));
        let named: EndpointId = guest_id.parse().unwrap();
        wait(&guest, "guest link", |e| matches!(e, NetEvent::Linked).then_some(()));
        wait(&host, "host link", |e| matches!(e, NetEvent::Linked).then_some(()));
        // The host has heard the guest: their Lamma signs.
        guest.send(Cmd::Send(chat(7, "it's me")));
        let signed = wait(&host, "the guest's own line", |e| match e {
            NetEvent::Message { from, body: Body::Chat { id: 7, .. }, signed, .. } if from == guest_id => Some(signed),
            _ => None,
        });
        assert!(signed);

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let mut other = Outsider::join(&invite).await;
            // A real line of the guest's, as it travelled.
            guest.send(Cmd::Send(chat(8, "see you at nine")));
            let (_, real) = other.hear("the guest's line", |wire| matches!(wire.body, Body::Chat { id: 8, .. }).then_some(())).await;

            // 1. The guest's id, and nothing after the message.
            other.send(Outsider::message(named, 1, chat(91, "not the guest's words"))).await;
            // 2. The guest's id, signed with the outsider's own key.
            let mut own_key = Outsider::message(named, 2, chat(92, "not the guest's words"));
            signed::sign(&other.key, &other.room, &mut own_key, 5, 1);
            other.send(own_key).await;
            // 3. The guest's id, and what only looks like a signature.
            let mut looks_signed = Outsider::message(named, 3, chat(93, "not the guest's words"));
            looks_signed.extend_from_slice(&[0xAB; signed::TAIL]);
            other.send(looks_signed).await;
            // 4. The guest's real line with other words, under the signature of the real one.
            let words = Outsider::message(named, 4, chat(94, "see you at ten"));
            let (_, rest) = postcard::take_from_bytes::<Wire>(&real).unwrap();
            other.send([words, rest.to_vec()].concat()).await;
            // 5. The host's own id: never heard as someone else.
            other.send(Outsider::message(host_id.parse().unwrap(), 5, chat(95, "not the host's words"))).await;
            // Last, a line in the outsider's own name, to know that all of it has arrived.
            other.send(Outsider::message(other.id, 6, chat(96, "my own words"))).await;

            let mut forged = Vec::new();
            let own = other.id.to_string();
            wait(&host, "the outsider's own line", |e| match e {
                NetEvent::Message { from, body: Body::Chat { id: 96, .. }, signed, .. } => {
                    assert!(from == own && !signed);
                    Some(())
                }
                NetEvent::Message { from, body: Body::Chat { id: id @ 91..=95, .. }, .. } => {
                    forged.push((id, from == guest_id));
                    None
                }
                _ => None,
            });
            tokio::time::sleep(Duration::from_secs(1)).await;
            while let Ok(event) = host.events.try_recv() {
                if let NetEvent::Message { from, body: Body::Chat { id: id @ 91..=95, .. }, .. } = event {
                    forged.push((id, from == guest_id));
                }
            }
            assert!(forged.is_empty(), "lines written by someone else arrived (number, under the guest's name): {forged:?}");
        });
    }

    /// A friend who has not updated (0.3.0, which signs nothing) still sits in the room: they
    /// are heard, marked as not signed, and they read everything we say. Once a friend's
    /// Lamma has signed, though, an unsigned one in their name is not heard any more.
    #[test]
    fn a_lamma_from_before_signing_still_sits_in_the_room() {
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let host = Net::start(|| {}, None);
        let (host_id, invite) = open_room(&host, None);
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let mut old = Outsider::join(&invite).await;
            let old_id = old.id.to_string();

            // They are heard.
            old.send(Outsider::message(old.id, 1, chat(5, "salam"))).await;
            let signed = wait(&host, "the older Lamma's line", |e| match e {
                NetEvent::Message { from, body: Body::Chat { id: 5, .. }, signed, .. } if from == old_id => Some(signed),
                _ => None,
            });
            assert!(!signed, "nothing was signed, and it was taken as signed");

            // They read what we say, signature and all.
            host.send(Cmd::Send(chat(6, "salam, welcome")));
            let (from, bytes) = old.hear("the host's line", |wire| matches!(wire.body, Body::Chat { id: 6, .. }).then_some(wire.from)).await;
            assert_eq!(from.to_string(), host_id);
            assert!(bytes.len() > Outsider::message(from, 0, chat(6, "salam, welcome")).len(), "the host's line was not signed");

            // Ping times work both ways, as before.
            let me = old.id;
            old.send(Outsider::message(me, 4242, Body::Ping)).await;
            old.hear("the answer to the older Lamma's ping", |wire| matches!(wire.body, Body::Pong { to, ping: 4242 } if to == me).then_some(())).await;
            let (ping, _) = old.hear("a ping from the host", |wire| matches!(wire.body, Body::Ping).then_some(wire.nonce)).await;
            old.send(Outsider::message(old.id, 2, Body::Pong { to: host_id.parse().unwrap(), ping })).await;
            wait(&host, "the ping time to the older Lamma", |e| matches!(e, NetEvent::Rtt { peer, .. } if peer == old_id).then_some(()));

            // The host learns that this friend's Lamma signs (it did, another evening).
            host.signers.remember(&[old_id.clone()]);
            let presence = Body::Presence { name: "Ben".into(), position: None, paused: true, file: None, ready: false, watching: false, identity: Default::default(), since_ms: 1 };
            old.send(Outsider::message(old.id, 3, presence)).await;
            old.send(Outsider::message(old.id, 4, chat(9, "can you hear me?"))).await;
            wait(&host, "word that the friend is on an older Lamma", |e| match e {
                NetEvent::OlderLamma { from } => Some(assert_eq!(from, old_id)),
                NetEvent::Message { from, body, .. } if from == old_id => panic!("heard unsigned from someone whose Lamma signs: {body:?}"),
                _ => None,
            });
            tokio::time::sleep(Duration::from_secs(1)).await;
            while let Ok(event) = host.events.try_recv() {
                assert!(!matches!(&event, NetEvent::Message { from, .. } if *from == old_id), "heard unsigned from someone whose Lamma signs: {event:?}");
            }
        });
    }

    /// Someone who holds the invite but never says who they are (no name, no seat: nobody
    /// sees them) is not handed the film. With a seat, like anyone else, they are.
    #[test]
    fn someone_nobody_can_see_gets_no_film() {
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let folder = std::env::temp_dir().join(format!("lamma-unseen-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let film = folder.join("film.mkv");
        std::fs::write(&film, vec![7u8; 300_000]).unwrap();
        let (size, fingerprint) = crate::media::fingerprint(film.to_str().unwrap()).unwrap();

        let host = Net::start(|| {}, None);
        host.share.set_open(true);
        host.share.offer(Some((fingerprint.clone(), film.clone())));
        host.share.set_allowed(true);
        let (host_id, invite) = open_room(&host, None);

        // Their app keeps the connection alive, pings and all, and never says who it is.
        let unseen = Net::start(|| {}, None);
        unseen.share.set_open(true);
        let (unseen_id, _) = open_room(&unseen, Some(invite));
        let unseen_id: EndpointId = unseen_id.parse().unwrap();
        wait(&host, "host link", |e| matches!(e, NetEvent::Linked).then_some(()));
        std::thread::sleep(Duration::from_secs(3));
        let download = Download::create(&folder.join("taken"), "film.mkv", size, &fingerprint).unwrap();
        let providers = Arc::new(Mutex::new(vec![host_id.parse().unwrap()]));
        unseen.send(Cmd::Fetch { download: download.clone(), providers });
        std::thread::sleep(Duration::from_secs(4));
        let taken_unseen = download.progress().0;

        // Now they take a seat, as every real app does on coming in.
        unseen.send(Cmd::Send(Body::Presence { name: "Carl".into(), position: None, paused: true, file: None, ready: false, watching: false, identity: Default::default(), since_ms: 1 }));
        let start = Instant::now();
        while !download.complete() && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let taken_seated = download.progress().0;
        assert!(host.share.serves(&unseen_id));
        // And when they leave, that is the end of it.
        unseen.send(Cmd::Leave);
        wait(&host, "the goodbye", |e| matches!(e, NetEvent::Message { body: Body::Bye, .. }).then_some(()));
        let gone = !host.share.serves(&unseen_id);
        download.cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
        std::fs::remove_dir_all(&folder).ok();
        assert_eq!(taken_unseen, 0, "the film went to someone who never showed themselves in the room");
        assert_eq!(taken_seated, size, "someone with a seat in the room could not fetch the film");
        assert!(gone, "someone who left the room is still served");
    }

    /// The whole room logic on top: a friend on a Lamma from before signing gets a seat and
    /// one notice, someone on today's Lamma gets none, and that a friend's Lamma signs is
    /// kept with the friend, for the evenings to come.
    #[test]
    fn the_room_knows_who_signs() {
        use crate::friends::{Film, Friends};
        use crate::session::{Link, Session};
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let folder = std::env::temp_dir().join(format!("lamma-signs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let film_file = folder.join("Some Film 2020.mkv");
        std::fs::write(&film_file, vec![7u8; 300_000]).unwrap();
        let film = Film { fingerprint: "f", title: "Some Film", poster: None };

        // Lina is a friend from earlier evenings, and her Lamma signed then.
        let lina = SecretKey::from_bytes(&[21u8; 32]).public().to_string();
        let mut friends = Friends::default();
        friends.note(&lina, "Lina", Default::default(), &film, 1_798_000_000);
        assert!(friends.set_signs(&lina) && !friends.set_signs(&lina));
        friends.save(&folder).unwrap();

        let mut ana = Session::new(egui::Context::default(), None, Some(folder.clone()));
        ana.name = "Ana".into();
        ana.tmdb_key = None; // never ask the internet from a test
        assert!(ana.net.signers.knows(&lina), "what was kept with the friend is not used");
        let run = |ana: &mut Session, what: &str, done: &dyn Fn(&Session) -> bool| {
            let start = Instant::now();
            while !done(ana) {
                assert!(start.elapsed() < Duration::from_secs(30), "waited too long for: {what}");
                let ctx = ana.ctx.clone();
                ana.tick(&ctx);
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        ana.open_path(&film_file.to_string_lossy());
        run(&mut ana, "the room to open", &|a| a.in_room());
        let Link::InRoom { invite } = &ana.link else { unreachable!() };
        let invite = invite.clone();
        let seat = |name: &str| Body::Presence { name: name.into(), position: None, paused: true, file: None, ready: false, watching: false, identity: Default::default(), since_ms: 1 };

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            // Ben has not updated: his Lamma signs nothing.
            let ben = Outsider::join(&invite).await;
            let ben_id = ben.id.to_string();
            ben.send(Outsider::message(ben.id, 1, seat("Ben"))).await;
            run(&mut ana, "Ben to have a seat", &|a| a.members.contains_key(&ben_id));
            assert!(ana.older_noticed.contains(&ben_id), "nothing said that Ben is on an older Lamma");
            assert!(!ana.net.signers.knows(&ben_id));

            // Carl has today's Lamma.
            let carl = Net::start(|| {}, None);
            let (carl_id, _) = open_room(&carl, Some(invite.clone()));
            wait(&carl, "Carl's link", |e| matches!(e, NetEvent::Linked).then_some(()));
            carl.send(Cmd::Send(seat("Carl")));
            run(&mut ana, "Carl to have a seat", &|a| a.members.contains_key(&carl_id));
            assert!(!ana.older_noticed.contains(&carl_id), "Carl's Lamma signs, and the room said it is an older one");
            assert!(ana.net.signers.knows(&carl_id));

            // They watch together, so Carl becomes a friend: that his Lamma signs is kept.
            ana.friends.note(&carl_id, "Carl", Default::default(), &film, 1_798_000_000);
            carl.send(Cmd::Send(seat("Carl")));
            run(&mut ana, "Carl's Lamma to be known to sign", &|a| a.friends.get(&carl_id).is_some_and(|f| f.signs));
            let kept = Friends::load(&folder);
            assert!(kept.get(&carl_id).is_some_and(|f| f.signs) && kept.get(&lina).is_some_and(|f| f.signs));
            assert!(ana.friends.get(&ben_id).is_none_or(|f| !f.signs));
        });
        std::fs::remove_dir_all(&folder).ok();
    }

    /// Film times and stars are numbers a film can have, or the message is not heard.
    #[test]
    fn a_number_no_film_has_is_not_heard() {
        let presence = |position: Option<f64>, duration: Option<f64>| Body::Presence {
            name: "a".into(),
            position,
            paused: true,
            file: duration.map(|duration| FileInfo { name: "f.mkv".into(), size: 1, fingerprint: "x".into(), duration, fetching: None, sharing: true }),
            ready: false,
            watching: false,
            identity: Default::default(),
            since_ms: 1,
        };
        let movie = |rating: f32| Body::Movie(crate::tmdb::MovieCard { title: "t".into(), year: "2020".into(), runtime: 90, rating, genres: Vec::new(), overview: String::new(), poster: None, backdrop: None });
        let show = |rating: f32| {
            Body::Show(crate::tmdb::ShowCard { id: 1, title: "t".into(), year: "2020".into(), anime: false, rating, genres: Vec::new(), overview: String::new(), poster: None, backdrop: None, season: 1, episode: 1, episode_name: String::new(), episode_overview: String::new(), runtime: 24, episodes: Vec::new(), seasons: 1 })
        };
        let with_time = |t: f64| {
            vec![
                presence(Some(t), None),
                presence(None, Some(t)),
                Body::Chat { id: 1, author: "u".into(), text: "hi".into(), movie_time: t, at: 1 },
                Body::Moment { id: 1, at: t, sticker: Sticker::Emoji("👋".into()) },
                Body::Seek { position: t },
                Body::Start { position: t },
                Body::Intro { start: t, length: 90.0 },
                Body::Intro { start: 0.0, length: t },
                Body::SkipIntro { position: t },
                Body::LastPlace { at: t },
                Body::LastPlaces { places: vec![("a".into(), "A".into(), Default::default(), 5.0, 1), ("b".into(), "B".into(), Default::default(), t, 1)] },
                Body::StartAt { position: t },
            ]
        };
        for good in [0.0, -0.0, 12.5, -3.0, 7199.9, 95_443.7, 1.0e7] {
            for body in with_time(good) {
                assert!(body.numbers_make_sense(), "{body:?}");
            }
        }
        for odd in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MAX, f64::MIN, 1.1e7, -1.1e7] {
            for body in with_time(odd) {
                assert!(!body.numbers_make_sense(), "{body:?}");
            }
        }
        for stars in [0.0, 6.9, 10.0] {
            assert!(movie(stars).numbers_make_sense() && show(stars).numbers_make_sense());
        }
        for stars in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 10.1, 1e30] {
            assert!(!movie(stars).numbers_make_sense() && !show(stars).numbers_make_sense(), "{stars}");
        }
        // What has no such number in it is heard as before.
        for body in [presence(None, None), Body::Ping, Body::Bye, Body::Play, Body::Pause, Body::SyncNow, Body::Cover { on: true }, Body::NextEpisode { season: u32::MAX, episode: u32::MAX }, Body::SkipFilter { kinds: 255, from_level: 255, shift: i32::MIN }] {
            assert!(body.numbers_make_sense(), "{body:?}");
        }
    }

    /// The bytes of a signed message start with the message exactly as before, so an app
    /// from before signing reads it; and the largest pieces we send still fit the room.
    /// Whatever bytes arrive in a room, reading them brings nothing down: a message is
    /// read, or it is not. Real messages with a few bytes changed, cut short or grown, and
    /// plain noise; the same ones every run.
    #[test]
    fn odd_bytes_from_the_room_are_read_or_left() {
        let key = SecretKey::from_bytes(&[5u8; 32]);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut roll = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let here = Body::Presence { name: "Ana".into(), position: Some(12.5), paused: true, file: None, ready: true, watching: false, identity: Default::default(), since_ms: 7 };
        let bodies = [here, chat(1, "hello"), Body::Seek { position: 61.0 }, Body::Subtitle { id: 3, name: "a.srt".into(), index: 0, total: 2, data: vec![7; 40] }, Body::Host { id: "someone".into() }, Body::Ping];
        let real: Vec<Vec<u8>> = bodies
            .into_iter()
            .map(|body| {
                let mut bytes = postcard::to_stdvec(&Wire { from: key.public(), nonce: 3, body }).unwrap();
                signed::sign(&key, &[9; 32], &mut bytes, 1, 1);
                bytes
            })
            .collect();
        let (mut read, mut signed_ones) = (0, 0);
        // Checking a signature is the slow part, so not too many.
        for round in 0..3_000 {
            let mut bytes = if round % 5 == 0 { (0..roll() % 300).map(|_| roll() as u8).collect() } else { real[roll() % real.len()].clone() };
            for _ in 0..roll() % 4 {
                match roll() % 4 {
                    0 if !bytes.is_empty() => {
                        let at = roll() % bytes.len();
                        bytes[at] ^= 1 << (roll() % 8);
                    }
                    1 if !bytes.is_empty() => {
                        let at = roll() % bytes.len();
                        let n = (bytes.len() - at).min(1 + roll() % 10);
                        bytes[at..at + n].fill(0xff);
                    }
                    2 => bytes.truncate(roll() % (bytes.len() + 1)),
                    _ => bytes.extend((0..roll() % 80).map(|_| roll() as u8)),
                }
            }
            // The same steps as in a room.
            let Ok((wire, rest)) = postcard::take_from_bytes::<Wire>(&bytes) else { continue };
            read += 1;
            let _ = wire.body.numbers_make_sense();
            signed_ones += usize::from(matches!(signed::read(&wire.from, &[9; 32], &bytes, bytes.len() - rest.len()), Tail::Signed { .. }));
        }
        // The test is worth something only if many were read, and some passed as signed.
        assert!(read > 600 && signed_ones > 60, "{read} read, {signed_ones} signed");
    }

    #[test]
    fn a_signed_message_is_the_old_message_with_more_after_it() {
        let key = SecretKey::from_bytes(&[5u8; 32]);
        let wire = Wire { from: key.public(), nonce: 3, body: chat(1, "hello") };
        let plain = postcard::to_stdvec(&wire).unwrap();
        let mut bytes = plain.clone();
        signed::sign(&key, &[9; 32], &mut bytes, 1, 1);
        assert_eq!(&bytes[..plain.len()], &plain[..]);
        // 0.3.0 reads with `from_bytes`, which stops where the message ends.
        let read: Wire = postcard::from_bytes(&bytes).unwrap();
        assert_eq!((read.from, read.nonce, read.body), (wire.from, wire.nonce, wire.body));
        let (_, rest) = postcard::take_from_bytes::<Wire>(&bytes).unwrap();
        assert_eq!(rest.len(), signed::TAIL);

        // iroh-gossip carries 4096 bytes a message by default; that leaves this much for ours.
        const MOST: usize = 4055;
        let name = "ف".repeat(80) + ".srt";
        for body in [
            Body::Subtitle { id: u64::MAX, name: name.clone(), index: u16::MAX, total: u16::MAX, data: vec![0xFF; 3000] },
            Body::Skips { id: u64::MAX, name, index: u16::MAX, total: u16::MAX, data: vec![0xFF; crate::skips::PIECE] },
        ] {
            let size = postcard::to_stdvec(&Wire { from: key.public(), nonce: u64::MAX, body }).unwrap().len() + signed::TAIL;
            assert!(size <= MOST, "a piece of {size} bytes does not fit one room message");
        }
    }
}
