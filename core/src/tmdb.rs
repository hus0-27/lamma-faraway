//! Movie details (title, year, runtime, rating, plot, poster) from TMDB.
//!
//! Only someone with a TMDB key looks a movie up; the result is sent to the
//! room, and every member downloads the poster picture itself (pictures need
//! no key). The key lives in a file named `tmdb-key.txt` and never leaves
//! this computer except in requests to TMDB.
//!
//! This product uses the TMDB API but is not endorsed or certified by TMDB.

use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const CREDIT: &str = "Film details from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MovieCard {
    pub title: String,
    pub year: String,
    /// Minutes; 0 if unknown.
    pub runtime: u32,
    /// Out of 10; 0 if unrated.
    pub rating: f32,
    pub genres: Vec<String>,
    pub overview: String,
    /// TMDB's path for the poster picture, e.g. "/abc123.jpg".
    pub poster: Option<String>,
    /// A wide still from the film, shown behind the lobby.
    pub backdrop: Option<String>,
}

/// A series or anime episode: the show, and the episode that is open.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ShowCard {
    pub id: u64,
    pub title: String,
    pub year: String,
    /// Japanese animation. An anime film is a film, not this.
    pub anime: bool,
    pub rating: f32,
    pub genres: Vec<String>,
    pub overview: String,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub season: u32,
    pub episode: u32,
    pub episode_name: String,
    pub episode_overview: String,
    /// Minutes; 0 if unknown.
    pub runtime: u32,
    /// The episodes of this season.
    pub episodes: Vec<crate::shows::EpisodeInfo>,
    /// How many seasons the show has (specials not counted).
    pub seasons: u32,
}

impl ShowCard {
    /// The same details in the shape the film screens already show.
    pub fn as_movie(&self) -> MovieCard {
        MovieCard {
            title: self.title.clone(),
            year: self.year.clone(),
            runtime: self.runtime,
            rating: self.rating,
            genres: self.genres.clone(),
            overview: if self.episode_overview.is_empty() { self.overview.clone() } else { self.episode_overview.clone() },
            poster: self.poster.clone(),
            backdrop: self.backdrop.clone(),
        }
    }

    /// "Season 1 · Episode 3 · Name"
    pub fn line(&self) -> String {
        let name = if self.episode_name.is_empty() || self.episode_name == format!("Episode {}", self.episode) { String::new() } else { format!(" · {}", self.episode_name) };
        format!("Season {} · Episode {}{name}", self.season, self.episode)
    }
}

fn api_base() -> String {
    std::env::var("LAMMA_TMDB_API").unwrap_or_else(|_| "https://api.themoviedb.org/3".into())
}

fn image_base() -> String {
    std::env::var("LAMMA_TMDB_IMG").unwrap_or_else(|_| "https://image.tmdb.org/t/p".into())
}

/// Look for `tmdb-key.txt` next to where the app was started, in Lamma's data folder, next to the
/// program itself, and in the project folder when run with `cargo run`.
pub fn read_key() -> Option<String> {
    let mut folders = Vec::new();
    folders.extend(std::env::current_dir().ok());
    // For the installed app: Lamma's own data folder.
    folders.extend(dirs::data_dir().map(|d| d.join("Lamma Faraway")));
    if let Ok(exe) = std::env::current_exe() {
        folders.extend(exe.ancestors().skip(1).take(3).map(|p| p.to_path_buf()));
    }
    // A key file someone puts in place wins; otherwise the one built into the app.
    folders
        .iter()
        .find_map(|folder| {
            let key = std::fs::read_to_string(folder.join("tmdb-key.txt")).ok()?.trim().to_string();
            (!key.is_empty()).then_some(key)
        })
        .or_else(builtin_key)
}

/// The key put inside the app when it was built (see build.rs), if there was one.
fn builtin_key() -> Option<String> {
    const SCRAMBLE: [u8; 8] = [0x4c, 0x61, 0x6d, 0x6d, 0x61, 0x21, 0x7f, 0x13];
    let hex = option_env!("LAMMA_TMDB_BUILTIN")?;
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).enumerate().map(|(i, at)| Some(u8::from_str_radix(hex.get(at..at + 2)?, 16).ok()? ^ SCRAMBLE[i % SCRAMBLE.len()])).collect();
    String::from_utf8(bytes?).ok().filter(|k| !k.is_empty())
}

#[cfg(test)]
mod tests {
    #[test]
    fn anime_numbering_counts_through_the_seasons() {
        let counts = [(1, 61), (2, 16), (3, 14)];
        assert_eq!(super::from_absolute(&counts, 61), Some((1, 61)));
        assert_eq!(super::from_absolute(&counts, 62), Some((2, 1)));
        assert_eq!(super::from_absolute(&counts, 80), Some((3, 3)));
        assert_eq!(super::from_absolute(&counts, 500), None);
    }

