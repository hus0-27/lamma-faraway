//! Watch history: what was watched on this computer, when, with whom, and
//! where it stopped. It is private: saved in a file on this computer and
//! never sent to the room. Chat is not part of it.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Watching the same movie again within this many seconds continues the
/// same session; after that it counts as a new one.
const SAME_SESSION: i64 = 4 * 3600;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Session {
    /// Unix time, in seconds.
    pub started: i64,
    pub last: i64,
    /// Names of the friends in the movie with us; empty when alone.
    pub with: Vec<String>,
    /// Where we stopped, in seconds.
    #[serde(deserialize_with = "crate::saved::number")]
    pub position: f64,
}

/// Set on a history entry that is an episode of a series or an anime.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EpisodeRef {
    /// The show's key in the shows store.
    pub show: String,
    pub show_title: String,
    pub season: u32,
    pub episode: u32,
    /// The episode's own name, if known.
    pub name: String,
    pub anime: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Movie {
    pub fingerprint: String,
    pub file_name: String,
    /// Where the file was when last watched, to offer "Continue".
    pub path: String,
    pub title: String,
    pub year: String,
    /// TMDB's poster path, if the movie was looked up.
    pub poster: Option<String>,
    #[serde(deserialize_with = "crate::saved::number")]
    pub duration: f64,
    /// Oldest first.
    pub sessions: Vec<Session>,
    /// `None` for a film.
    #[serde(default)]
    pub episode: Option<EpisodeRef>,
}

impl Movie {
    pub fn latest(&self) -> Option<&Session> {
        self.sessions.last()
    }

    pub fn finished(&self) -> bool {
        self.latest().is_some_and(|s| self.duration > 0.0 && s.position >= self.duration * 0.93)
    }
}

/// What we know about the movie playing right now.
pub struct Now<'a> {
    pub fingerprint: &'a str,
    pub file_name: &'a str,
    pub path: &'a str,
    pub title: &'a str,
    pub year: &'a str,
    pub poster: Option<&'a str>,
    pub duration: f64,
    pub position: f64,
    pub with: &'a [String],
    pub episode: Option<EpisodeRef>,
}

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct History {
    /// Most recently watched first.
    pub movies: Vec<Movie>,
}

/// The folder for Lamma's own files on this computer.
///
/// A profile keeps a second set of everything (name, history, saved chat)
/// on the same computer. It is for trying a room with two windows, or for
/// two people sharing one computer.
pub fn data_folder(profile: Option<&str>) -> Option<PathBuf> {
    let base = match std::env::var_os("LAMMA_DATA") {
        Some(folder) => PathBuf::from(folder),
        None => dirs::data_dir()?.join("Lamma Faraway"),
    };
    Some(match profile {
        Some(name) => {
            let clean: String = name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
            base.join("profiles").join(if clean.is_empty() { "other".to_string() } else { clean })
        }
        None => base,
    })
}

impl History {
    pub fn load(folder: &Path) -> Self {
        crate::saved::read(&folder.join("history.json"))
    }

    /// Written to a side file first, then swapped in, so a crash mid-write
    /// cannot leave a broken history behind (see `saved`).
    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        crate::saved::write(&folder.join("history.json"), self)
    }

    /// Note where we are in the movie. Called every few seconds while watching.
    pub fn record(&mut self, time: i64, now: Now) {
        let index = match self.movies.iter().position(|m| m.fingerprint == now.fingerprint) {
            Some(index) => index,
            None => {
                self.movies.push(Movie {
                    fingerprint: now.fingerprint.to_string(),
                    file_name: String::new(),
                    path: String::new(),
                    title: String::new(),
                    year: String::new(),
                    poster: None,
                    duration: 0.0,
                    sessions: Vec::new(),
                    episode: None,
                });
                self.movies.len() - 1
            }
        };
        let mut movie = self.movies.remove(index);
        movie.file_name = now.file_name.to_string();
        movie.path = now.path.to_string();
        movie.title = now.title.to_string();
        movie.episode = now.episode;
        movie.year = now.year.to_string();
        movie.poster = now.poster.map(str::to_string).or(movie.poster);
        if now.duration > 0.0 {
            movie.duration = now.duration;
        }
        match movie.sessions.last_mut() {
            Some(session) if time - session.last < SAME_SESSION => {
                session.last = time;
                session.position = now.position;
                for name in now.with {
                    if !session.with.contains(name) {
                        session.with.push(name.clone());
                    }
                }
            }
            _ => movie.sessions.push(Session { started: time, last: time, with: now.with.to_vec(), position: now.position }),
        }
        self.movies.insert(0, movie);
    }

    pub fn remove(&mut self, fingerprint: &str) {
        self.movies.retain(|m| m.fingerprint != fingerprint);
    }
}

