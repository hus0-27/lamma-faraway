//! Two friends with the same watch list, each on their own Lamma: what one of them presses
//! holds when the other's copy of the list arrives, whoever knocks first. The buttons are the
//! session's own, which the computer and the phone both press.

use lamma_core::lists::{Entry, Lists, Person, Standing, Vote, WatchList};
use lamma_core::session::Session;
use lamma_core::tmdb::Found;
use lamma_design::identity::Identity;
use std::path::PathBuf;
use std::time::Duration;

const LIST: &str = "list";

fn unix() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Dates on a list are whole seconds: wait until the next press has a later one.
fn a_moment_later() {
    std::thread::sleep(Duration::from_millis(1100));
}

fn film() -> Found {
    Found { series: false, id: 7, title: "The Long Ridge".into(), year: "2024".into(), poster: None, overview: String::new(), rating: 0.0 }
}

/// Someone with a copy of the list.
trait Friend {
    fn id(&self) -> String;
    fn lists(&self) -> &Lists;
    fn take(&mut self, from: &str, lists: Vec<WatchList>);

    fn list(&self) -> &WatchList {
        &self.lists().all[0]
    }
    /// The films they see on the list.
    fn sees(&self) -> Vec<&Entry> {
        self.list().shown()
    }
    fn sees_watched(&self) -> bool {
        let [film] = self.sees()[..] else { panic!("one film was expected") };
        self.list().standing(film) == Standing::Watched
    }
}

impl Friend for Session {
    fn id(&self) -> String {
        self.me.clone()
    }
    fn lists(&self) -> &Lists {
        &self.lists
    }
    fn take(&mut self, from: &str, lists: Vec<WatchList>) {
        let me = self.me.clone();
        self.lists.receive(from, &me, lists, unix());
    }
}

/// A friend still on 0.4.1, as far as this goes: dates before 1970 are 0 to it, and of two
/// dates it keeps the later one. Its buttons write 0 for "not watched" and "back on the list".
struct Older {
    id: String,
    lists: Lists,
}

impl Friend for Older {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn lists(&self) -> &Lists {
        &self.lists
    }
    fn take(&mut self, _: &str, lists: Vec<WatchList>) {
        let now = unix();
        for theirs in &lists[0].entries {
            let (removed_at, watched_at) = (theirs.removed_at.clamp(0, now), theirs.watched_at.clamp(0, now));
            match self.lists.all[0].entries.iter_mut().find(|e| e.id == theirs.id) {
                Some(mine) => {
                    mine.removed_at = mine.removed_at.max(removed_at);
                    mine.watched_at = mine.watched_at.max(watched_at);
                    for (who, vote) in theirs.votes.iter().filter(|(who, _)| **who != self.id) {
                        if mine.votes.get(who).is_none_or(|v| v.1 < vote.1) {
                            mine.votes.insert(who.clone(), *vote);
                        }
                    }
                }
                None => self.lists.all[0].entries.push(Entry { removed_at, watched_at, ..theirs.clone() }),
            }
        }
    }
}

/// `one` knocks on `two`'s door: brings the lists, and gets theirs as they were before. They
/// travel as they do between apps.
fn knock(one: &mut dyn Friend, two: &mut dyn Friend) {
    let packed = |from: &dyn Friend, to: &dyn Friend| postcard::to_stdvec(&from.lists().for_friend(&to.id())).unwrap();
    let (brought, answer) = (packed(one, two), packed(two, one));
    two.take(&one.id(), postcard::from_bytes(&brought).unwrap());
    one.take(&two.id(), postcard::from_bytes(&answer).unwrap());
}

