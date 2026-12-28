//! What this app does for its evenings (see `tonight`): asks and answers, gets the film in the
//! background and gives it to the others, warns early, and calls everyone in. The screens only
//! show what is decided here.
//!
//! While getting films from friends is locked (see `crate::lock`) there are no evenings: none is
//! set, and one that comes from before the lock, or from a friend's older Lamma, is put away.

use super::*;
use crate::tonight::words::{self, Line};
use crate::tonight::{self, Answer, Evening, Film, Part, Tonight, Wait, When};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};

/// Marks a call as an evening's, where a friend's id stands for an ordinary invitation.
const CALL: &str = "tonight-";
/// Everyone in a live evening hears from us this often.
const ROUND: Duration = Duration::from_secs(30);
/// Someone who hasn't answered for this long is taken to be asleep or away.
const AWAY: Duration = Duration::from_secs(100);
/// How far back the speed is measured. Long, because on a slow road pieces come in bunches.
const WINDOW: Duration = Duration::from_secs(120);
/// Room left free on the disk, besides the film.
const SPARE: u64 = 300_000_000;
/// A yes said before anyone knew the size of the film is a yes up to this one.
const LARGE: u64 = 20_000_000_000;

/// A film on its way for an evening, whatever else goes on.
struct Coming {
    download: Arc<fetch::Download>,
    providers: Arc<Mutex<Vec<iroh::EndpointId>>>,
    /// (when, bytes there) over the last couple of minutes.
    samples: VecDeque<(Instant, u64)>,
}

impl Coming {
    fn new(download: Arc<fetch::Download>, providers: Arc<Mutex<Vec<iroh::EndpointId>>>) -> Self {
        Self { download, providers, samples: VecDeque::new() }
    }

    /// Bytes a second lately; `None` until that says something. Getting through to a friend
    /// doesn't count, nor does the time they were away, and the first seconds may still go the
    /// long way round.
    fn rate(&mut self) -> Option<f64> {
        let heard = self.download.heard.load(std::sync::atomic::Ordering::Relaxed);
        let still = self.samples.iter().rev().find(|(at, _)| at.elapsed() >= Duration::from_secs(10)).is_some_and(|(_, then)| *then == heard);
        if still || (self.samples.len() == 1 && self.samples[0].1 == heard) {
            self.samples.clear();
        }
        self.samples.push_back((Instant::now(), heard));
        while self.samples.front().is_some_and(|(at, _)| at.elapsed() > WINDOW) {
            self.samples.pop_front();
        }
        let ((from, before), (to, now)) = (self.samples.front()?, self.samples.back()?);
        let seconds = (*to - *from).as_secs_f64();
        (seconds >= 20.0 && now > before).then(|| (now - before) as f64 / seconds)
    }
}

/// What is going on for the evenings right now. Nothing here is saved.
#[derive(Default)]
pub struct Doing {
    /// The phone is on mobile data (the phone app keeps this and `free` current).
    pub metered: bool,
    /// Free space where films are kept, where we are told.
    pub free: Option<u64>,
    coming: BTreeMap<String, Coming>,
    /// When we last heard from each person about an evening.
    heard: HashMap<String, Instant>,
    /// When we last looked for a copy of our own.
    looked: HashMap<String, Instant>,
    /// How fast the film would come, for the question: asked when, and the answer.
    measured: HashMap<String, (Instant, Option<(f64, bool)>)>,
    no_room: HashSet<String>,
    /// Questions put off, and trouble already read: (evening, what).
    put_off: HashSet<String>,
    seen: HashSet<(String, Wait)>,
    last_tend: Option<Instant>,
    last_round: Option<Instant>,
    /// News goes round twice in quick succession: a door may not have opened the first time.
    once_more: bool,
    last_quiet: Option<Instant>,
}

fn unix() -> i64 {
    chrono::Utc::now().timestamp()
}

impl Session {
    // --- For the screens ---

    /// The evenings to show on Home.
    pub fn evenings_here(&self) -> Vec<&Evening> {
        let now = unix();
        self.tonight.all.iter().filter(|e| self.films_open() && e.live(now) && self.on_home(e)).collect()
    }

    fn on_home(&self, e: &Evening) -> bool {
        match e.answer(&self.me) {
            Answer::Out => false,
            Answer::Asked => self.doing.put_off.contains(&e.id),
            // Once watched it goes, unless somebody still gets the film from here.
            Answer::In => !self.tonight.mine(&e.id).watched || self.giving(e),
        }
    }

    /// The evening set for an entry of a watch list, if there is one. One we watched is over: the
    /// film can have another.
    pub fn evening_of(&self, list: &str, entry: &str) -> Option<&Evening> {
        if !self.films_open() {
            return None;
        }
        let now = unix();
        self.tonight.all.iter().find(|e| e.list == list && e.entry == entry && e.live(now) && !self.tonight.mine(&e.id).watched)
    }

    /// A friend's question that waits for our answer.
    pub fn question(&self) -> Option<&Evening> {
        if !self.films_open() {
            return None;
        }
        let now = unix();
        self.tonight.all.iter().find(|e| e.live(now) && e.answer(&self.me) == Answer::Asked && !self.doing.put_off.contains(&e.id))
    }

    /// Ask again later: the question waits on Home.
    pub fn put_off_question(&mut self, id: &str) {
        self.doing.put_off.insert(id.to_string());
    }

    pub fn ask_me_again(&mut self, id: &str) {
        self.doing.put_off.remove(id);
        if self.tonight.get(id).is_some_and(|e| e.answer(&self.me) == Answer::Out) {
            self.set_answer(id, Answer::Asked);
        }
    }

    /// What the question says about our copy.
    pub fn question_copy(&self, e: &Evening) -> String {
        let whole = self.tonight.mine(&e.id).path.is_some();
        let found = self.doing.measured.get(&e.id).and_then(|(_, found)| *found);
        let size = e.film.as_ref().map_or(0, |f| f.size);
        words::your_copy(e, whole, found.map(|(rate, _)| unix() + (size as f64 / rate) as i64), found.is_some_and(|(_, slow)| slow))
    }

    /// Does this evening need us to get a copy first?
    pub fn has_copy(&self, e: &Evening) -> bool {
        self.tonight.mine(&e.id).path.is_some()
    }

    /// One person's line in the evening's list. `here`: "computer" or "phone".
    pub fn evening_line(&self, e: &Evening, id: &str, here: &str) -> Line {
        let mut line = words::line(e, id, &self.me, here);
        if e.answer(id) == Answer::Asked && id != self.me && unix() - e.made > 45 && !self.doing.heard.contains_key(id) {
            // Their Lamma is open and yet says nothing about evenings: it is an older one.
            line.note = if self.friend_now(id).is_some() { "Needs the newest Lamma" } else { "Lamma isn't open there" }.into();
        }
        line
    }

    /// Why our copy isn't coming, until that has been read.
    pub fn trouble(&self, e: &Evening) -> Option<Wait> {
        let part = e.part(&self.me);
        let wait = part.wait;
        let tell = part.answer == Answer::In && !part.whole && matches!(wait, Wait::Wifi | Wait::Room | Wait::Giver);
        (tell && !self.doing.seen.contains(&(e.id.clone(), wait))).then_some(wait)
    }

    pub fn trouble_read(&mut self, id: &str) {
        if let Some(wait) = self.tonight.get(id).map(|e| e.part(&self.me).wait) {
            self.doing.seen.insert((id.to_string(), wait));
        }
    }