    #[test]
    fn the_lobby_still_is_a_wordless_one_other_than_the_main_backdrop() {
        let details = serde_json::json!({
            "backdrop_path": "/main.jpg",
            "images": { "backdrops": [
                { "file_path": "/main.jpg", "iso_639_1": null, "width": 3840, "vote_average": 9.0, "vote_count": 9 },
                { "file_path": "/titled.jpg", "iso_639_1": "en", "width": 3840, "vote_average": 8.0, "vote_count": 9 },
                { "file_path": "/small.jpg", "iso_639_1": null, "width": 780, "vote_average": 7.0, "vote_count": 9 },
                { "file_path": "/still.jpg", "iso_639_1": null, "width": 1920, "vote_average": 5.5, "vote_count": 3 }
            ]}
        });
        assert_eq!(super::pick_backdrop(&details).as_deref(), Some("/still.jpg"));
        assert_eq!(super::pick_backdrop(&serde_json::json!({ "backdrop_path": "/main.jpg" })).as_deref(), Some("/main.jpg"));
    }

    #[test]
    fn a_scrambled_key_turns_back() {
        const SCRAMBLE: [u8; 8] = [0x4c, 0x61, 0x6d, 0x6d, 0x61, 0x21, 0x7f, 0x13];
        let key = "0123456789abcdef0123456789abcdef";
        let hex: String = key.bytes().enumerate().map(|(i, b)| format!("{:02x}", b ^ SCRAMBLE[i % 8])).collect();
        assert!(!hex.contains("0123"));
        let back: Vec<u8> = (0..hex.len()).step_by(2).enumerate().map(|(i, at)| u8::from_str_radix(&hex[at..at + 2], 16).unwrap() ^ SCRAMBLE[i % 8]).collect();
        assert_eq!(String::from_utf8(back).unwrap(), key);
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).build()
}

/// Describe a failure without ever repeating the request address, which
/// contains the key.
fn explain(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(401, _) => "TMDB did not accept the key in tmdb-key.txt".into(),
        ureq::Error::Status(code, _) => format!("TMDB answered with error {code}"),
        ureq::Error::Transport(t) => format!("Could not reach TMDB ({})", t.kind()),
    }
}

fn get(key: &str, path: &str, query: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let mut request = agent().get(&format!("{}{path}", api_base()));
    // A long key is a "read access token" and goes in a header; a short one
    // is a classic API key and goes in the address.
    if key.len() > 40 {
        request = request.set("Authorization", &format!("Bearer {key}"));
    } else {
        request = request.query("api_key", key);
    }
    for (name, value) in query {
        request = request.query(name, value);
    }
    request.call().map_err(explain)?.into_json().map_err(|_| "TMDB sent an answer Lamma could not read".to_string())
}

/// Find a movie by title (and year, if known). `Ok(None)` means no match.
pub fn lookup(key: &str, title: &str, year: Option<&str>) -> Result<Option<MovieCard>, String> {
    let mut query = vec![("query", title), ("include_adult", "false")];
    if let Some(year) = year {
        query.push(("year", year));
    }
    let found = get(key, "/search/movie", &query)?;
    let Some(first) = found["results"].as_array().and_then(|r| r.first()) else {
        return Ok(None);
    };
    let Some(id) = first["id"].as_u64() else { return Ok(None) };
    // The search result lacks runtime and genre names; the details have them.
    // With the details come the film's pictures without words on them: real stills,
    // unlike the main backdrop, which is often the poster's own artwork.
    let details = get(key, &format!("/movie/{id}"), &[("append_to_response", "images"), ("include_image_language", "null")]).unwrap_or_else(|_| first.clone());
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let mut overview = text(&details["overview"]);
    if overview.chars().count() > 600 {
        overview = overview.chars().take(597).collect::<String>() + "...";
    }
    Ok(Some(MovieCard {
        title: text(&details["title"]),
        year: text(&details["release_date"]).chars().take(4).collect(),
        runtime: details["runtime"].as_u64().unwrap_or(0) as u32,
        rating: details["vote_average"].as_f64().unwrap_or(0.0) as f32,
        genres: details["genres"].as_array().map(|g| g.iter().map(|x| text(&x["name"])).filter(|n| !n.is_empty()).take(3).collect()).unwrap_or_default(),
        overview,
        poster: details["poster_path"].as_str().map(str::to_string),
        backdrop: pick_backdrop(&details),
    }))
}

