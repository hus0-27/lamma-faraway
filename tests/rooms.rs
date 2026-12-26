//! The real window: enter a room, watch with a stand-in friend, leave, and again. It must
//! still be in the library at the end, and calm there. (See src/room_check.rs.)
//!
//! It needs a screen with OpenGL, so it runs where there is one: on Linux with a display, and
//! elsewhere when LAMMA_WINDOW_TESTS is set.

use std::process::Command;

#[test]
fn leaving_rooms_in_the_real_window_stays_in_the_library() {
    let screen = cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_some();
    if !screen && std::env::var_os("LAMMA_WINDOW_TESTS").is_none() {
        eprintln!("skipped: no screen to open a window on");
        return;
    }
    let log = std::env::temp_dir().join(format!("lamma-rooms-{}.txt", std::process::id()));
    let ended = Command::new(env!("CARGO_BIN_EXE_lamma"))
        .args(["--check-rooms", "4"])
        .env("LAMMA_WINDOW", "980x620")
        .env("LAMMA_CHECK_WATCH", "5")
        .env("LAMMA_CHECK_REST", "3")
        .env("LAMMA_CHECK_LOG", &log)
        .env("LAMMA_MPV", "ao=null")
        .status()
        .expect("Lamma starts");
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_file(&log);
    println!("{said}");
    assert!(ended.success() && said.contains("OK: left 4 rooms"), "it ended with {ended}, after:\n{said}");
}