/// The file a poster is kept in, so history can show it offline.
pub fn poster_file(folder: &Path, tmdb_path: &str) -> PathBuf {
    let name: String = tmdb_path.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
    folder.join("posters").join(name.trim_start_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now<'a>(fingerprint: &'a str, position: f64, with: &'a [String]) -> Now<'a> {
        Now { fingerprint, file_name: "a.mkv", path: "/movies/a.mkv", title: "A Film", year: "2024", poster: None, duration: 6000.0, position, with, episode: None }
    }

    #[test]
    fn one_evening_is_one_session_and_friends_add_up() {
        let mut history = History::default();
        let karim = vec!["Karim".to_string()];
        let both = vec!["Karim".to_string(), "Walid".to_string()];
        history.record(1000, now("aaaa", 10.0, &karim));
        history.record(1010, now("aaaa", 20.0, &both));
        history.record(1020, now("aaaa", 30.0, &karim));
        assert_eq!(history.movies.len(), 1);
        let movie = &history.movies[0];
        assert_eq!(movie.sessions.len(), 1);
        assert_eq!(movie.latest().unwrap().with, both);
        assert_eq!(movie.latest().unwrap().position, 30.0);
        assert!(!movie.finished());
    }

    #[test]
    fn another_day_is_a_new_session_and_recent_goes_first() {
        let mut history = History::default();
        history.record(1000, now("aaaa", 3000.0, &[]));
        history.record(2000, now("bbbb", 50.0, &[]));
        assert_eq!(history.movies[0].fingerprint, "bbbb");
        history.record(1000 + SAME_SESSION + 1, now("aaaa", 5900.0, &["Chems".to_string()]));
        assert_eq!(history.movies[0].fingerprint, "aaaa");
        assert_eq!(history.movies[0].sessions.len(), 2);
        assert!(history.movies[0].sessions[0].with.is_empty());
        assert!(history.movies[0].finished());
        history.remove("bbbb");
        assert_eq!(history.movies.len(), 1);
    }

    #[test]
    fn survives_saving_and_loading() {
        let folder = std::env::temp_dir().join(format!("lamma-history-{}", std::process::id()));
        let mut history = History::default();
        history.record(1000, now("aaaa", 12.5, &["Karim".to_string()]));
        history.save(&folder).unwrap();
        assert_eq!(History::load(&folder), history);
        assert_eq!(History::load(&folder.join("missing")), History::default());
        assert_eq!(poster_file(&folder, "/../ab12.jpg"), folder.join("posters").join("ab12.jpg"));
        std::fs::remove_dir_all(&folder).ok();
    }

    /// A history hurt by an earlier version (a time written as `null`) is read again.
    #[test]
    fn a_history_hurt_before_is_read_again() {
        let folder = std::env::temp_dir().join(format!("lamma-history-hurt-{}", std::process::id()));
        let mut history = History::default();
        history.record(1000, now("aaaa", 12.5, &["Karim".to_string()]));
        history.record(2000, now("bbbb", f64::NAN, &[]));
        history.movies[0].duration = f64::INFINITY;
        history.save(&folder).unwrap();
        let back = History::load(&folder);
        std::fs::remove_dir_all(&folder).ok();
        assert_eq!(back.movies.iter().map(|m| m.fingerprint.as_str()).collect::<Vec<_>>(), ["bbbb", "aaaa"]);
        assert_eq!((back.movies[0].duration, back.movies[0].sessions[0].position, back.movies[1].sessions[0].position), (0.0, 0.0, 12.5));
    }
}
