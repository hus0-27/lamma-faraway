// Where to find libmpv when linking, the app icon on Windows, and the built-in TMDB key.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    builtin_tmdb_key();
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" {
        // Homebrew's libmpv.
        for dir in ["/opt/homebrew/lib", "/usr/local/lib"] {
            if std::path::Path::new(dir).exists() {
                println!("cargo:rustc-link-search=native={dir}");
            }
        }
    }
    if os == "windows" {
        // MPV_DIR: the folder holding mpv.lib (made from the libmpv developer package).
        println!("cargo:rerun-if-env-changed=MPV_DIR");
        if let Ok(dir) = std::env::var("MPV_DIR") {
            println!("cargo:rustc-link-search=native={dir}");
        }
        #[cfg(windows)]
        {
            let mut resource = winresource::WindowsResource::new();
            resource.set_icon("design/assets/icon/lamma.ico");
            resource.set("ProductName", "Lamma Faraway");
            resource.set("FileDescription", "Lamma Faraway");
            if let Err(error) = resource.compile() {
                println!("cargo:warning=could not set the app icon: {error}");
            }
        }
    }
}

/// Put the TMDB key inside the app, so nobody has to add a file. It comes from the
/// TMDB_KEY setting (GitHub keeps it as a secret for the online builds) or from
/// `tmdb-key.txt` in the project folder (builds on your own computer). It is never
/// printed, and it is stored scrambled so it cannot be read straight out of the program.
fn builtin_tmdb_key() {
    println!("cargo:rerun-if-env-changed=TMDB_KEY");
    println!("cargo:rerun-if-changed=tmdb-key.txt");
    let key = std::env::var("TMDB_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .or_else(|| std::fs::read_to_string("tmdb-key.txt").ok())
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    let Some(key) = key else { return };
    if !(16..=64).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        println!("cargo:warning=The TMDB key was left out: it is not in the usual form (the 32-letter \"API Key\" from TMDB's settings).");
        return;
    }
    let scrambled: String = key.bytes().enumerate().map(|(i, b)| format!("{:02x}", b ^ SCRAMBLE[i % SCRAMBLE.len()])).collect();
    println!("cargo:rustc-env=LAMMA_TMDB_BUILTIN={scrambled}");
}

/// Shared with src/tmdb.rs, which turns the key back.
const SCRAMBLE: [u8; 8] = [0x4c, 0x61, 0x6d, 0x6d, 0x61, 0x21, 0x7f, 0x13];