    /// The evening of ours that has people who will be late and weren't warned about yet.
    pub fn late_news(&self) -> Option<&Evening> {
        let now = unix();
        self.tonight.all.iter().find(|e| {
            let warned = self.tonight.mine(&e.id).warned;
            e.live(now) && e.by == self.me && e.hour().is_some_and(|h| h > now && e.late().iter().any(|(p, _)| !warned.contains(&(p.id.clone(), h))))
        })
    }

    pub fn late_read(&mut self, id: &str) {
        let Some(e) = self.tonight.get(id) else { return };
        let (Some(hour), late) = (e.hour(), e.late()) else { return };
        let late: Vec<(String, i64)> = late.iter().map(|(p, _)| (p.id.clone(), hour)).collect();
        self.tonight.mine_mut(id).warned.extend(late);
        self.save_evenings();
    }

    /// Someone said no to an evening of ours: (evening, who).
    pub fn no_news(&self) -> Option<(&Evening, String)> {
        let now = unix();
        self.tonight.all.iter().filter(|e| e.live(now) && e.by == self.me && e.plan.when != When::Later).find_map(|e| {
            let went_on = self.tonight.mine(&e.id).went_on;
            let who = e.people.iter().find(|p| e.answer(&p.id) == Answer::Out && !went_on.contains(&p.id))?;
            Some((e, who.id.clone()))
        })
    }

    pub fn go_on_without(&mut self, id: &str, who: &str) {
        self.tonight.mine_mut(id).went_on.push(who.to_string());
        self.save_evenings();
    }

    /// Others are getting this film from here.
    pub fn giving(&self, e: &Evening) -> bool {
        e.live(unix()) && e.answer(&self.me) == Answer::In && e.part(&self.me).gives && e.getting().any(|p| p.id != self.me)
    }

    /// This friend is getting an evening's film right now.
    pub fn gets_a_film(&self, person: &str) -> bool {
        self.tonight.all.iter().any(|e| e.live(unix()) && e.getting().any(|p| p.id == person) && e.part(person).wait == Wait::No && e.part(person).got > 0)
    }

    /// A film is on its way, to here or from here: closing or sleeping would stop it.
    pub fn film_on_its_way(&self) -> bool {
        !self.doing.coming.is_empty() || self.tonight.all.iter().any(|e| self.giving(e))
    }

    /// A film moves right now, so the device mustn't sleep: someone is there at the other end.
    pub fn film_moves(&self) -> bool {
        let here = |id: &str| self.doing.heard.get(id).is_some_and(|at| at.elapsed() < AWAY);
        self.doing.coming.values().any(|c| !c.providers.lock().unwrap().is_empty())
            || self.tonight.all.iter().any(|e| self.giving(e) && e.getting().any(|p| p.id != self.me && here(&p.id) && e.part(&p.id).wait == Wait::No))
    }

    pub fn in_evening_room(&self, e: &Evening) -> bool {
        matches!(&self.link, Link::InRoom { invite } if net::same_room(invite, &e.code))
    }

    /// The file this entry of a watch list could be watched from here: its path and size.
    pub fn copy_of_entry(&self, entry: &crate::lists::Entry) -> Option<(String, u64)> {
        let path = self.look_for_copy(&entry.title, &entry.year, entry.series, None)?;
        let size = media::open_film(&path).ok()?.metadata().ok()?.len();
        Some((path, size))
    }

    // --- What people decide ---

    /// "Ask everyone": an evening for this entry of a watch list. `file`: the copy everybody
    /// gets, if it is here.
    pub fn ask_tonight(&mut self, list: &str, entry: &str, when: When, file: Option<&str>) -> Option<String> {
        if !self.films_open() {
            self.say_locked();
            return None;
        }
        if let Some(id) = self.evening_of(list, entry).map(|e| e.id.clone()) {
            self.set_when(&id, when);
            return Some(id);
        }
        let now = unix();
        let l = self.lists.all.iter().find(|l| l.id == list)?;
        let e = l.entries.iter().find(|e| e.id == entry)?;
        let people: Vec<crate::lists::Person> = l.people().cloned().collect();
        let ids: Vec<String> = people.iter().map(|p| p.id.clone()).collect();
        let id = format!("{:016x}", rand::random::<u64>());
        let (code, proof) = net::new_room_code(&self.me, &ids);
        let mut evening = Evening {
            id: id.clone(),
            list: list.to_string(),
            entry: entry.to_string(),
            title: e.title.clone(),
            year: e.year.clone(),
            poster: e.poster.clone(),
            backdrop: e.backdrop.clone(),
            minutes: if e.series { 0 } else { e.length },
            series: e.series,
            people,
            by: self.me.clone(),
            made: now,
            code,
            proof,
            plan: tonight::Plan { at: now, when, open: None, over: false },
            film: None,
            parts: BTreeMap::new(),
        };
        evening.parts.insert(self.me.clone(), Part { at: now, answer: Answer::In, ..Default::default() });
        // Of a series, the file says which episode it is.
        if let Some(episode) = file.filter(|_| e.series).and_then(|f| shows::parse(std::path::Path::new(f))) {
            evening.title = format!("{} · {}", evening.title, episode.season.map_or(format!("E{}", episode.episode), |s| format!("S{s} E{}", episode.episode)));
        }
        let others: Vec<String> = evening.people.iter().filter(|p| p.id != self.me).map(|p| p.name.clone()).collect();
        self.tonight.all.push(evening);
        // Pressing the button is a yes to giving it, whatever Settings says about rooms.
        self.tonight.mine_mut(&id).gives = Some(true);
        if let Some(file) = file {
            self.take_copy(&id, file);
        }
        self.toasts.success(words::asked(&others));
        self.evening_news();
        Some(id)
    }

    /// Our answer to the question.
    pub fn answer_tonight(&mut self, id: &str, yes: bool) {
        if yes {
            let film = self.tonight.get(id).and_then(|e| e.film.as_ref()).map(|f| (f.fingerprint.clone(), f.size));
            self.tonight.mine_mut(id).agreed = film;
        }
        self.set_answer(id, if yes { Answer::In } else { Answer::Out });
        self.doing.put_off.remove(id);
        self.toasts.resolve(&format!("invite-{CALL}{id}"));
    }

    fn set_answer(&mut self, id: &str, answer: Answer) {
        let me = self.me.clone();
        let Some(e) = self.tonight.get_mut(id) else { return };
        let part = e.parts.entry(me).or_default();
        part.at = tonight::stamp(part.at, unix());
        part.answer = answer;
        // Without a yes nothing goes out from here; with one, `write_part` says what does.
        part.gives = false;
        self.evening_news();
    }

    pub fn set_when(&mut self, id: &str, when: When) {
        let Some(e) = self.tonight.get_mut(id) else { return };
        e.replan(unix(), |p| (p.when, p.open) = (when, None));
        self.evening_news();
    }

    pub fn call_off(&mut self, id: &str) {
        let Some(e) = self.tonight.get_mut(id) else { return };
        e.replan(unix(), |p| p.over = true);
        self.evening_news();
    }

    pub fn pause_copy(&mut self, id: &str, paused: bool) {
        self.tonight.mine_mut(id).paused = paused;
        self.doing.no_room.remove(id);
        self.evening_news();
    }

    pub fn use_mobile_data(&mut self, id: &str) {
        self.tonight.mine_mut(id).mobile = true;
        self.evening_news();
    }

    /// There may be room for it now.
    pub fn try_again(&mut self, id: &str) {
        self.doing.no_room.remove(id);
        self.doing.last_tend = None;
    }

    pub fn give(&mut self, id: &str, on: bool) {
        self.tonight.mine_mut(id).gives = Some(on);
        self.evening_news();
    }

