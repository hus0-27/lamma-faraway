//! Fetching the movie from friends who have it.
//!
//! A friend's app serves pieces of the movie file it has open; ours asks
//! for them, writes them into a file of the right size, and the player
//! reads from that file while it fills. Pieces near where the player is
//! reading are asked for first, so the movie can be watched as it arrives
//! and seeking ahead simply changes what is fetched next.
//!
//! Pieces travel over direct, encrypted connections between room members
//! (never through the chat messages), and only people with a seat in the room are served
//! (holding the invite is not enough, they have to be there for everyone to see), and for an
//! evening's film (see `tonight`) the people of that evening, with or without a room.
//!
//! All of it is locked for now (see `lock`): `FileShare` then gives nothing to anyone, and the
//! network starts no fetch.

use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler};
use iroh::{Endpoint, EndpointId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const ALPN: &[u8] = b"lamma/file/1";
/// The movie travels in pieces of this many bytes.
pub const PIECE: u64 = 1024 * 1024;
/// Requests in flight at once.
const WORKERS: usize = 6;
/// How many times over one person is sent the same film. Enough for every fetch a Lamma
/// makes (a piece asked again after a stall, the film fetched again after deleting it), and
/// an end to asking for ever.
const TIMES_OVER: u64 = 3;
/// A piece that hasn't moved for this long is asked for again.
const STALE: Duration = Duration::from_secs(20);
/// A friend who sends nothing for this long has gone.
const SILENCE: Duration = Duration::from_secs(30);
/// And one whose piece takes longer than this is given up on, however busy it looks: on the
/// slowest road we know a piece takes a minute.
const TOO_SLOW: Duration = Duration::from_secs(5 * 60);

#[derive(Serialize, Deserialize)]
struct Request {
    fingerprint: String,
    offset: u64,
    len: u32,
}

// ---------------------------------------------------------------------------
// Serving our file to friends

/// What this app is willing to send, and to whom. Shared between the window
/// (which decides) and the network (which serves).
#[derive(Debug)]
pub struct FileShare {
    /// Whether films go from friend to friend at all (see `lock`).
    open: AtomicBool,
    offered: Mutex<Option<(String, PathBuf)>>,
    allowed: AtomicBool,
    members: Mutex<HashSet<EndpointId>>,
    sent: Mutex<HashMap<String, u64>>,
    /// Bytes each person has asked for of each film (by fingerprint), while we are in the room.
    asked: Mutex<HashMap<(EndpointId, String), u64>>,
    evenings: Mutex<Vec<Given>>,
}

/// An evening's film: given to the people of that evening, in a room or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub fingerprint: String,
    pub path: PathBuf,
    pub people: HashSet<EndpointId>,
}

impl Default for FileShare {
    fn default() -> Self {
        Self::new(crate::lock::open())
    }
}

impl FileShare {
    pub fn new(open: bool) -> Self {
        Self { open: AtomicBool::new(open), offered: Default::default(), allowed: Default::default(), members: Default::default(), sent: Default::default(), asked: Default::default(), evenings: Default::default() }
    }

    /// Whether films go from friend to friend at all: given, asked for or carried on with.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    /// Only for tests, of the core and of the phone.
    #[doc(hidden)]
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// The films we give for an evening, and to whom. Anyone or anything not named here gets
    /// nothing more, from the next piece on.
    pub fn set_evenings(&self, given: Vec<Given>) {
        *self.evenings.lock().unwrap() = given;
    }

    /// How many evenings' films go out from here.
    #[cfg(test)]
    pub fn gives_away(&self) -> usize {
        self.evenings.lock().unwrap().len()
    }

    /// Whether this person may ask us for anything at all.
    fn knows(&self, id: &EndpointId) -> bool {
        self.is_open() && (self.members.lock().unwrap().contains(id) || self.evenings.lock().unwrap().iter().any(|g| g.people.contains(id)))
    }

    /// The file this person may have pieces of, if it is the one they ask for.
    fn file_for(&self, id: &EndpointId, fingerprint: &str) -> Option<PathBuf> {
        if !self.is_open() {
            return None;
        }
        let in_room = self.members.lock().unwrap().contains(id) && self.allowed.load(Ordering::Relaxed);
        let offered = self.offered.lock().unwrap().clone().filter(|(f, _)| in_room && f == fingerprint).map(|(_, path)| path);
        offered.or_else(|| self.evenings.lock().unwrap().iter().find(|g| g.fingerprint == fingerprint && g.people.contains(id)).map(|g| g.path.clone()))
    }

    /// The file we have open (fingerprint and path), or none.
    pub fn offer(&self, file: Option<(String, PathBuf)>) {
        *self.offered.lock().unwrap() = file;
    }

    pub fn set_allowed(&self, allowed: bool) {
        self.allowed.store(allowed, Ordering::Relaxed);
    }

    /// Someone with a seat in the current room: they said who they are, so everyone sees them.
    pub fn admit(&self, id: EndpointId) {
        self.members.lock().unwrap().insert(id);
    }

    /// They left the room, or their seat is gone: nothing more for them.
    pub fn forget(&self, id: &EndpointId) {
        self.members.lock().unwrap().remove(id);
    }

    /// Whether this person would be sent the film now.
    pub fn serves(&self, id: &EndpointId) -> bool {
        self.members.lock().unwrap().contains(id)
    }

    pub fn leave_room(&self) {
        self.members.lock().unwrap().clear();
        self.sent.lock().unwrap().clear();
        self.asked.lock().unwrap().clear();
    }

    /// Whether `who` may still be sent `len` more bytes of this film of `size` bytes: counted
    /// here, before anything is read, so many askings at once cannot get past it together.
    fn still_gives(&self, who: EndpointId, fingerprint: &str, len: u64, size: u64) -> bool {
        let mut asked = self.asked.lock().unwrap();
        let had = asked.entry((who, fingerprint.to_string())).or_default();
        // A film whose size cannot be told is not counted.
        if size > 0 && *had + len > TIMES_OVER * size.max(PIECE) {
            return false;
        }
        *had += len;
        true
    }

    /// Bytes sent so far, per room member id.
    pub fn sent(&self) -> HashMap<String, u64> {
        self.sent.lock().unwrap().clone()
    }
}

