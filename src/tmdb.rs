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