    /// "Choose the file": this is our copy.
    pub fn take_copy(&mut self, id: &str, path: &str) {
        match LocalFile::open(path) {
            Ok(file) => self.hold(id, file),
            Err(error) => self.toast(format!("Could not open that file: {error}")),
        }
    }

    /// Open the evening's room, or go into it. The first to do so calls everyone in.
    pub fn open_evening(&mut self, id: &str) {
        let now = unix();
        let me = self.me.clone();
        // An old notice or invitation was pressed.
        if !self.films_open() {
            self.say_locked();
            return;
        }
        // A room is being opened or found already.
        if matches!(self.link, Link::Connecting) {
            return;
        }
        let Some(e) = self.tonight.get_mut(id) else { return };
        if e.called_at(now).is_none() {
            e.replan(now, |p| p.open = Some((me.clone(), now)));
        }
        let code = e.code.clone();
        let mine = self.tonight.mine_mut(id);
        mine.called = mine.called.max(now);
        if self.calling_from.as_ref().is_some_and(|(from, _)| from.strip_prefix(CALL) == Some(id)) {
            self.calling_from = None;
        }
        self.toasts.resolve(&format!("invite-{CALL}{id}"));
        self.evening_news();
        if matches!(&self.link, Link::InRoom { invite } if net::same_room(invite, &code)) {
            self.page = Page::Main;
            return;
        }
        self.go_to_room(code);
    }

    // --- What happens by itself ---

    /// Something worth telling at once changed here.
    pub(super) fn evening_news(&mut self) {
        self.doing.last_tend = None;
        (self.doing.last_round, self.doing.once_more) = (None, true);
        self.save_evenings();
        self.net.friends.set_evenings(self.tonight.all.clone());
        self.ctx.request_repaint();
    }

    fn save_evenings(&self) {
        // A second window on the same profile isn't this person to the others: it saves nothing.
        if let Some(folder) = self.data_folder.as_ref().filter(|_| self._key_lock.is_some()) {
            if let Err(error) = self.tonight.save(folder) {
                eprintln!("could not save the evenings: {error}");
            }
        }
    }

    pub fn keep_awake(&mut self, on: bool) {
        self.tonight.awake = on;
        self.save_evenings();
    }

    pub(super) fn hear_evenings(&mut self, from: &str, evenings: Option<String>) {
        let Some(text) = evenings else { return };
        self.doing.heard.insert(from.to_string(), Instant::now());
        let lists = &self.lists.all;
        let friend = self.friends.get(from).is_some();
        let on_the_list = |e: &Evening| friend && lists.iter().any(|l| l.id == e.list && e.people.iter().all(|p| l.members.iter().any(|m| m.id == p.id)));
        let me = self.me.clone();
        if self.tonight.receive(from, &me, unix(), on_the_list, tonight::unpack(&text)) {
            self.save_evenings();
            self.net.friends.set_evenings(self.tonight.all.clone());
            self.doing.last_tend = None;
            self.ctx.request_repaint();
        }
    }

    pub(super) fn hear_measure(&mut self, evening: String, found: Option<(f64, bool)>) {
        self.doing.measured.insert(evening, (Instant::now(), found));
        self.ctx.request_repaint();
    }