/// A still from the film for behind the lobby: the best-liked one without words that is
/// not the main backdrop, then the main backdrop if there is nothing else.
fn pick_backdrop(details: &serde_json::Value) -> Option<String> {
    let main = details["backdrop_path"].as_str();
    let mut stills: Vec<(&str, f64, u64)> = details["images"]["backdrops"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|b| b["iso_639_1"].is_null() && b["width"].as_u64().unwrap_or(0) >= 1280)
                .filter_map(|b| Some((b["file_path"].as_str()?, b["vote_average"].as_f64().unwrap_or(0.0), b["vote_count"].as_u64().unwrap_or(0))))
                .collect()
        })
        .unwrap_or_default();
    stills.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
    stills.iter().map(|s| s.0).find(|path| Some(*path) != main).or(main).map(str::to_string)
}

/// Where episode number `absolute` falls when a show's seasons are counted through, as anime
/// releases number them ("One Piece - 1071"). `counts` is (season, episodes in it).
fn from_absolute(counts: &[(u32, u32)], absolute: u32) -> Option<(u32, u32)> {
    let mut left = absolute;
    for (season, count) in counts {
        if left <= *count {
            return Some((*season, left));
        }
        left -= count;
    }
    None
}

/// Find a series by name, and the episode asked for. `season` is `None` when the file name
/// only had an episode number. `Ok(None)` means no match.
pub fn lookup_show(key: &str, title: &str, season: Option<u32>, episode: u32) -> Result<Option<ShowCard>, String> {
    let found = get(key, "/search/tv", &[("query", title), ("include_adult", "false")])?;
    let Some(id) = found["results"].as_array().and_then(|r| r.first()).and_then(|first| first["id"].as_u64()) else { return Ok(None) };
    let details = get(key, &format!("/tv/{id}"), &[("append_to_response", "images"), ("include_image_language", "null")])?;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let counts: Vec<(u32, u32)> = details["seasons"]
        .as_array()
        .map(|all| all.iter().filter_map(|s| Some((s["season_number"].as_u64()? as u32, s["episode_count"].as_u64()? as u32))).filter(|(n, _)| *n > 0).collect())
        .unwrap_or_default();
    // "Show - 30" with no season: season 1 if it has that many, else count through the seasons.
    let (season, episode) = match season {
        Some(season) => (season, episode),
        None if counts.first().is_none_or(|(_, count)| episode <= *count) => (1, episode),
        None => from_absolute(&counts, episode).unwrap_or((1, episode)),
    };
    let episodes: Vec<crate::shows::EpisodeInfo> = get(key, &format!("/tv/{id}/season/{season}"), &[])
        .ok()
        .and_then(|s| s["episodes"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .take(400)
        .map(|e| crate::shows::EpisodeInfo { number: e["episode_number"].as_u64().unwrap_or(0) as u32, name: text(&e["name"]).chars().take(80).collect(), runtime: e["runtime"].as_u64().unwrap_or(0) as u32 })
        .collect();
    let this = get(key, &format!("/tv/{id}/season/{season}/episode/{episode}"), &[]).unwrap_or(serde_json::Value::Null);
    let trim = |mut words: String| {
        if words.chars().count() > 600 {
            words = words.chars().take(597).collect::<String>() + "...";
        }
        words
    };
    let genres: Vec<String> = details["genres"].as_array().map(|g| g.iter().map(|x| text(&x["name"])).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
    let japanese = details["original_language"].as_str() == Some("ja") || details["origin_country"].as_array().is_some_and(|c| c.iter().any(|x| x.as_str() == Some("JP")));
    let listed = episodes.iter().find(|e| e.number == episode);
    Ok(Some(ShowCard {
        id,
        title: text(&details["name"]),
        year: text(&details["first_air_date"]).chars().take(4).collect(),
        anime: japanese && genres.iter().any(|g| g == "Animation"),
        rating: details["vote_average"].as_f64().unwrap_or(0.0) as f32,
        genres: genres.into_iter().take(3).collect(),
        overview: trim(text(&details["overview"])),
        poster: details["poster_path"].as_str().map(str::to_string),
        backdrop: this["still_path"].as_str().map(str::to_string).or_else(|| pick_backdrop(&details)),
        season,
        episode,
        episode_name: this["name"].as_str().map(str::to_string).or_else(|| listed.map(|e| e.name.clone())).unwrap_or_default(),
        episode_overview: trim(text(&this["overview"])),
        runtime: this["runtime"].as_u64().map(|m| m as u32).or_else(|| listed.map(|e| e.runtime)).unwrap_or(0),
        episodes,
        seasons: counts.len() as u32,
    }))
}

/// Download a poster picture. Needs no key.
pub fn poster(path: &str) -> Result<Vec<u8>, String> {
    picture(path, "w500")
}

/// Download the wide still for the lobby. Needs no key.
pub fn backdrop(path: &str) -> Result<Vec<u8>, String> {
    picture(path, "w1280")
}

fn picture(path: &str, size: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if !path.starts_with('/') || path.contains("..") {
        return Err("Unexpected picture address".into());
    }
    let response = agent().get(&format!("{}/{size}{path}", image_base())).call().map_err(explain)?;
    let mut bytes = Vec::new();
    response.into_reader().take(4_000_000).read_to_end(&mut bytes).map_err(|_| "The poster download was cut off".to_string())?;
    Ok(bytes)
}

/// A film or series found by a search, for choosing what someone meant.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Found {
    /// true: a series; false: a film.
    pub series: bool,
    pub id: u64,
    pub title: String,
    pub year: String,
    pub poster: Option<String>,
    pub overview: String,
    pub rating: f32,
}

fn found_from(item: &serde_json::Value, series: bool) -> Option<Found> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let title = text(if series { &item["name"] } else { &item["title"] });
    let date = text(if series { &item["first_air_date"] } else { &item["release_date"] });
    let mut overview = text(&item["overview"]);
    if overview.chars().count() > 400 {
        overview = overview.chars().take(397).collect::<String>() + "...";
    }
    (!title.is_empty()).then(|| Found {
        series,
        id: item["id"].as_u64().unwrap_or(0),
        title,
        year: date.chars().take(4).collect(),
        poster: item["poster_path"].as_str().map(str::to_string),
        overview,
        rating: item["vote_average"].as_f64().unwrap_or(0.0) as f32,
    })
}

/// Films and series whose name matches, best first (at most 6).
pub fn search_any(key: &str, text: &str) -> Result<Vec<Found>, String> {
    let found = get(key, "/search/multi", &[("query", text), ("include_adult", "false")])?;
    Ok(found["results"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|item| match item["media_type"].as_str() {
                    Some("movie") => found_from(item, false),
                    Some("tv") => found_from(item, true),
                    _ => None,
                })
                .take(6)
                .collect()
        })
        .unwrap_or_default())
}

