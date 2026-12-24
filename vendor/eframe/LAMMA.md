# eframe 0.31.1, with two Windows fixes

This is the window library Lamma is built on, copied from crates.io (eframe 0.31.1, MIT or
Apache-2.0, by Emil Ernerfeldt and contributors) and changed in two places. Each change is
marked `LAMMA` in the code.

1. **A refused frame no longer ends the app** (`src/native/glow_integration.rs`,
   `src/missed_frames.rs`). When the graphics driver refused to show one single frame, eframe
   closed the window and quit without a word. Drivers do that now and then on Windows, mostly
   when the window changes size or leaves full screen. Now it is counted and drawn again; only
   120 refusals in a row are taken as a lost window. Two panics on the same path are errors now.
2. **The drawing context is not let go twice per frame** (same file, `change_gl_context`). On
   Windows only, eframe let go of the context and took it again twice for every frame, which
   makes the driver finish everything first. With a single window that is not needed. The same
   fix went into eframe itself in October 2026: https://github.com/emilk/egui/issues/4173

When Lamma moves to an eframe that has both, delete this folder and the `[patch.crates-io]`
lines in `Cargo.toml`.
