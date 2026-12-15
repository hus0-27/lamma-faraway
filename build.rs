// The app icon on Windows. (Finding libmpv and the built-in TMDB key: see core/build.rs.)
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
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