#[derive(Debug, Clone)]
pub struct FileServer(pub Arc<FileShare>);

impl ProtocolHandler for FileServer {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let remote = connection.remote_id();
        if !self.0.knows(&remote) {
            // At once, so that nobody waits for an answer.
            connection.close(1u32.into(), b"not in this room");
            return Ok(());
        }
        while let Ok((send, recv)) = connection.accept_bi().await {
            let share = self.0.clone();
            tokio::spawn(async move {
                let _ = serve(share, remote, send, recv).await;
            });
        }
        Ok(())
    }
}

async fn serve(share: Arc<FileShare>, remote: EndpointId, mut send: iroh::endpoint::SendStream, mut recv: iroh::endpoint::RecvStream) -> Result<(), String> {
    let bytes = recv.read_to_end(1024).await.map_err(|e| e.to_string())?;
    let request: Request = postcard::from_bytes(&bytes).map_err(|e| e.to_string())?;
    // Asked again for every piece: someone who was in the room earlier gets
    // nothing more once we have left it.
    let path = share.file_for(&remote, &request.fingerprint).filter(|_| u64::from(request.len) <= PIECE);
    // Nothing to send: closing the stream empty tells the asker so.
    let Some(path) = path else { return send.finish().map_err(|e| e.to_string()) };
    // Test only: serve slowly, to watch a fetch fill up.
    if let Some(ms) = std::env::var("LAMMA_SERVE_DELAY").ok().and_then(|v| v.parse::<u64>().ok()) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }
    let counted = share.clone();
    let data = tokio::task::spawn_blocking(move || -> std::io::Result<Option<Vec<u8>>> {
        let mut file = crate::media::open_film(&path.to_string_lossy())?;
        if !counted.still_gives(remote, &request.fingerprint, u64::from(request.len), file.metadata()?.len()) {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(request.offset))?;
        let mut data = vec![0u8; request.len as usize];
        file.read_exact(&mut data)?;
        Ok(Some(data))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    // They have had this film several times over: nothing more of it.
    let Some(data) = data else { return send.finish().map_err(|e| e.to_string()) };
    // For tests: LAMMA_FETCH_KBPS slows sending down to a home-internet pace, in a trickle as a slow road does.
    let kbps = std::env::var("LAMMA_FETCH_KBPS").ok().and_then(|v| v.parse::<f64>().ok());
    for part in data.chunks(if kbps.is_some() { 16 * 1024 } else { data.len().max(1) }) {
        if let Some(kbps) = kbps {
            tokio::time::sleep(Duration::from_secs_f64(part.len() as f64 / 1000.0 / kbps * WORKERS as f64)).await;
        }
        send.write_all(part).await.map_err(|e| e.to_string())?;
    }
    send.finish().map_err(|e| e.to_string())?;
    if share.members.lock().unwrap().contains(&remote) {
        *share.sent.lock().unwrap().entry(remote.to_string()).or_default() += data.len() as u64;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The file being fetched

struct State {
    have: Vec<bool>,
    asked: Vec<Option<Instant>>,
    /// The piece the player is waiting for, or reading towards.
    want: usize,
    done: u64,
    /// (when, bytes) of recent pieces, for the speed shown on screen.
    recent: VecDeque<(Instant, u64)>,
    unsaved: usize,
}

/// A movie file that is arriving piece by piece.
pub struct Download {
    pub fingerprint: String,
    pub name: String,
    pub size: u64,
    pub path: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
    file: Mutex<File>,
    pub cancelled: AtomicBool,
    /// What arrived first is not a film (see `media::can_be_a_film`): the fetch has stopped.
    refused: AtomicBool,
    /// There is no room left to keep what arrives: the fetch has stopped.
    full: AtomicBool,
    /// It comes through a relay: the two homes can't connect directly.
    pub slow: AtomicBool,
    /// Bytes that came in since it started here, whole pieces or not. On a slow road the pieces
    /// land several at once, so counting those would say a different speed every time.
    pub heard: AtomicU64,
}

/// No film is larger than this (256 GB), and none is empty.
pub const LARGEST: u64 = 256 * 1024 * 1024 * 1024;
/// How many films may share one name in the folder: "Film.mkv", "Film (2).mkv", and so on.
const SAME_NAME: usize = 99;

/// What a fetch finds under the name it wants.
enum Found {
    /// Nothing: the file is made new.
    Free,
    /// The unfinished fetch of this very film: these pieces are in.
    Unfinished(Vec<bool>),
    /// This very film, whole.
    Whole,
}

#[derive(Serialize, Deserialize)]
struct Marker {
    fingerprint: String,
    size: u64,
    have: Vec<bool>,
}

/// The note kept beside a partly fetched file, listing which pieces are in.
pub fn marker_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".lamma-part");
    path.with_file_name(name)
}

/// The endings a fetched film keeps: videos, which a double click opens in a player.
const VIDEO: [&str; 13] = ["mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "mpg", "mpeg", "wmv", "flv", "ogv"];
/// Names Windows keeps for its devices, whatever ending follows.
const DEVICES: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];

/// The name a fetched film is saved under. The friend's app offers the name, so only its
/// plain part is kept (no folders, no odd characters), and it always ends the way a video
/// does: any other ending gets ".mkv" after it. What lands in the films folder is then
/// never something a double click would run, whatever it was called. (Lamma itself plays a
/// film by what is in it, not by its ending.)
pub fn film_name(offered: &str) -> String {
    let base = offered.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = base.chars().filter(|c| c.is_alphanumeric() || " .-_()[]'".contains(*c)).take(120).collect();
    // Windows drops dots and spaces at the end of a name by itself: the ending is what is before them.
    let mut name = kept.trim_end_matches(['.', ' ']).to_string();
    if name.trim_matches('.').trim().is_empty() {
        return "movie.mkv".to_string();
    }
    // A name is something before a dot and an ending after it: ".mkv" alone is a hidden
    // file with no ending at all.
    let ending = name.rsplit_once('.').filter(|(before, _)| !before.trim_matches(['.', ' ']).is_empty()).map(|(_, ending)| ending.to_ascii_lowercase());
    if !ending.is_some_and(|ending| VIDEO.contains(&ending.as_str())) {
        name.push_str(".mkv");
    }
    let first = name.split('.').next().unwrap_or_default().trim().to_ascii_lowercase();
    if DEVICES.contains(&first.as_str()) {
        name.insert(0, '_');
    }
    name
}

impl Download {
    /// Start, or pick up again, fetching a file into `folder`.
    ///
    /// The friend's app says how the film is called and how large it is. A size no film has
    /// is refused. A file that is already in the folder under that name is never written
    /// to, unless it is the unfinished fetch of this very film: the new film is saved
    /// beside it as "Name (2).mkv". If this very film is already there, whole, it is used
    /// as it is and nothing is fetched.
    pub fn create(folder: &Path, name: &str, size: u64, fingerprint: &str) -> std::io::Result<Arc<Self>> {
        if size == 0 || size > LARGEST {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        std::fs::create_dir_all(folder)?;
        let pieces = size.div_ceil(PIECE) as usize;
        let wanted = film_name(name);
        let (stem, ending) = wanted.rsplit_once('.').unwrap_or((&wanted, "mkv"));
        let place = (1..=SAME_NAME).find_map(|n| {
            let path = folder.join(if n == 1 { wanted.clone() } else { format!("{stem} ({n}).{ending}") });
            let marker: Option<Marker> = std::fs::read(marker_path(&path)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
            // A link under that name leads to someone's file: it counts as taken.
            let found = match (path.symlink_metadata(), marker) {
                (Err(_), _) => Found::Free,
                (Ok(there), Some(m)) if there.is_file() && m.fingerprint == fingerprint && m.size == size && m.have.len() == pieces => Found::Unfinished(m.have),
                (Ok(there), None) if there.is_file() && there.len() == size && crate::media::LocalFile::open(&path.to_string_lossy()).is_ok_and(|film| film.fingerprint == fingerprint) => Found::Whole,
                _ => return None,
            };
            Some((path, found))
        });
        let Some((path, found)) = place else { return Err(std::io::ErrorKind::AlreadyExists.into()) };
        let (file, mut have) = match found {
            Found::Free => {
                let file = OpenOptions::new().read(true).write(true).create_new(true).open(&path)?;
                // Pieces arrive out of order (the end of the film comes early). On Windows a
                // plain file would be filled with zeros up to each piece first, which for a big
                // film takes minutes; a sparse file skips that.
                #[cfg(windows)]
                mark_sparse(&file);
                file.set_len(size)?;
                (file, vec![false; pieces])
            }
            // Pick up where an earlier fetch of the same file stopped.
            Found::Unfinished(have) => {
                let file = OpenOptions::new().read(true).write(true).open(&path)?;
                file.set_len(size)?;
                (file, have)
            }
            Found::Whole => (File::open(&path)?, vec![true; pieces]),
        };
        // A start that arrived earlier is looked at like one that arrives now: if it is
        // not a film's, nothing of the earlier fetch is used.
        if have.first() == Some(&true) && !crate::media::start_of(&path.to_string_lossy()).is_ok_and(|start| crate::media::can_be_a_film(&start)) {
            have = vec![false; pieces];
        }
        let done = have.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| piece_len(size, i)).sum();
        let download = Arc::new(Self {
            fingerprint: fingerprint.to_string(),
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            size,
            path,
            state: Mutex::new(State { asked: vec![None; pieces], have, want: 0, done, recent: VecDeque::new(), unsaved: 0 }),
            changed: Condvar::new(),
            file: Mutex::new(file),
            cancelled: AtomicBool::new(false),
            refused: AtomicBool::new(false),
            full: AtomicBool::new(false),
            slow: AtomicBool::new(false),
            heard: AtomicU64::new(0),
        });
        download.save_marker();
        Ok(download)
    }

    /// Stop here. What has arrived stays, and `create` picks it up again.
    pub fn stop(&self) {
        self.save_marker();
        self.cancelled.store(true, Ordering::Relaxed);
        self.wake();
    }

    fn save_marker(&self) {
        let state = self.state.lock().unwrap();
        // Once stopped, another fetch may already have the file: the note is theirs now.
        if self.cancelled.load(Ordering::Relaxed) && !self.refused() {
            return;
        }
        if self.refused() || state.have.iter().all(|h| *h) {
            let _ = std::fs::remove_file(marker_path(&self.path));
        } else if let Ok(bytes) = serde_json::to_vec(&Marker { fingerprint: self.fingerprint.clone(), size: self.size, have: state.have.clone() }) {
            let _ = std::fs::write(marker_path(&self.path), bytes);
        }
    }

    pub fn complete(&self) -> bool {
        self.state.lock().unwrap().have.iter().all(|h| *h)
    }

    /// (bytes arrived, total bytes).
    pub fn progress(&self) -> (u64, u64) {
        (self.state.lock().unwrap().done, self.size)
    }

    /// Bytes per second over the last few seconds.
    pub fn speed(&self) -> f64 {
        let mut state = self.state.lock().unwrap();
        while state.recent.front().is_some_and(|(at, _)| at.elapsed() > Duration::from_secs(5)) {
            state.recent.pop_front();
        }
        state.recent.iter().map(|(_, bytes)| *bytes as f64).sum::<f64>() / 5.0
    }

    /// Enough has arrived to start watching: the beginning of the file and
    /// its end (where video files keep their index).
    pub fn playable(&self) -> bool {
        let state = self.state.lock().unwrap();
        let n = state.have.len();
        n == 0 || (state.have[..n.min(24)].iter().all(|h| *h) && state.have[n - 1])
    }

    /// The next piece to ask a friend for: first the one the player is waiting
    /// on, then the very beginning and end of the file, then onward from where
    /// the player is reading, then everything else.
    pub fn next_piece(&self) -> Option<(usize, u64, u32)> {
        let mut state = self.state.lock().unwrap();
        let n = state.have.len();
        let free = |state: &State, i: usize| !state.have[i] && state.asked[i].is_none_or(|at| at.elapsed() > STALE);
        let order = [state.want].into_iter().chain(0..n.min(4)).chain(n.saturating_sub(2)..n).chain(state.want..n).chain(0..state.want);
        let piece = order.filter(|i| *i < n).find(|i| free(&state, *i))?;
        state.asked[piece] = Some(Instant::now());
        Some((piece, piece as u64 * PIECE, piece_len(self.size, piece) as u32))
    }

    /// Some of this piece just came in: slow, but on its way, so nobody else asks for it.
    fn moving(&self, piece: usize) {
        self.state.lock().unwrap().asked[piece] = Some(Instant::now());
    }

    /// A request failed; let the piece be asked for again.
    pub fn release(&self, piece: usize) {
        self.state.lock().unwrap().asked[piece] = None;
    }

    /// True once the film's start has arrived and is not a film's: the fetch has stopped
    /// by itself, and nothing of it was given to the player.
    pub fn refused(&self) -> bool {
        self.refused.load(Ordering::Relaxed)
    }

    /// There was no room left to keep a piece. The fetch has stopped; what arrived stays,
    /// with its note, and a later fetch of the film goes on from there.
    pub fn full(&self) -> bool {
        self.full.load(Ordering::Relaxed)
    }

    pub fn store(&self, piece: usize, data: &[u8]) -> std::io::Result<()> {
        if data.len() as u64 != piece_len(self.size, piece) {
            return Err(std::io::Error::other("piece has the wrong length"));
        }
        // The film's start is looked at before it is kept, and so before the player (which
        // waits for it) reads a byte: text or a list of other files is not a film. Nothing
        // of such a fetch is kept, and nothing more of it is written.
        if self.refused() || (piece == 0 && !crate::media::can_be_a_film(data)) {
            self.refused.store(true, Ordering::Relaxed);
            self.cancelled.store(true, Ordering::Relaxed);
            let _ = self.file.lock().unwrap().set_len(0);
            self.changed.notify_all();
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let written = {
            let mut file = self.file.lock().unwrap();
            file.seek(SeekFrom::Start(piece as u64 * PIECE)).and_then(|_| file.write_all(data))
        };
        if let Err(error) = written {
            // No room left: asking for the piece again cannot help.
            if matches!(error.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded | std::io::ErrorKind::FileTooLarge) {
                self.full.store(true, Ordering::Relaxed);
                // What did arrive is noted, to go on from.
                self.save_marker();
                self.cancelled.store(true, Ordering::Relaxed);
                self.changed.notify_all();
            }
            return Err(error);
        }
        let save = {
            let mut state = self.state.lock().unwrap();
            if !state.have[piece] {
                state.have[piece] = true;
                state.done += data.len() as u64;
                state.recent.push_back((Instant::now(), data.len() as u64));
                state.unsaved += 1;
            }
            let all = state.have.iter().all(|h| *h);
            let save = all || state.unsaved >= 8;
            if save {
                state.unsaved = 0;
            }
            save
        };
        self.changed.notify_all();
        if save {
            self.save_marker();
        }
        Ok(())
    }

    /// Read for the player. Waits until the bytes at `offset` have arrived,
    /// and tells the fetcher that this is where they are wanted. Returns the
    /// number of bytes read, 0 at the end of the file, or -1 if cancelled.
    pub fn read_at(&self, offset: u64, buffer: &mut [u8], cancel: &AtomicBool) -> i64 {
        if offset >= self.size || buffer.is_empty() {
            return 0;
        }
        let piece = (offset / PIECE) as usize;
        let mut state = self.state.lock().unwrap();
        state.want = piece;
        while !state.have[piece] {
            if cancel.load(Ordering::Relaxed) || self.cancelled.load(Ordering::Relaxed) {
                return -1;
            }
            state = self.changed.wait_timeout(state, Duration::from_millis(200)).unwrap().0;
            state.want = piece;
        }
        drop(state);
        // Never read past the end of the piece we know is there.
        let until = ((piece as u64 + 1) * PIECE).min(self.size);
        let wanted = buffer.len().min((until - offset) as usize);
        let mut file = self.file.lock().unwrap();
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return -1;
        }
        match file.read(&mut buffer[..wanted]) {
            Ok(n) => n as i64,
            Err(_) => -1,
        }
    }

    /// Stop any player read that is waiting on this download.
    pub fn wake(&self) {
        self.changed.notify_all();
    }

    /// For the player's own tests: count a piece written straight into the file as arrived,
    /// without the look that `store` takes at it.
    #[cfg(test)]
    pub(crate) fn arrived_unchecked(&self, piece: usize) {
        self.state.lock().unwrap().have[piece] = true;
        self.changed.notify_all();
    }
}

fn piece_len(size: u64, piece: usize) -> u64 {
    (size - piece as u64 * PIECE).min(PIECE)
}

// ---------------------------------------------------------------------------
// Asking friends for pieces

/// Fetch until the file is whole or the download is cancelled. `providers`
/// is the list of room members who have the file; it may change while we run.
pub async fn run(endpoint: Endpoint, download: Arc<Download>, providers: Arc<Mutex<Vec<EndpointId>>>) {
    let connections: Arc<tokio::sync::Mutex<HashMap<EndpointId, Connection>>> = Arc::default();
    let mut workers = Vec::new();
    for worker in 0..WORKERS {
        let (endpoint, download, providers, connections) = (endpoint.clone(), download.clone(), providers.clone(), connections.clone());
        workers.push(tokio::spawn(async move {
            let mut turn = worker;
            while !download.complete() && !download.cancelled.load(Ordering::Relaxed) {
                let provider = {
                    let list = providers.lock().unwrap();
                    (!list.is_empty()).then(|| list[turn % list.len()])
                };
                turn += 1;
                // Only with someone to ask: a piece taken for nobody stays taken for a while.
                let Some((provider, (piece, offset, len))) = provider.and_then(|p| Some((p, download.next_piece()?))) else {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    continue;
                };
                let moving = |connection: &Connection, n: usize| {
                    download.moving(piece);
                    download.heard.fetch_add(n as u64, Ordering::Relaxed);
                    download.slow.store(through_a_relay(connection), Ordering::Relaxed);
                };
                let stored = match read_piece(&endpoint, &connections, provider, &download.fingerprint, offset, len, moving).await {
                    Ok(data) => download.store(piece, &data).is_ok(),
                    Err(_) => false,
                };
                if !stored {
                    download.release(piece);
                    connections.lock().await.remove(&provider);
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        }));
    }
    for worker in workers {
        let _ = worker.await;
    }
    download.save_marker();
}

fn through_a_relay(connection: &Connection) -> bool {
    connection.paths().iter().any(|p| p.is_selected() && p.is_relay())
}

/// How fast a film would come from this friend: bytes a second, and whether it goes through a
/// relay. Tried with its first few pieces, which are thrown away; 25 seconds at most.
pub async fn measure(endpoint: &Endpoint, provider: EndpointId, fingerprint: &str, size: u64) -> Option<(f64, bool)> {
    let (connections, bytes, slow) = (tokio::sync::Mutex::default(), AtomicU64::new(0), AtomicBool::new(false));
    let since = Mutex::new(None);
    let one = |piece: usize| {
        let heard = |connection: &Connection, n: usize| {
            slow.store(through_a_relay(connection), Ordering::Relaxed);
            // The clock starts with the first bytes: getting through to them isn't the speed.
            let mut since = since.lock().unwrap();
            if since.is_some() {
                bytes.fetch_add(n as u64, Ordering::Relaxed);
            }
            since.get_or_insert_with(Instant::now);
        };
        read_piece(endpoint, &connections, provider, fingerprint, piece as u64 * PIECE, piece_len(size, piece) as u32, heard)
    };
    // Several at once, as the film itself will come: one at a time says far too little.
    let tries = n0_future::join_all((0..size.div_ceil(PIECE).min(WORKERS as u64) as usize).map(one));
    let _ = tokio::time::timeout(Duration::from_secs(25), tries).await;
    let taken = since.into_inner().unwrap()?.elapsed().as_secs_f64().max(0.05);
    let bytes = bytes.into_inner();
    (bytes > 0).then(|| (bytes as f64 / taken, slow.into_inner()))
}

#[cfg(test)]
async fn fetch_piece(
    endpoint: &Endpoint,
    connections: &tokio::sync::Mutex<HashMap<EndpointId, Connection>>,
    provider: EndpointId,
    fingerprint: &str,
    offset: u64,
    len: u32,
) -> Result<Vec<u8>, String> {
    read_piece(endpoint, connections, provider, fingerprint, offset, len, |_, _| {}).await
}

/// Ask one friend for one piece. `moving` hears of every part of it that comes in: on a slow
/// road a piece may take minutes, and only silence means trouble.
async fn read_piece(
    endpoint: &Endpoint,
    connections: &tokio::sync::Mutex<HashMap<EndpointId, Connection>>,
    provider: EndpointId,
    fingerprint: &str,
    offset: u64,
    len: u32,
    moving: impl Fn(&Connection, usize),
) -> Result<Vec<u8>, String> {
    let connection = {
        let mut open = connections.lock().await;
        match open.get(&provider) {
            Some(connection) => connection.clone(),
            None => {
                let connection = tokio::time::timeout(Duration::from_secs(15), endpoint.connect(provider, ALPN)).await.map_err(|_| "timed out")?.map_err(|e| e.to_string())?;
                open.insert(provider, connection.clone());
                connection
            }
        }
    };
    let request = postcard::to_stdvec(&Request { fingerprint: fingerprint.to_string(), offset, len }).map_err(|e| e.to_string())?;
    let exchange = async {
        let (mut send, mut recv) = connection.open_bi().await.map_err(|e| e.to_string())?;
        send.write_all(&request).await.map_err(|e| e.to_string())?;
        send.finish().map_err(|e| e.to_string())?;
        let mut data = vec![0u8; len as usize];
        let mut filled = 0;
        while filled < data.len() {
            let part = tokio::time::timeout(SILENCE, recv.read(&mut data[filled..])).await.map_err(|_| "timed out")?;
            let Some(n) = part.map_err(|e| e.to_string())? else { return Err("the friend did not send this piece".to_string()) };
            filled += n;
            moving(&connection, n);
        }
        Ok(data)
    };
    tokio::time::timeout(TOO_SLOW, exchange).await.map_err(|_| "timed out".to_string())?
}

#[cfg(windows)]
fn mark_sparse(file: &File) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    let mut returned = 0u32;
    // If the disk cannot do sparse files the call fails and the file is simply a plain one.
    unsafe {
        DeviceIoControl(file.as_raw_handle() as _, FSCTL_SET_SPARSE, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::RelayMode;
    use iroh::endpoint::presets;
    use iroh::protocol::Router;

    fn sample(bytes: usize) -> Vec<u8> {
        (0..bytes as u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect()
    }

    /// One app has the file, the other fetches it. While it arrives, a
    /// "player" reads from the middle and gets the right bytes; at the end
    /// the copy is identical and can be told so by its fingerprint.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_friend_fetches_the_whole_file_and_can_read_it_meanwhile() {
        let folder = std::env::temp_dir().join(format!("lamma-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let original = sample(5 * PIECE as usize + 12_345);
        let source = folder.join("source movie.mkv");
        std::fs::write(&source, &original).unwrap();
        let (_, fingerprint) = crate::media::fingerprint(source.to_str().unwrap()).unwrap();

        let giver = Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).bind().await.unwrap();
        let share = Arc::new(FileShare::new(true));
        share.offer(Some((fingerprint.clone(), source.clone())));
        share.set_allowed(true);
        let _router = Router::builder(giver.clone()).accept(ALPN, FileServer(share.clone())).spawn();
        tokio::time::sleep(Duration::from_millis(300)).await;

        let download = Download::create(&folder.join("fetched"), "source movie.mkv", original.len() as u64, &fingerprint).unwrap();
        assert!(!download.playable());
        let providers = Arc::new(Mutex::new(vec![giver.id()]));
        let lookup = iroh::address_lookup::memory::MemoryLookup::new();
        lookup.add_endpoint_info(giver.addr());
        let taker = Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).address_lookup(lookup).bind().await.unwrap();

        // Not in the room yet: nothing is served.
        let refused = fetch_piece(&taker, &Default::default(), giver.id(), &fingerprint, 0, 1024).await;
        assert!(refused.is_err());
        share.admit(taker.id());

        // The player asks for the middle of the file before anything has arrived.
        let reader = { let download = download.clone(); std::thread::spawn(move || {
            let mut buffer = vec![0u8; 4096];
            let n = download.read_at(3 * PIECE + 100, &mut buffer, &AtomicBool::new(false));
            (n, buffer)
        }) };
        run(taker.clone(), download.clone(), providers).await;
        let (n, buffer) = reader.join().unwrap();
        assert_eq!(n, 4096);
        assert_eq!(buffer, original[3 * PIECE as usize + 100..3 * PIECE as usize + 100 + 4096]);

        assert!(download.complete() && download.playable());
        assert_eq!(std::fs::read(&download.path).unwrap(), original);
        assert_eq!(crate::media::fingerprint(download.path.to_str().unwrap()).unwrap().1, fingerprint);
        assert!(!marker_path(&download.path).exists(), "the part note is removed once the file is whole");
        assert_eq!(share.sent().values().sum::<u64>(), original.len() as u64);

        // Once the giver has left the room, or switched sharing off, the same
        // connection gets nothing more.
        let kept = tokio::sync::Mutex::new(HashMap::new());
        assert!(fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, 1024).await.is_ok());
        share.set_allowed(false);
        assert!(fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, 1024).await.is_err());
        share.set_allowed(true);
        share.leave_room();
        assert!(fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, 1024).await.is_err());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// Someone in the room may fetch the film, and fetch it again. They cannot keep a
    /// friend's computer sending for as long as they sit there.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn one_person_is_sent_a_film_only_a_few_times_over() {
        let folder = std::env::temp_dir().join(format!("lamma-times-over-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (film, other) = (folder.join("film.mkv"), folder.join("other.mkv"));
        std::fs::write(&film, sample(2 * PIECE as usize)).unwrap();
        std::fs::write(&other, sample(2 * PIECE as usize + 1)).unwrap();
        let (_, fingerprint) = crate::media::fingerprint(film.to_str().unwrap()).unwrap();
        let (_, second) = crate::media::fingerprint(other.to_str().unwrap()).unwrap();

        let giver = Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).bind().await.unwrap();
        let share = Arc::new(FileShare::new(true));
        share.offer(Some((fingerprint.clone(), film.clone())));
        share.set_allowed(true);
        let _router = Router::builder(giver.clone()).accept(ALPN, FileServer(share.clone())).spawn();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let lookup = iroh::address_lookup::memory::MemoryLookup::new();
        lookup.add_endpoint_info(giver.addr());
        let taker = Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).address_lookup(lookup).bind().await.unwrap();
        share.admit(taker.id());

        // The same megabyte, asked for again and again.
        let kept = tokio::sync::Mutex::new(HashMap::new());
        let mut given = 0;
        while given < 40 && fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, PIECE as u32).await.is_ok() {
            given += 1;
        }
        assert_eq!(given, (TIMES_OVER * 2) as usize, "a film of two megabytes was sent {given} megabytes over");
        // Another film is another count, and a new evening starts from nothing.
        share.offer(Some((second.clone(), other.clone())));
        assert!(fetch_piece(&taker, &kept, giver.id(), &second, 0, 1024).await.is_ok());
        share.offer(Some((fingerprint.clone(), film.clone())));
        assert!(fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, 1024).await.is_err());
        share.leave_room();
        share.admit(taker.id());
        assert!(fetch_piece(&taker, &kept, giver.id(), &fingerprint, 0, 1024).await.is_ok());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// Outside any room: the evening's people get the evening's film and nothing else, and
    /// nothing more once it is no longer given.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_evenings_film_is_given_without_a_room_to_its_people_only() {
        let folder = std::env::temp_dir().join(format!("lamma-evening-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (film, other) = (folder.join("film.mkv"), folder.join("other.mkv"));
        std::fs::write(&film, sample(PIECE as usize + 77)).unwrap();
        std::fs::write(&other, sample(4096)).unwrap();
        let giver = Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).bind().await.unwrap();
        let share = Arc::new(FileShare::new(true));
        let _router = Router::builder(giver.clone()).accept(ALPN, FileServer(share.clone())).spawn();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let lookup = iroh::address_lookup::memory::MemoryLookup::new();
        lookup.add_endpoint_info(giver.addr());
        let person = || async { Endpoint::builder(presets::N0).relay_mode(RelayMode::Disabled).address_lookup(lookup.clone()).bind().await.unwrap() };
        let (friend, stranger) = (person().await, person().await);
        let given = Given { fingerprint: "film".into(), path: film.clone(), people: HashSet::from([friend.id()]) };
        share.set_evenings(vec![given]);
        // A film open here, which only a room would offer.
        share.offer(Some(("other".into(), other)));
        share.set_allowed(true);

        assert!(fetch_piece(&stranger, &Default::default(), giver.id(), "film", 0, 1024).await.is_err());
        let kept = tokio::sync::Mutex::new(HashMap::new());
        assert!(fetch_piece(&friend, &kept, giver.id(), "film", 0, 1024).await.is_ok());
        assert!(fetch_piece(&friend, &kept, giver.id(), "other", 0, 1024).await.is_err());
        let (rate, slow) = measure(&friend, giver.id(), "film", PIECE + 77).await.unwrap();
        assert!(rate > 0.0 && !slow);
        // Nobody to ask at first: once there is, every piece is asked for at once.
        let (size, fingerprint) = crate::media::fingerprint(film.to_str().unwrap()).unwrap();
        share.set_evenings(vec![Given { fingerprint: fingerprint.clone(), path: film.clone(), people: HashSet::from([friend.id()]) }]);
        let download = Download::create(&folder.join("fetched"), "film.mkv", size, &fingerprint).unwrap();
        let providers: Arc<Mutex<Vec<EndpointId>>> = Arc::default();
        let coming = tokio::spawn(run(friend.clone(), download.clone(), providers.clone()));
        tokio::time::sleep(Duration::from_millis(500)).await;
        providers.lock().unwrap().push(giver.id());
        tokio::time::timeout(STALE / 2, coming).await.expect("no piece waits for nobody").unwrap();
        assert!(download.complete());
        share.set_evenings(vec![Given { fingerprint: "film".into(), path: film.clone(), people: HashSet::from([friend.id()]) }]);
        // Leaving a room has nothing to do with it; no longer giving it does.
        share.leave_room();
        assert!(fetch_piece(&friend, &kept, giver.id(), "film", 0, 1024).await.is_ok());
        share.set_evenings(Vec::new());
        assert!(fetch_piece(&friend, &kept, giver.id(), "film", 0, 1024).await.is_err());
        assert!(share.sent().is_empty(), "only the room's sending is announced");
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_film_that_is_here_already_is_never_written_over() {
        let folder = std::env::temp_dir().join(format!("lamma-here-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let film = folder.join("film.mkv");
        std::fs::write(&film, sample(5000)).unwrap();
        let (size, fingerprint) = crate::media::fingerprint(film.to_str().unwrap()).unwrap();
        let same = Download::create(&folder, "film.mkv", size, &fingerprint).unwrap();
        assert!(same.complete() && same.path == film);
        let other = Download::create(&folder, "film.mkv", 9000, "aaaa-bbbb").unwrap();
        assert_eq!((other.name.as_str(), other.progress().0), ("film (2).mkv", 0));
        assert_eq!(std::fs::read(&film).unwrap(), sample(5000));
        // And the next time it goes on with its own.
        assert_eq!(Download::create(&folder, "film.mkv", 9000, "aaaa-bbbb").unwrap().path, other.path);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_fetch_that_was_stopped_leaves_the_file_to_the_next() {
        let folder = std::env::temp_dir().join(format!("lamma-stop-{}", std::process::id()));
        let size = 2 * PIECE;
        let first = Download::create(&folder, "a.mkv", size, "aaaa-bbbb").unwrap();
        first.store(0, &vec![7u8; PIECE as usize]).unwrap();
        first.stop();
        let next = Download::create(&folder, "a.mkv", size, "aaaa-bbbb").unwrap();
        assert_eq!(next.progress().0, PIECE, "what had arrived was noted when it stopped");
        next.store(1, &vec![7u8; PIECE as usize]).unwrap();
        // The first one's last worker winds down only now.
        first.save_marker();
        assert!(next.complete() && !marker_path(&next.path).exists());
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_stopped_fetch_picks_up_where_it_left_off() {
        let folder = std::env::temp_dir().join(format!("lamma-resume-{}", std::process::id()));
        let size = 3 * PIECE + 10;
        let first = Download::create(&folder, "a.mkv", size, "aaaa-bbbb").unwrap();
        let (piece, offset, len) = first.next_piece().unwrap();
        assert_eq!((piece, offset, len), (0, 0, PIECE as u32));
        first.store(0, &vec![7u8; PIECE as usize]).unwrap();
        first.save_marker();
        drop(first);
        let again = Download::create(&folder, "a.mkv", size, "aaaa-bbbb").unwrap();
        assert_eq!(again.progress(), (PIECE, size));
        // A different movie under the same name starts from nothing, in a file of its own:
        // the unfinished one stays as it is, and is picked up again later.
        let other = Download::create(&folder, "a.mkv", size, "cccc-dddd").unwrap();
        assert_eq!(other.progress().0, 0);
        assert_eq!((again.path.clone(), other.path.clone()), (folder.join("a.mkv"), folder.join("a (2).mkv")));
        drop((again, other));
        assert_eq!(Download::create(&folder, "a.mkv", size, "aaaa-bbbb").unwrap().progress(), (PIECE, size));
        assert_eq!(Download::create(&folder, "a.mkv", size, "cccc-dddd").unwrap().path, folder.join("a (2).mkv"));
        std::fs::remove_dir_all(&folder).ok();
    }

    /// A film that is already in the folder under that name is someone's file: a fetch of
    /// another film with the same name leaves it as it is.
    #[test]
    fn a_fetch_leaves_a_file_that_was_already_there() {
        let folder = std::env::temp_dir().join(format!("lamma-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Wedding.mkv"), b"the only copy of this film").unwrap();
        let download = Download::create(&folder, "Wedding.mkv", 5, "aaaa-bbbb").unwrap();
        assert_eq!(std::fs::read(folder.join("Wedding.mkv")).unwrap(), b"the only copy of this film", "the file that was there was cut to the new film's size");
        assert_eq!(download.path, folder.join("Wedding (2).mkv"), "the new film must get a name of its own");
        // Not through a link either: what a link under that name leads to is someone's file.
        #[cfg(unix)]
        {
            std::fs::write(folder.join("elsewhere"), b"another file altogether").unwrap();
            std::os::unix::fs::symlink(folder.join("elsewhere"), folder.join("Linked.mkv")).unwrap();
            let linked = Download::create(&folder, "Linked.mkv", 5, "aaaa-bbbb").unwrap();
            assert_eq!(linked.path, folder.join("Linked (2).mkv"));
            assert_eq!(std::fs::read(folder.join("elsewhere")).unwrap(), b"another file altogether");
        }
        std::fs::remove_dir_all(&folder).ok();
    }

    /// The very film that is asked for, already in the folder and whole, is used as it is.
    #[test]
    fn a_film_that_is_already_there_whole_is_not_fetched_again() {
        let folder = std::env::temp_dir().join(format!("lamma-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let film: Vec<u8> = (0..2 * PIECE as usize + 77).map(|i| (i % 251) as u8).collect();
        std::fs::write(folder.join("Film.mkv"), &film).unwrap();
        let (size, fingerprint) = crate::media::fingerprint(&folder.join("Film.mkv").to_string_lossy()).unwrap();
        let download = Download::create(&folder, "Film.mkv", size, &fingerprint).unwrap();
        assert!(download.complete() && download.path == folder.join("Film.mkv") && download.next_piece().is_none());
        assert_eq!(std::fs::read(folder.join("Film.mkv")).unwrap(), film);
        // The same name and size with another film in it is another film.
        let other = Download::create(&folder, "Film.mkv", size, "cccc-dddd").unwrap();
        assert!(!other.complete() && other.path == folder.join("Film (2).mkv"));
        assert_eq!(std::fs::read(folder.join("Film.mkv")).unwrap(), film);
        std::fs::remove_dir_all(&folder).ok();
    }

    /// When there is no room left to keep a piece, the fetch stops instead of asking for it
    /// again for ever. (Linux has a file that is always full; the other systems are not tried.)
    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_stops_the_fetch() {
        let folder = std::env::temp_dir().join(format!("lamma-full-{}", std::process::id()));
        let download = Download::create(&folder, "Film.mkv", 2 * PIECE, "aaaa-bbbb").unwrap();
        *download.file.lock().unwrap() = OpenOptions::new().write(true).open("/dev/full").unwrap();
        let film = [&[0x1A, 0x45, 0xDF, 0xA3][..], &vec![0u8; PIECE as usize - 4]].concat();
        assert!(download.store(0, &film).is_err());
        assert!(download.full() && download.cancelled.load(Ordering::Relaxed) && !download.refused());
        assert_eq!(download.progress().0, 0);
        std::fs::remove_dir_all(&folder).ok();
    }

    /// A size no film has is refused before any room is made for it.
    #[test]
    fn a_size_no_film_has_is_refused() {
        let folder = std::env::temp_dir().join(format!("lamma-sizes-{}", std::process::id()));
        for size in [0, LARGEST + 1, 8 * 1024 * 1024 * 1024 * 1024, u64::MAX] {
            assert!(Download::create(&folder, "a.mkv", size, "aaaa-bbbb").is_err(), "room was made for a film of {size} bytes");
        }
        assert!(!folder.join("a.mkv").exists());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// The other side chooses the name. Whatever it is, what lands in the films folder is
    /// a video file and nothing a double click would run.
    #[test]
    fn a_fetched_film_is_always_saved_as_a_video() {
        let folder = std::env::temp_dir().join(format!("lamma-names-{}", std::process::id()));
        for name in ["Film.exe", "Film.mkv.scr", "Holiday.lnk", "Film.command", "Film.bat", "page.html", "Film.desktop", "Film.app", "Film", "Film.exe.", "Film.mkv. . .", "Film.mp4 .exe", "Film.mkv\u{202e}4pm.exe", "..\\..\\Film.exe", "../../Film.sh", "Film.mkv:Zone.exe", ".", "", "   "] {
            let download = Download::create(&folder, name, 10, "aaaa-bbbb").unwrap();
            let ending = download.path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            assert!(VIDEO.contains(&ending.as_str()), "{name:?} was saved as {}", download.name);
            assert_eq!(download.path.parent(), Some(folder.as_path()), "{name:?} left the films folder");
        }
        std::fs::remove_dir_all(&folder).ok();
        // A film keeps the name it has, as before.
        for name in ["Some Film (2020) [1080p].mkv", "فيلم.mp4", "Show - S01E02 - It's Here.MKV", "old one.avi", "clip.webm", " Film.mkv"] {
            assert_eq!(film_name(name), name);
        }
        assert_eq!(film_name("folder/Film.mkv"), "Film.mkv");
        assert_eq!(film_name("Film.mkv."), "Film.mkv");
        assert_eq!(film_name("Film.exe"), "Film.exe.mkv");
        assert_eq!(film_name("Film"), "Film.mkv");
        assert_eq!(film_name("..."), "movie.mkv");
        assert_eq!(film_name(".mkv"), ".mkv.mkv");
        // The names Windows keeps for itself are not used as they are.
        assert_eq!(film_name("CON.mkv"), "_CON.mkv");
        assert_eq!(film_name("nul"), "_nul.mkv");
        assert_eq!(film_name("Console.mkv"), "Console.mkv");
        assert!(film_name(&"a".repeat(500)).chars().count() <= 124);
    }

    /// The film's start is looked at as it arrives. If it is text (a list of other files
    /// or addresses, say), the fetch stops there: nothing is kept for the player to read,
    /// and an earlier fetch that got such a start is not picked up again.
    #[test]
    fn a_fetched_film_that_is_text_is_refused() {
        let folder = std::env::temp_dir().join(format!("lamma-fetch-text-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut list = b"#EXTM3U\nhttp://example.invalid/a.mkv\n".to_vec();
        list.resize(PIECE as usize + 5000, b'\n');
        let download = Download::create(&folder, "Film.mkv", list.len() as u64, "aaaa-bbbb").unwrap();
        // The end may arrive first, as it does; it says nothing yet.
        download.store(1, &list[PIECE as usize..]).unwrap();
        assert!(!download.refused() && !download.cancelled.load(Ordering::Relaxed));
        let kept = download.store(0, &list[..PIECE as usize]);
        assert_eq!(kept.map_err(|e| e.kind()), Err(std::io::ErrorKind::InvalidData));
        assert!(download.refused() && download.cancelled.load(Ordering::Relaxed));
        assert_eq!(download.progress().0, 5000, "the start was kept all the same");
        // The player's read of the start, which was waiting, ends without a byte.
        assert_eq!(download.read_at(0, &mut [0u8; 64], &AtomicBool::new(false)), -1);
        // Nothing of it stays: no bytes in the file, no marker to pick it up from, and a
        // piece that was still on its way is not written.
        assert!(download.store(1, &list[PIECE as usize..]).is_err());
        assert_eq!(std::fs::metadata(&download.path).unwrap().len(), 0);
        download.save_marker();
        assert!(!marker_path(&download.path).exists());
        drop(download);

        // A real film's start is kept as ever.
        let mut film = vec![7u8; PIECE as usize + 5000];
        film[..4].copy_from_slice(&[0x1A, 0x45, 0xDF, 0xA3]);
        let download = Download::create(&folder, "Real.mkv", film.len() as u64, "cccc-dddd").unwrap();
        download.store(0, &film[..PIECE as usize]).unwrap();
        assert!(!download.refused() && download.progress().0 == PIECE);
        drop(download);

        // A fetch from before, whose start is text on disk: none of it counts.
        let before = folder.join("Before.mkv");
        std::fs::write(&before, &list).unwrap();
        std::fs::write(marker_path(&before), serde_json::to_vec(&Marker { fingerprint: "eeee-ffff".into(), size: list.len() as u64, have: vec![true, false] }).unwrap()).unwrap();
        let download = Download::create(&folder, "Before.mkv", list.len() as u64, "eeee-ffff").unwrap();
        assert_eq!(download.progress().0, 0);
        assert!(!download.playable());
        std::fs::remove_dir_all(&folder).ok();
    }
}
