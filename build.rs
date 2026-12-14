// Where to find libmpv when linking, and the app icon on Windows.
fn main() {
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