/// A few rounds of it, as over an evening. `turned`: the other one knocks first.
fn an_evening(one: &mut dyn Friend, two: &mut dyn Friend, turned: bool) {
    for round in 0..4 {
        if (round % 2 == 0) == turned { knock(two, one) } else { knock(one, two) }
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    // SAFETY: every test here sets the same value, and nothing reads it before.
    unsafe { std::env::set_var("LAMMA_NO_RELAY", "1") };
    let folder = std::env::temp_dir().join(format!("lamma-watch-lists-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    Folder(folder)
}

fn open(folder: &Folder, name: &str) -> Session {
    Session::new(egui::Context::default(), None, Some(folder.0.join(name)))
}

fn person(id: &str) -> Person {
    Person { id: id.into(), name: "Someone".into(), identity: Identity::default() }
}

/// The list as it stands for these people: one film, everyone in.
fn shared(people: &[String]) -> WatchList {
    let mut list = WatchList::new(LIST.into(), "Friday nights", people.iter().map(|id| person(id)).collect(), 1);
    list.entries.push(Entry {
        id: "film".into(),
        series: false,
        tmdb: film().id,
        title: film().title,
        year: film().year,
        poster: None,
        backdrop: None,
        overview: String::new(),
        rating: 0.0,
        genres: Vec::new(),
        length: 131,
        trailer: None,
        source: None,
        added_by: people[0].clone(),
        added_at: 1,
        votes: people.iter().map(|id| (id.clone(), (Vote::In, 1))).collect(),
        removed_at: 0,
        watched_at: 0,
    });
    list
}

fn two(folder: &Folder) -> (Session, Session) {
    let (mut hussam, mut yacine) = (open(folder, "hussam"), open(folder, "yacine"));
    let list = shared(&[hussam.me.clone(), yacine.me.clone()]);
    hussam.lists.all.push(list.clone());
    yacine.lists.all.push(list);
    (hussam, yacine)
}

fn one_and_an_older(folder: &Folder) -> (Session, Older) {
    let mut hussam = open(folder, "hussam");
    let id = "an-older-lamma".to_string();
    let list = shared(&[hussam.me.clone(), id.clone()]);
    hussam.lists.all.push(list.clone());
    (hussam, Older { id, lists: Lists { all: vec![list] } })
}

#[test]
fn not_watched_holds_when_a_friends_copy_arrives() {
    for turned in [false, true] {
        let folder = folder(&format!("not-watched-{turned}"));
        let (mut hussam, mut yacine) = two(&folder);
        hussam.mark_watched(LIST, "film");
        an_evening(&mut hussam, &mut yacine, turned);
        assert!(hussam.sees_watched() && yacine.sees_watched());

        a_moment_later();
        hussam.mark_watched(LIST, "film");
        an_evening(&mut hussam, &mut yacine, turned);
        assert!(!hussam.sees_watched(), "\"Not watched\" was undone by the friend's copy (turned: {turned})");
        assert!(!yacine.sees_watched(), "the friend still sees it as watched (turned: {turned})");
        assert_eq!(hussam.list().standing(hussam.sees()[0]), Standing::Ready, "everyone's \"I'm in\" is still there");

        // It is still so after Lamma was closed, and the friend can say otherwise later.
        hussam.lists_changed(true);
        assert_eq!(Lists::load(&folder.0.join("hussam")), hussam.lists);
        a_moment_later();
        yacine.mark_watched(LIST, "film");
        an_evening(&mut hussam, &mut yacine, turned);
        assert!(hussam.sees_watched() && yacine.sees_watched(), "watched later is watched (turned: {turned})");
    }
}

#[test]
fn a_film_added_back_stays_when_a_friends_copy_arrives() {
    for turned in [false, true] {
        let folder = folder(&format!("added-back-{turned}"));
        let (mut hussam, mut yacine) = two(&folder);
        hussam.remove_from_list(LIST, "film");
        an_evening(&mut hussam, &mut yacine, turned);
        assert!(hussam.sees().is_empty() && yacine.sees().is_empty());

        a_moment_later();
        hussam.add_to_list(LIST, &film(), None);
        an_evening(&mut hussam, &mut yacine, turned);
        for (who, friend) in [("the one who added it", &hussam), ("the friend", &yacine)] {
            let titles: Vec<&str> = friend.sees().iter().map(|e| e.title.as_str()).collect();
            assert_eq!(titles, ["The Long Ridge"], "{who} does not have the film once (turned: {turned})");
            assert_eq!(friend.sees()[0].vote_of(&hussam.me), Some(Vote::In));
        }

        // Added when it is there already, it is not there twice; and it can be removed again.
        yacine.add_to_list(LIST, &film(), None);
        assert_eq!(yacine.sees().len(), 1);
        let again = yacine.sees()[0].id.clone();
        yacine.remove_from_list(LIST, &again);
        an_evening(&mut hussam, &mut yacine, turned);
        assert!(hussam.sees().is_empty() && yacine.sees().is_empty(), "removed again is removed (turned: {turned})");
    }
}

/// Pressed one after the other within a second, the last press is the one that counts.
#[test]
fn quick_presses_end_as_the_last_one() {
    let folder = folder("quick");
    let (mut hussam, mut yacine) = two(&folder);
    for watched in [true, false, true, false] {
        hussam.mark_watched(LIST, "film");
        knock(&mut hussam, &mut yacine);
        assert_eq!(hussam.sees_watched(), watched);
    }
    a_moment_later();
    an_evening(&mut hussam, &mut yacine, true);
    assert!(!hussam.sees_watched() && !yacine.sees_watched());
    hussam.remove_from_list(LIST, "film");
    hussam.add_to_list(LIST, &film(), None);
    an_evening(&mut hussam, &mut yacine, true);
    assert_eq!((hussam.sees().len(), yacine.sees().len()), (1, 1));
}

/// What a friend on 0.4.1 knows cannot undo it here, and once they update they see it too.
#[test]
fn a_friend_on_0_4_1_does_not_undo_not_watched_here() {
    for turned in [false, true] {
        let folder = folder(&format!("older-watched-{turned}"));
        let (mut hussam, mut older) = one_and_an_older(&folder);
        hussam.mark_watched(LIST, "film");
        an_evening(&mut hussam, &mut older, turned);
        assert!(hussam.sees_watched() && older.sees_watched());
        a_moment_later();
        hussam.mark_watched(LIST, "film");
        an_evening(&mut hussam, &mut older, turned);
        assert!(!hussam.sees_watched(), "a friend on 0.4.1 undid \"Not watched\" (turned: {turned})");
        assert_eq!(older.sees().len(), 1, "the film is still on the older one's list");
        // Theirs still says watched: 0.4.1 has no way to learn it. The same press there settles it.
        assert!(older.sees_watched());
        older.lists.all[0].entries[0].watched_at = 0;
        an_evening(&mut hussam, &mut older, turned);
        assert!(!hussam.sees_watched() && !older.sees_watched());
    }
}

/// A film added back comes back for a friend on 0.4.1 as well, and nothing they know takes it
/// away again.
#[test]
fn a_friend_on_0_4_1_sees_a_film_that_was_added_back() {
    for turned in [false, true] {
        let folder = folder(&format!("older-back-{turned}"));
        let (mut hussam, mut older) = one_and_an_older(&folder);
        hussam.remove_from_list(LIST, "film");
        an_evening(&mut hussam, &mut older, turned);
        assert!(hussam.sees().is_empty() && older.sees().is_empty());
        a_moment_later();
        hussam.add_to_list(LIST, &film(), None);
        an_evening(&mut hussam, &mut older, turned);
        assert_eq!(hussam.sees().len(), 1, "a friend on 0.4.1 took the film away again (turned: {turned})");
        assert_eq!(older.sees().len(), 1, "the film is missing for a friend on 0.4.1 (turned: {turned})");
    }
}