    /// Once a second: every evening's copy, people and hour.
    pub(super) fn tend_tonight(&mut self) {
        if self.doing.last_tend.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let first = self.doing.last_tend.is_none();
        self.doing.last_tend = Some(Instant::now());
        if self.tonight.all.is_empty() {
            self.doing.coming.retain(|_, c| {
                c.download.stop();
                false
            });
            if first {
                self.net.share.set_evenings(Vec::new());
            }
            return;
        }
        let now = unix();
        let mut news = self.tonight.prune(now);
        let ids: Vec<String> = self.tonight.all.iter().map(|e| e.id.clone()).collect();
        for id in &ids {
            news |= if self.films_open() { self.tend_evening(id, now) } else { self.put_away(id, now) };
        }
        self.doing.coming.retain(|id, c| {
            let keep = ids.contains(id);
            if !keep {
                c.download.stop();
            }
            keep
        });
        self.give_evenings(now);
        self.net.friends.set_evenings(self.tonight.all.clone());
        if news {
            self.save_evenings();
            (self.doing.last_round, self.doing.once_more) = (None, true);
            self.ctx.request_repaint();
        }
        // Tell everyone what changed, and hear how they are doing. A called-off evening is
        // told about for a while, so nobody waits for it.
        let wait = if self.doing.once_more { Duration::from_secs(5) } else { ROUND };
        if self.doing.last_round.is_none_or(|t| t.elapsed() > wait) {
            if self.doing.last_round.is_some() {
                self.doing.once_more = false;
            }
            self.doing.last_round = Some(Instant::now());
            let people: HashSet<String> = self.tonight.all.iter().filter(|e| e.live(now) || now - e.plan.at < 15 * 60).flat_map(|e| e.people.iter().map(|p| p.id.clone())).filter(|p| *p != self.me).collect();
            let people: Vec<(String, Option<String>)> = people.into_iter().map(|id| (self.friends.get(&id).and_then(|f| f.hint.clone()), id)).map(|(hint, id)| (id, hint)).collect();
            if !people.is_empty() {
                self.net.send(Cmd::Tonight { people });
            }
        }
        if self.tonight.all.iter().any(|e| e.live(now)) {
            self.ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// While getting films is locked, no evening is held: ours is called off, and to a friend's
    /// we say "not tonight", so that their Lamma doesn't wait for us. True when that is news,
    /// for them and for us.
    fn put_away(&mut self, id: &str, now: i64) -> bool {
        let Some(e) = self.tonight.get(id).cloned().filter(|e| e.live(now) && e.person(&self.me).is_some()) else { return false };
        let mine = e.by == self.me;
        if !mine && e.answer(&self.me) == Answer::Out {
            return false;
        }
        // One we have watched is over for us: nothing to explain.
        if !self.tonight.mine(id).watched {
            let who = e.person(&e.by).filter(|_| !mine).map(|p| p.name.as_str());
            self.toast(words::locked(&e.title, who));
        }
        if self.calling_from.as_ref().is_some_and(|(from, _)| from.strip_prefix(CALL) == Some(id)) {
            self.calling_from = None;
        }
        self.toasts.resolve(&format!("invite-{CALL}{id}"));
        if mine { self.call_off(id) } else { self.set_answer(id, Answer::Out) }
        true
    }

    /// Which films go out from here, and to whom.
    fn give_evenings(&self, now: i64) {
        let given = self.tonight.all.iter().filter(|e| e.live(now) && e.answer(&self.me) == Answer::In && e.part(&self.me).gives).filter_map(|e| {
            Some(fetch::Given {
                fingerprint: e.film.as_ref()?.fingerprint.clone(),
                path: PathBuf::from(self.tonight.mine(&e.id).path?),
                people: e.still_in().filter(|p| p.id != self.me).filter_map(|p| p.id.parse().ok()).collect(),
            })
        });
        self.net.share.set_evenings(given.collect());
    }

    /// True when something changed that the others should hear now.
    fn tend_evening(&mut self, id: &str, now: i64) -> bool {
        let Some(e) = self.tonight.get(id).cloned() else { return false };
        if e.person(&self.me).is_none() {
            return false;
        }
        let answer = e.answer(&self.me);
        let live = e.live(now);
        if self.tonight.mine(id).path.is_some_and(|p| !at_hand(&p)) {
            self.tonight.mine_mut(id).path = None;
        }
        let looked = self.doing.looked.get(id).is_some_and(|t| t.elapsed() < Duration::from_secs(20));
        if live && answer != Answer::Out && self.tonight.mine(id).path.is_none() && !looked {
            self.doing.looked.insert(id.to_string(), Instant::now());
            let ours = self.look_for_copy(&e.title, &e.year, e.series, e.film.as_ref().map(|f| f.fingerprint.as_str()));
            if let Some(file) = ours.and_then(|path| LocalFile::open(&path).ok()) {
                self.hold(id, file);
            }
        }
        let mut news = self.settle_film(id, now);
        let e = self.tonight.get(id).cloned().unwrap_or(e);
        // Whoever deletes the film after watching it doesn't get it again.
        let wait = self.tend_copy(&e, live && answer == Answer::In && !self.tonight.mine(id).watched);
        self.measure_for(&e);
        news |= self.write_part(&e, live, wait, now);
        news |= self.call_in(id, now);
        news
    }

    /// A copy of this film on this device: the very same file, or (of a film) one with its
    /// title. Episodes all share their show's title, so for those only the same file counts.
    fn look_for_copy(&self, title: &str, year: &str, series: bool, fingerprint: Option<&str>) -> Option<String> {
        let here = |m: &&history::Movie| at_hand(&m.path);
        let same = self.history.movies.iter().filter(here).find(|m| Some(m.fingerprint.as_str()) == fingerprint);
        let titled = || self.history.movies.iter().filter(here).filter(|m| !series && m.episode.is_none()).find(|m| same_title(&m.title, &m.year, title, year));
        same.or_else(titled).map(|m| m.path.clone())
    }

    /// This file is our copy.
    fn hold(&mut self, id: &str, file: LocalFile) {
        let mine = self.tonight.mine_mut(id);
        (mine.path, mine.film, mine.size) = (Some(file.path), file.fingerprint, file.size);
        if let Some(old) = self.doing.coming.remove(id) {
            old.download.stop();
        }
        self.doing.last_tend = None;
    }

    /// Everybody gets the same copy. It is ours when there is none yet, or when nobody who is
    /// coming has the one that was chosen, and nobody has begun getting it.
    fn settle_film(&mut self, id: &str, now: i64) -> bool {
        let mine = self.tonight.mine(id);
        let Some(path) = mine.path else { return false };
        let share = mine.gives.unwrap_or(self.prefs.share_file);
        let me = self.me.clone();
        let Some(e) = self.tonight.get_mut(id) else { return false };
        let lost = |film: &Film| film.fingerprint != mine.film && e.givers().next().is_none() && e.getting().all(|p| e.part(&p.id).got == 0);
        if e.answer(&me) != Answer::In || !share || e.film.as_ref().is_some_and(|f| !lost(f)) {
            return false;
        }
        let Ok(file) = LocalFile::open(&path) else { return false };
        let at = tonight::stamp(e.film.as_ref().map_or(0, |f| f.at), now);
        e.film = Some(Film { at, fingerprint: file.fingerprint, name: file.name, size: file.size });
        true
    }

    /// Get our copy in the background: start it, stop it, see it in. Answers why it isn't
    /// coming, if it isn't.
    fn tend_copy(&mut self, e: &Evening, wanted: bool) -> Wait {
        let id = e.id.as_str();
        // It stopped by itself: the disk is full, or what came first is not a film's start.
        if let Some(stopped) = self.doing.coming.get(id).map(|c| c.download.clone()) {
            if stopped.full() {
                self.doing.no_room.insert(id.to_string());
            }
            if stopped.refused() {
                let _ = std::fs::remove_file(&stopped.path);
                self.tonight.mine_mut(id).paused = true;
                self.toast(crate::media::NOT_A_FILM_FETCHED.to_string());
            }
        }
        let mine = self.tonight.mine(id);
        let film = e.film.as_ref().filter(|_| wanted && mine.path.is_none());
        // Another copy was settled on, or somebody stopped it (another film was opened, say).
        if self.doing.coming.get(id).is_some_and(|c| film.is_none_or(|f| f.fingerprint != c.download.fingerprint) || c.download.cancelled.load(std::sync::atomic::Ordering::Relaxed)) {
            if let Some(old) = self.doing.coming.remove(id) {
                old.download.stop();
            }
        }
        let Some(film) = film else { return Wait::No };
        let copy = Some((film.fingerprint.clone(), film.size));
        if mine.agreed != copy {
            let ask = mine.agreed.is_some() || film.size > LARGE;
            self.tonight.mine_mut(id).agreed = copy;
            if ask {
                self.tonight.mine_mut(id).paused = true;
                self.toast(words::other_copy(&e.title, film.size));
            }
            self.save_evenings();
        }
        let mine = self.tonight.mine(id);
        let in_room = self.fetch.as_ref().filter(|f| !f.finished && f.download.fingerprint == film.fingerprint && !f.download.cancelled.load(std::sync::atomic::Ordering::Relaxed));
        let in_room = in_room.map(|f| (f.download.clone(), f.providers.clone()));
        if !self.doing.coming.contains_key(id) && self.in_room() && in_room.is_some() {
            // The room is fetching it already.
            return Wait::No;
        }
        let got = self.doing.coming.get(id).map_or(e.part(&self.me).got, |c| c.download.progress().0);
        let wait = if mine.paused {
            Wait::Paused
        } else if self.doing.metered && !mine.mobile {
            Wait::Wifi
        } else if self.doing.no_room.contains(id) || self.doing.free.is_some_and(|free| free < film.size.saturating_sub(got) + SPARE) {
            Wait::Room
        } else {
            Wait::No
        };
        if wait != Wait::No {
            if let Some(coming) = self.doing.coming.remove(id) {
                coming.download.stop();
            }
            return wait;
        }
        if !self.doing.coming.contains_key(id) {
            // What a room had begun goes on from there; anything else from what is on disk.
            let coming = match in_room {
                Some((download, providers)) => Coming::new(download, providers),
                None => match fetch::Download::create(&self.fetch_folder(), &film.name, film.size, &film.fingerprint) {
                    Ok(download) => Coming::new(download, Arc::default()),
                    Err(error) => {
                        crate::report::note("no room could be made for an evening's film");
                        eprintln!("could not make room for the film: {error}");
                        self.doing.no_room.insert(id.to_string());
                        return Wait::Room;
                    }
                },
            };
            self.net.send(Cmd::FetchAway { download: coming.download.clone(), providers: coming.providers.clone() });
            self.doing.coming.insert(id.to_string(), coming);
        }
        // Everyone who gives it and is awake; in the evening's room, whoever holds it there.
        let awake = |id: &str| self.doing.heard.get(id).is_some_and(|at| at.elapsed() < AWAY) || self.members.get(id).is_some_and(Member::fresh);
        let mut from: Vec<iroh::EndpointId> = e.givers().filter(|p| p.id != self.me && awake(&p.id)).filter_map(|p| p.id.parse().ok()).collect();
        let holders = self.members.iter().filter(|(_, m)| m.fresh() && m.file.as_ref().is_some_and(|f| f.fingerprint == film.fingerprint && f.fetching.is_none() && f.sharing));
        for holder in holders.filter_map(|(id, _)| id.parse().ok()) {
            if !from.contains(&holder) {
                from.push(holder);
            }
        }
        let nobody = from.is_empty();
        let coming = &self.doing.coming[id];
        *coming.providers.lock().unwrap() = from;
        if coming.download.complete() {
            self.copy_arrived(e);
            return Wait::No;
        }
        if nobody { Wait::Giver } else { Wait::No }
    }

    fn copy_arrived(&mut self, e: &Evening) {
        let Some(coming) = self.doing.coming.remove(&e.id) else { return };
        let path = coming.download.path.to_string_lossy().into_owned();
        let in_room = self.fetch.as_ref().is_some_and(|f| Arc::ptr_eq(&f.download, &coming.download));
        match LocalFile::open(&path) {
            Ok(file) if file.fingerprint == coming.download.fingerprint => {
                self.hold(&e.id, file);
                // In a room the lobby has said so (see `tend_fetch`).
                if !in_room {
                    self.toasts.success(words::here_now(&e.title));
                }
            }
            _ => {
                // Pieces went wrong on the way or on the disk: begin again when told to.
                let _ = std::fs::remove_file(&coming.download.path);
                self.tonight.mine_mut(&e.id).paused = true;
                self.toast(format!("{} did not arrive in one piece. Press \"{}\" to get it again.", e.title, words::GO_AHEAD));
            }
        }
    }

    /// For the question: how long our copy would take, tried once somebody can give it.
    fn measure_for(&mut self, e: &Evening) {
        let Some(film) = &e.film else { return };
        let due = self.doing.measured.get(&e.id).is_none_or(|(at, found)| found.is_none() && at.elapsed() > Duration::from_secs(60));
        if e.answer(&self.me) != Answer::Asked || self.tonight.mine(&e.id).path.is_some() || self.doing.metered || !due {
            return;
        }
        let Some(giver) = e.givers().find(|p| p.id != self.me && self.doing.heard.get(&p.id).is_some_and(|at| at.elapsed() < AWAY)) else { return };
        self.doing.measured.insert(e.id.clone(), (Instant::now(), None));
        self.net.send(Cmd::Measure { evening: e.id.clone(), from: giver.id.clone(), fingerprint: film.fingerprint.clone(), size: film.size });
    }

    /// Our own line, for the others to see. True when it should reach them now: the running
    /// numbers go with the next round.
    fn write_part(&mut self, e: &Evening, live: bool, wait: Wait, now: i64) -> bool {
        let old = e.part(&self.me);
        if old.answer != Answer::In {
            return false;
        }
        let film = e.film.as_ref().map_or("", |f| f.fingerprint.as_str());
        let mine = self.tonight.mine(&e.id);
        let mut new = Part { wait, ..old.clone() };
        // Whoever has watched it needs nothing more, even with the film deleted since.
        new.whole = mine.path.is_some() || mine.watched;
        if new.whole {
            (new.film, new.got, new.due, new.rate, new.slow, new.wait) = (mine.film, mine.size, 0, 0, false, Wait::No);
        } else {
            new.film = film.to_string();
            let room = self.fetch.as_ref().filter(|f| f.download.fingerprint == film).map(|f| f.download.progress().0);
            (new.due, new.rate) = (0, 0);
            if let Some(coming) = self.doing.coming.get_mut(&e.id) {
                let (got, size) = coming.download.progress();
                new.got = got;
                new.slow = coming.download.slow.load(std::sync::atomic::Ordering::Relaxed);
                if let Some(rate) = coming.rate().filter(|_| wait == Wait::No) {
                    (new.due, new.rate) = (now + ((size - got) as f64 / rate) as i64, rate as u64);
                }
            } else if let Some(got) = room {
                new.got = got;
            } else if old.film != film {
                new.got = 0;
            }
        }
        let gives = live && mine.path.is_some() && new.film == film && mine.gives.unwrap_or(self.prefs.share_file);
        // A phone on mobile data would send friends gigabytes unseen: it gives once it has Wi-Fi.
        new.gives = gives && !self.doing.metered;
        if gives && self.doing.metered {
            new.wait = Wait::Wifi;
        }
        if new == old {
            return false;
        }
        if new.wait != old.wait {
            // That their Lamma is closed is only said once: it may come and go all evening.
            self.doing.seen.retain(|(id, wait)| *id != e.id || *wait == Wait::Giver);
        }
        let loud = Part { got: old.got, due: old.due, rate: old.rate, at: old.at, ..new.clone() } != old;
        if !loud && self.doing.last_quiet.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return false;
        }
        self.doing.last_quiet = Some(Instant::now());
        new.at = tonight::stamp(old.at, now);
        let me = self.me.clone();
        if let Some(e) = self.tonight.get_mut(&e.id) {
            e.parts.insert(me, new);
        }
        loud
    }

    /// The hour, the open room, and "Everyone has it".
    fn call_in(&mut self, id: &str, now: i64) -> bool {
        let Some(e) = self.tonight.get(id).cloned().filter(|e| e.live(now) && e.answer(&self.me) == Answer::In) else { return false };
        let here = self.in_evening_room(&e);
        // From the start of the film: many close Lamma at the end without leaving the room.
        let mine = self.tonight.mine(id);
        if here && self.stage == Stage::Watching && !self.members.is_empty() && mine.path.is_some() && !mine.watched {
            self.tonight.mine_mut(id).watched = true;
            self.save_evenings();
        }
        let mut changed = false;
        if e.everyone_has_it() && !self.tonight.mine(id).told_ready {
            self.tonight.mine_mut(id).told_ready = true;
            self.toasts.success(words::EVERYONE_HAS_IT.to_string());
            changed = true;
        }
        let Some(at) = e.called_at(now).filter(|at| *at > self.tonight.mine(id).called) else { return changed };
        // Without a copy there is nothing to come in for yet: the call waits for it.
        if !here && self.tonight.mine(id).path.is_none() {
            return changed;
        }
        self.tonight.mine_mut(id).called = at;
        if !here {
            let from = format!("{CALL}{id}");
            if self.player_showing() || self.calling_from.is_some() {
                self.offer_evening(&e);
            } else {
                self.calling_from = Some((from, Instant::now()));
            }
            self.ctx.request_repaint();
        }
        self.save_evenings();
        changed
    }

    fn offer_evening(&mut self, e: &Evening) {
        let who = e.plan.open.as_ref().map_or(&e.by, |(who, _)| who);
        let identity = e.person(who).or(e.people.first()).map_or(self.prefs.identity, |p| p.identity);
        self.toasts.offer(format!("invite-{CALL}{}", e.id), words::call_later(e), identity);
    }

    /// The call of an evening, as the invitation shows it.
    pub(super) fn evening_calling(&mut self, from: &str, since: Instant) -> Option<Option<Calling>> {
        let id = from.strip_prefix(CALL)?;
        let Some(e) = self.tonight.get(id).filter(|e| e.live(unix())) else {
            self.calling_from = None;
            return Some(None);
        };
        // Whoever opened the room asks; at the hour it is whoever set the evening.
        let who = e.plan.open.as_ref().map_or(&e.by, |(who, _)| who);
        let person = e.person(who).or_else(|| e.person(&e.by))?;
        let people = e.people.iter().filter(|p| p.id != self.me && p.id != person.id && e.answer(&p.id) == Answer::In).map(|p| p.name.clone()).collect();
        Some(Some(Calling { from: from.to_string(), name: person.name.clone(), identity: person.identity, line: words::call(e, who, &self.me), film: e.title.clone(), people, since }))
    }

    /// Answer an evening's call. `None`: it isn't one.
    pub(super) fn answer_evening_call(&mut self, from: &str, join: bool) -> Option<()> {
        let id = from.strip_prefix(CALL)?.to_string();
        if join {
            self.open_evening(&id);
        } else if let Some(e) = self.tonight.get(&id).cloned().filter(|_| self.films_open()) {
            self.offer_evening(&e);
        }
        Some(())
    }

    /// In a room now: if it is that of an evening we said yes to, our copy of the film comes with us.
    pub(super) fn enter_evening(&mut self) {
        let now = unix();
        let ours = |e: &&Evening| self.in_evening_room(e) && e.live(now) && e.answer(&self.me) == Answer::In;
        let Some(e) = self.tonight.all.iter().find(ours).cloned() else { return };
        let mine = self.tonight.mine_mut(&e.id);
        mine.called = mine.called.max(unix());
        if let Some(path) = mine.path.clone() {
            if self.file.as_ref().is_none_or(|f| f.path != path) {
                self.open_path(&path);
            }
        } else if let Some((download, providers)) = self.doing.coming.get(&e.id).map(|c| (c.download.clone(), c.providers.clone())) {
            self.show_arriving(download, providers);
        }
    }

    /// The background fetch of this file, for a room that wants it as well.
    pub(super) fn coming_by_itself(&self, fingerprint: &str) -> Option<(Arc<fetch::Download>, Arc<Mutex<Vec<iroh::EndpointId>>>)> {
        self.doing.coming.values().find(|c| c.download.fingerprint == fingerprint).map(|c| (c.download.clone(), c.providers.clone()))
    }

    pub(super) fn is_coming_file(&self, path: &std::path::Path) -> bool {
        self.doing.coming.values().any(|c| c.download.path == path)
    }
}

impl Tonight {
    /// For a session: nothing to do in a profile that can't keep anything.
    pub(super) fn open(folder: Option<&std::path::Path>) -> Self {
        folder.map(Tonight::load).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::{Entry, Person, Vote, WatchList};

    /// Where fetched films go is one setting for the whole program: one test at a time, each
    /// with a folder of its own, never the real one.
    static FETCHED: Mutex<()> = Mutex::new(());

    /// Two people's Lammas, for real, over this computer's own network.
    struct Two(Session, Session, PathBuf);

    impl Two {
        fn until(&mut self, what: &str, seconds: u64, mut done: impl FnMut(&mut Session, &mut Session) -> bool) {
            let ctx = egui::Context::default();
            let start = Instant::now();
            while !done(&mut self.0, &mut self.1) {
                assert!(start.elapsed() < Duration::from_secs(seconds), "never happened: {what}");
                self.0.tick(&ctx);
                self.1.tick(&ctx);
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("{what}: {:.1} s", start.elapsed().as_secs_f32());
        }
    }

    fn two() -> Two {
        // SAFETY: the tests that read or set these take turns (`FETCHED`).
        unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
        let folder = std::env::temp_dir().join(format!("lamma-tonight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        unsafe { std::env::set_var("LAMMA_FETCH_FOLDER", folder.join("fetched")) };
        let open = |name: &str| {
            let mut s = Session::new(egui::Context::default(), None, Some(folder.join(name)));
            s.net.share.set_open(true);
            s.name = name.into();
            s
        };
        let mut two = Two(open("Hussam"), open("Yacine"), folder.clone());
        // Each has to know where the other is: from a room, as in life.
        two.0.create_room();
        two.1.create_room();
        two.until("both had a room", 20, |a, b| a.in_room() && b.in_room());
        let code = |s: &Session| s.my_addr_code().unwrap();
        let (hussam, yacine) = (code(&two.0), code(&two.1));
        let film = crate::friends::Film { fingerprint: "before", title: "Before", poster: None };
        let (a, b) = (two.0.me.clone(), two.1.me.clone());
        two.0.friends.note(&b, "Yacine", two.1.my_identity(), &film, unix());
        two.0.friends.set_hint(&b, &yacine);
        two.1.friends.note(&a, "Hussam", two.0.my_identity(), &film, unix());
        two.1.friends.set_hint(&a, &hussam);
        two.0.leave_room();
        two.1.leave_room();
        two.until("both left", 10, |a, b| !a.in_room() && !b.in_room());
        // One list, one film, both in; only Hussam has it.
        let people = [(&two.0, "Hussam"), (&two.1, "Yacine")].map(|(s, name)| Person { id: s.me.clone(), name: name.into(), identity: s.my_identity() });
        let mut list = WatchList::new("list".into(), "Friday nights", people.to_vec(), unix());
        list.entries.push(Entry { id: "entry".into(), series: false, tmdb: 1, title: "The Long Ridge".into(), year: "2024".into(), poster: None, backdrop: None, overview: String::new(), rating: 0.0, genres: Vec::new(), length: 131, trailer: None, source: None, added_by: a.clone(), added_at: 1, votes: [(a, (Vote::In, 1)), (b, (Vote::In, 1))].into(), removed_at: 0, watched_at: 0 });
        two.0.lists.all.push(list.clone());
        two.1.lists.all.push(list);
        std::fs::create_dir_all(&folder).unwrap();
        let film: Vec<u8> = (0..3_500_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        std::fs::write(folder.join("The Long Ridge (2024).mkv"), film).unwrap();
        two
    }

    #[test]
    fn a_film_still_arriving_is_not_a_copy() {
        let folder = std::env::temp_dir().join(format!("lamma-arriving-{}", std::process::id()));
        let download = fetch::Download::create(&folder, "Moons.mkv", 3_000_000, "f-1").unwrap();
        assert!(download.path.exists() && !super::at_hand(download.path.to_str().unwrap()));
        std::fs::remove_file(fetch::marker_path(&download.path)).unwrap();
        assert!(super::at_hand(download.path.to_str().unwrap()), "all of it is here");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A friend's word opens, sends and fetches nothing here: only our own yes does, and a yes
    /// to one copy is not a yes to another.
    #[test]
    fn nothing_opens_goes_out_or_comes_without_our_yes() {
        let folder = std::env::temp_dir().join(format!("lamma-our-yes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let film = folder.join("Moons.mkv");
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the tests that read or set these take turns.
        unsafe {
            std::env::set_var("LAMMA_NO_RELAY", "1");
            std::env::set_var("LAMMA_FETCH_FOLDER", folder.join("fetched"));
        }
        std::fs::write(&film, (0..50_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect::<Vec<u8>>()).unwrap();
        let mut s = Session::new(egui::Context::default(), None, Some(folder.join("me")));
        s.net.share.set_open(true);
        let (me, friend) = (s.me.clone(), iroh::SecretKey::from_bytes(&[9; 32]).public().to_string());
        let person = |id: &str| Person { id: id.into(), name: "A".into(), identity: s.my_identity() };
        let people = vec![person(&friend), person(&me)];
        let (code, proof) = net::new_room_code(&friend, &[friend.clone(), me.clone()]);
        let held = LocalFile::open(film.to_str().unwrap()).unwrap();
        let copy = Film { at: 1, fingerprint: held.fingerprint.clone(), name: "Moons.mkv".into(), size: held.size };
        let evening = Evening { id: "e".into(), list: "l".into(), title: "Moons".into(), people, by: friend.clone(), made: unix(), code: code.clone(), proof, plan: tonight::Plan { at: unix(), ..Default::default() }, film: Some(copy.clone()), ..Default::default() };
        s.tonight.all.push(evening);
        s.hold("e", held);
        s.link = Link::InRoom { invite: code };
        for no_yes in [Answer::Asked, Answer::Out] {
            s.set_answer("e", no_yes);
            s.enter_evening();
            assert!(s.file.is_none(), "{no_yes:?} opened the film");
        }
        s.answer_tonight("e", true);
        s.tend_evening("e", unix());
        s.enter_evening();
        assert!(s.file.is_some(), "after a yes it comes along");
        assert!(s.tonight.get("e").unwrap().part(&me).gives && s.net.share.gives_away() == 0);
        s.give_evenings(unix());
        assert_eq!(s.net.share.gives_away(), 1);
        // "Not tonight" after all: nothing goes out any more.
        s.answer_tonight("e", false);
        s.give_evenings(unix());
        assert!(s.net.share.gives_away() == 0 && !s.tonight.get("e").unwrap().part(&me).gives);

        // Without a copy: the one we said yes to comes, another one waits to be asked for.
        s.link = Link::Solo;
        s.tonight.mine_mut("e").path = None;
        s.answer_tonight("e", true);
        let mut e = s.tonight.get("e").unwrap().clone();
        assert_eq!(s.tend_copy(&e, true), Wait::Giver);
        assert!(s.doing.coming.contains_key("e"));
        e.film = Some(Film { at: 2, fingerprint: "another".into(), size: 60_000_000_000, ..copy });
        assert_eq!(s.tend_copy(&e, true), Wait::Paused);
        assert!(s.doing.coming.is_empty());
        // Said yes before there was any copy: an ordinary one comes, a very large one is asked about.
        s.tonight.mine_mut("e").agreed = None;
        s.tonight.mine_mut("e").paused = false;
        assert_eq!(s.tend_copy(&e, true), Wait::Paused);
        s.pause_copy("e", false);
        e.film.as_mut().unwrap().size = 60_000;
        s.tonight.mine_mut("e").agreed = None;
        assert_eq!(s.tend_copy(&e, true), Wait::Giver);

        // Forgotten: the evening they set goes with them.
        s.forget_friend(&friend);
        assert!(s.tonight.all.is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_whole_evening_from_the_question_to_the_room() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        let film = two.2.join("The Long Ridge (2024).mkv").to_string_lossy().into_owned();
        let hour = unix() + 3600;
        let id = two.0.ask_tonight("list", "entry", When::At(hour), Some(&film)).unwrap();
        assert!(two.0.evenings_here().len() == 1 && two.0.question().is_none(), "whoever asks isn't asked");

        two.until("Yacine is asked", 40, |_, b| b.question().is_some());
        assert!(two.1.evenings_here().is_empty(), "Home shows it once answered");
        assert!(two.1.doing.coming.is_empty(), "nothing comes before the yes");
        two.until("the question says how long it takes", 40, |_, b| b.question().is_some_and(|e| b.question_copy(e).contains("should be here at about")));
        assert!(!two.2.join("fetched").exists(), "and nothing is kept of the try");
        two.0.doing.metered = true;
        two.0.use_mobile_data(&id); // This allows getting the film, never giving it.
        two.until("nothing is given on mobile data", 10, |a, _| a.tonight.get(&id).is_some_and(|e| e.givers().next().is_none()));
        two.0.doing.metered = false;
        two.1.answer_tonight(&id, true);
        assert!(two.1.question().is_none());

        two.until("the film arrives without any room, and both know", 40, |a, b| [a, b].iter().all(|s| s.tonight.get(&id).is_some_and(Evening::everyone_has_it)));
        assert!(!two.0.in_room() && !two.1.in_room() && two.1.file.is_none(), "nothing opened by itself");
        let copy = two.1.tonight.mine(&id).path.unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(&film).unwrap());
        assert!(!two.0.film_on_its_way() && !two.1.film_on_its_way());

        // The hour is moved, and then it is there: everyone is called, whoever set it too.
        two.0.set_when(&id, When::At(unix() + 2));
        two.until("both are called in", 40, |a, b| a.calling().is_some() && b.calling().is_some());
        let (a, b) = (two.0.calling().unwrap(), two.1.calling().unwrap());
        assert_eq!((a.line.as_str(), b.line.as_str(), b.film.as_str()), ("It's time", "Hussam is asking you over", "The Long Ridge"));
        two.1.answer_calling(true);
        two.until("the first one waits in the room", 20, |_, b| b.in_room());
        two.0.answer_calling(true);
        two.until("they meet, each with the film open", 40, |a, b| a.members.len() == 1 && b.members.len() == 1 && [&*a, &*b].iter().all(|s| s.file.as_ref().is_some_and(|f| f.name.starts_with("The Long Ridge"))));
        assert!(two.0.is_owner() && !two.1.is_owner(), "the crown is with whoever set it");
        assert!(two.0.stage == Stage::Lobby && two.1.stage == Stage::Lobby, "and nothing plays by itself");
        assert_eq!(two.0.evenings_here().len(), 1);
        two.0.stage = Stage::Watching;
        two.until("the film plays, and the evening is over for Home", 10, |a, _| a.evenings_here().is_empty());
        assert!(two.0.evening_of("list", "entry").is_none() && two.1.evening_of("list", "entry").is_some(), "watched: the film can have another evening");
        two.0.leave_room();
        two.1.leave_room();
        two.until("both left", 10, |a, b| !a.in_room() && !b.in_room());
        assert!(two.0.calling().is_none() && two.1.calling().is_none(), "nobody is called twice");

        // Tomorrow's Lamma remembers; called off, both know it.
        let kept = Tonight::load(&two.2.join("Yacine"));
        assert_eq!(kept.mine(&id).path.as_deref(), Some(copy.as_str()));
        two.1.tonight.mine_mut(&id).watched = true;
        std::fs::remove_file(&copy).unwrap();
        two.until("it sees that the copy is deleted", 10, |_, b| b.tonight.mine(&id).path.is_none());
        assert!(two.1.doing.coming.is_empty() && !std::path::Path::new(&copy).exists(), "watched and deleted: it doesn't come again");
        two.until("nobody stays awake for it", 20, |a, _| a.tonight.get(&id).is_some_and(|e| e.everyone_has_it() && !e.givers().any(|p| p.name == "Yacine")));
        two.0.call_off(&id);
        two.until("Yacine hears it is off", 40, |_, b| b.tonight.get(&id).is_some_and(|e| !e.live(unix())));
        let _ = std::fs::remove_dir_all(&two.2);
    }

    // --- While getting films from friends is locked (see `crate::lock`) ---

    fn says(s: &Session, words: &str) -> bool {
        s.toasts.texts().any(|t| t.contains(words))
    }

    /// Both in one room; the first has the film open.
    fn in_one_room(two: &mut Two) {
        two.0.open_path(&two.2.join("The Long Ridge (2024).mkv").to_string_lossy());
        two.until("the room opens", 20, |a, _| a.in_room());
        let Link::InRoom { invite } = &two.0.link else { unreachable!() };
        two.1.join_code = invite.clone();
        two.1.join_room();
        let me = two.0.me.clone();
        two.until("they see each other, and the film", 40, |a, b| !a.members.is_empty() && b.members.get(&me).is_some_and(|m| m.file.is_some()));
    }

    fn a_moment(two: &mut Two) {
        let start = Instant::now();
        two.until("a moment", 10, |_, _| start.elapsed() > Duration::from_secs(3));
    }

    /// No film has come here, whole or in part.
    fn nothing_came(two: &Two) -> bool {
        std::fs::read_dir(two.2.join("fetched")).map_or(0, Iterator::count) == 0
    }

    #[test]
    fn locked_a_friend_who_asks_gets_nothing_and_is_told_at_once() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        // Hussam's Lamma is locked; Yacine's still gets films, as 0.4.1 does.
        two.0.net.share.set_open(false);
        in_one_room(&mut two);
        let me = two.0.me.clone();
        let theirs = two.1.members[&me].file.clone().unwrap();
        assert!(!theirs.sharing && two.1.fetchable().is_none(), "Yacine's Lamma offers what it will not get");
        assert!(!two.0.gives_films() && two.0.prefs.share_file, "what was chosen in Settings is kept for later");

        // Asked all the same, as a Lamma that had begun getting it would.
        let download = fetch::Download::create(&two.2.join("taken"), &theirs.name, theirs.size, &theirs.fingerprint).unwrap();
        let from: iroh::EndpointId = me.parse().unwrap();
        two.1.net.send(Cmd::Fetch { download: download.clone(), providers: Arc::new(Mutex::new(vec![from])) });
        two.1.net.send(Cmd::Measure { evening: "e".into(), from: me, fingerprint: theirs.fingerprint.clone(), size: theirs.size });
        two.until("the answer that there is nothing", 8, |_, b| b.doing.measured.contains_key("e"));
        assert_eq!(two.1.doing.measured["e"].1, None);
        a_moment(&mut two);
        assert_eq!(download.progress().0, 0, "a locked Lamma gave a film");
        assert!(two.0.net.share.sent().is_empty());
        download.stop();
        two.1.leave_room();
        two.until("it leaves the room as ever", 10, |_, b| !b.in_room());
        let _ = std::fs::remove_dir_all(&two.2);
    }

    #[test]
    fn locked_nothing_is_asked_for_and_the_rest_of_the_room_works() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        // The one without the film is locked; the friend would give it.
        two.1.net.share.set_open(false);
        in_one_room(&mut two);
        assert!(two.0.gives_films() && two.1.fetchable().is_none());
        let (film, from) = two.1.locked_film().expect("the dimmed button has something to stand for");
        assert_eq!(from[0].1, "Hussam");
        two.1.act(Act::Fetch);
        assert!(two.1.fetch.is_none() && two.1.file.is_none() && says(&two.1, crate::lock::WORDS));
        // Not even when something in Lamma asks for it past the button.
        let download = fetch::Download::create(&two.2.join("taken"), &film.name, film.size, &film.fingerprint).unwrap();
        let providers = Arc::new(Mutex::new(vec![two.0.me.parse().unwrap()]));
        two.1.net.send(Cmd::Fetch { download: download.clone(), providers: providers.clone() });
        two.1.net.send(Cmd::FetchAway { download: download.clone(), providers });
        a_moment(&mut two);
        assert!(download.progress().0 == 0 && nothing_came(&two), "a locked Lamma asked for a film");

        // Subtitles are not a film: they still reach everyone.
        let subs = two.2.join("The Long Ridge.srt");
        std::fs::write(&subs, "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
        two.0.share_subtitle(&subs.to_string_lossy());
        two.until("the subtitles arrive", 20, |_, b| b.subtitle.as_ref().is_some_and(|s| s.from == "Hussam"));
        // And with an own copy the evening goes on.
        let own = two.2.join("My copy.mkv");
        std::fs::copy(two.2.join("The Long Ridge (2024).mkv"), &own).unwrap();
        two.1.open_path(&own.to_string_lossy());
        assert!(two.1.locked_film().is_none(), "nothing is missing any more");
        two.0.act(Act::ToggleReady);
        two.1.act(Act::ToggleReady);
        two.until("they watch together", 30, |a, b| a.stage == Stage::Watching && b.stage == Stage::Watching);
        let _ = std::fs::remove_dir_all(&two.2);
    }

    #[test]
    fn locked_what_was_fetched_before_stays_and_a_part_goes_no_further() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        two.0.net.share.set_open(false);
        let folder = two.2.join("fetched");
        std::fs::create_dir_all(&folder).unwrap();
        let whole = folder.join("The Long Ridge (2024).mkv");
        std::fs::copy(two.2.join("The Long Ridge (2024).mkv"), &whole).unwrap();
        let part = fetch::Download::create(&folder, "Half.mkv", 3_000_000, "f-1").unwrap();
        part.stop();
        let films = two.0.fetched_films();
        assert!(films.iter().any(|(path, _, partial)| *path == whole && !partial) && films.iter().any(|(path, _, partial)| *path == part.path && *partial));

        two.0.open_path(&part.path.to_string_lossy());
        assert!(two.0.file.is_none() && says(&two.0, crate::lock::WORDS) && !says(&two.0, "press Fetch"));
        two.0.open_path(&whole.to_string_lossy());
        assert!(two.0.file.as_ref().is_some_and(|f| f.path == whole.to_string_lossy()), "a film fetched before no longer opens");
        assert_eq!(two.0.fetched_films().len(), 2);
        let _ = std::fs::remove_dir_all(&two.2);
    }

    #[test]
    fn locked_an_evening_set_before_neither_copies_nor_rings() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        let film = two.2.join("The Long Ridge (2024).mkv").to_string_lossy().into_owned();
        let id = two.0.ask_tonight("list", "entry", When::NoTime, Some(&film)).unwrap();
        two.until("Yacine is asked", 40, |_, b| b.question().is_some());
        let at = unix() + 8;
        two.0.set_when(&id, When::At(at));
        two.until("and knows the hour", 7, |_, b| b.tonight.get(&id).is_some_and(|e| e.hour() == Some(at)));
        // Now Hussam's Lamma updates, and is locked. Yacine's is not, and says yes.
        two.0.net.share.set_open(false);
        two.0.doing.last_tend = None;
        two.until("Hussam's is put away", 5, |a, _| a.tonight.get(&id).is_some_and(|e| !e.live(unix())));
        assert!(says(&two.0, "The Long Ridge"), "it went without a word");
        two.1.answer_tonight(&id, true);
        two.until("Yacine's Lamma hears it is off, and the hour passes", 40, |a, b| {
            assert!(a.calling().is_none(), "an evening rang on a locked Lamma");
            b.tonight.get(&id).is_some_and(|e| !e.live(unix())) && unix() > at + 2
        });
        assert!(two.1.fetch.is_none() && two.0.net.share.gives_away() == 0 && two.0.net.share.sent().is_empty());
        assert!(!two.0.film_on_its_way() && !two.1.film_on_its_way(), "somebody still waits for the film");
        assert!(two.0.evenings_here().is_empty() && two.0.evening_of("list", "entry").is_none());

        // None can be set now, and an old notice opens nothing.
        assert!(two.0.ask_tonight("list", "entry", When::NoTime, Some(&film)).is_none() && says(&two.0, crate::lock::WORDS));
        two.0.open_evening(&id);
        assert!(matches!(two.0.link, Link::Solo));
        let _ = std::fs::remove_dir_all(&two.2);
    }

    #[test]
    fn locked_a_friend_who_sets_an_evening_does_not_wait_for_us() {
        let _turn = FETCHED.lock().unwrap_or_else(|e| e.into_inner());
        let mut two = two();
        two.1.net.share.set_open(false);
        let film = two.2.join("The Long Ridge (2024).mkv").to_string_lossy().into_owned();
        let at = unix() + 8;
        let id = two.0.ask_tonight("list", "entry", When::At(at), Some(&film)).unwrap();
        let yacine = two.1.me.clone();
        two.until("Hussam's Lamma has an answer", 40, |a, b| {
            assert!(b.question().is_none(), "a locked Lamma asked about an evening");
            a.no_news().is_some()
        });
        assert_eq!(two.0.tonight.get(&id).unwrap().answer(&yacine), Answer::Out);
        assert!(says(&two.1, "Hussam asked about The Long Ridge"), "Yacine never heard what his Lamma answered");
        two.until("the hour passes", 30, |_, b| {
            assert!(b.calling().is_none(), "a locked Lamma rang");
            unix() > at + 2
        });
        assert!(nothing_came(&two) && !two.1.film_on_its_way() && two.1.evenings_here().is_empty());
        let _ = std::fs::remove_dir_all(&two.2);
    }
}