/// The film or series an IMDb id (tt1234567) points to.
pub fn find_imdb(key: &str, imdb: &str) -> Result<Option<Found>, String> {
    let found = get(key, &format!("/find/{imdb}"), &[("external_source", "imdb_id")])?;
    Ok(found["movie_results"].as_array().and_then(|r| r.first()).and_then(|m| found_from(m, false)).or_else(|| found["tv_results"].as_array().and_then(|r| r.first()).and_then(|m| found_from(m, true))))
}

/// The rest of what a watch list shows: length, genres, a trailer, a wide still.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct More {
    /// Minutes for a film; 0 if unknown.
    pub runtime: u32,
    /// Seasons for a series.
    pub seasons: u32,
    pub genres: Vec<String>,
    /// A YouTube video id for the trailer.
    pub trailer: Option<String>,
    pub backdrop: Option<String>,
}

pub fn more(key: &str, series: bool, id: u64) -> Result<More, String> {
    let path = if series { format!("/tv/{id}") } else { format!("/movie/{id}") };
    let details = get(key, &path, &[("append_to_response", "videos")])?;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    // The official trailer first, then any trailer, then a teaser.
    let videos: Vec<&serde_json::Value> = details["videos"]["results"].as_array().map(|v| v.iter().filter(|x| x["site"].as_str() == Some("YouTube")).collect()).unwrap_or_default();
    let pick = |kind: &str, official: bool| videos.iter().find(|v| v["type"].as_str() == Some(kind) && (!official || v["official"].as_bool() == Some(true))).map(|v| text(&v["key"]));
    Ok(More {
        runtime: details["runtime"].as_u64().unwrap_or(0) as u32,
        seasons: details["number_of_seasons"].as_u64().unwrap_or(0) as u32,
        genres: details["genres"].as_array().map(|g| g.iter().map(|x| text(&x["name"])).filter(|n| !n.is_empty()).take(3).collect()).unwrap_or_default(),
        trailer: pick("Trailer", true).or_else(|| pick("Trailer", false)).or_else(|| pick("Teaser", false)).filter(|k| !k.is_empty()),
        backdrop: details["backdrop_path"].as_str().map(str::to_string),
    })
}

/// A film or series by its TMDB id.
pub fn by_id(key: &str, series: bool, id: u64) -> Result<Option<Found>, String> {
    let path = if series { format!("/tv/{id}") } else { format!("/movie/{id}") };
    Ok(found_from(&get(key, &path, &[])?, series))
}
