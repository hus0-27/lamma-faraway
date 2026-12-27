# Lamma design → the Rust player

This folder is a small crate, `lamma_design`, that holds the whole design system for the
egui player: tokens, fonts, frosted glass, characters, reactions, toasts, keys, motion. It
compiles against the same `egui 0.31` / `glow 0.16` that `eframe 0.31` uses, so nothing is
duplicated. `cargo test` checks contrast, the identity rule and every bundled picture.

See it running before touching the app:

    cd design
    cargo run --release --example gallery     # dock, chat, tray, toasts, avatars over a test film
    cargo run --release --example icons       # the icon set, big and at 20 pt

## 1. Add it

`Cargo.toml` of the app:

```toml
[dependencies]
lamma_design = { path = "design" }
```

Add `design/target/` to `.gitignore` (or make the app a workspace with `members = ["design"]`
so they share one `target/`).

## 2. Theme and fonts — `App::new`

```rust
use lamma_design as ld;

ld::theme::install(&cc.egui_ctx);   // IBM Plex + the Lamma egui style
```

Replace the colour constants at the top of `main.rs` with tokens:

| now | becomes |
|---|---|
| `BG` | `ld::tokens::color::NIGHT` |
| `PANEL`, `BAR` | glass over the film (step 4), `color::NIGHT_2` on solid screens |
| `CHIP` | `color::SMOKE` |
| `ACCENT` (#FF8A3D) | `color::AMBER` (#FFB547) |
| `DIM` | `color::TEXT_2` (labels) or `color::TEXT_3` (timestamps) |
| `GOOD`, `WARN` | `color::GOOD`, `color::WARN` |
| member colours | `identity::Badge::color()` |
| `FontId::proportional/monospace` | `theme::body/medium/semibold/mono(size)` with `tokens::text` sizes |

Monospace is for data only (time codes, ping, drift, file sizes).

Window icon, in `main()`:

```rust
viewport: egui::ViewportBuilder::default().with_icon(ld::logo::window_icon()),
```

## 3. Glass blur — `player.rs` and `video()`

`player.rs` needs one getter:

```rust
pub fn gl_texture(&self) -> glow::Texture { self.texture }
```

In `App` add `blur: Option<ld::glass::GlassBlur>`. Create it in `App::new` with
`GlassBlur::new(cc.gl.clone().unwrap())`. In `update`, where the player texture is
registered, register the blur output once (same pending pattern as the player):

```rust
if let Some(b) = &mut self.blur {
    if b.texture_id.is_none() { b.texture_id = Some(frame.register_native_glow_texture(b.output())); }
}
```

In `video()`, right after `p.render(size)`:

```rust
if let Some(b) = &mut self.blur { b.update(p.gl_texture(), size); }
let backdrop = self.blur.as_ref().map_or(ld::glass::Backdrop::None, |b| ld::glass::Backdrop::film(b, rect));
```

Any glass shape over the film then is one call:

```rust
ld::glass::paint(&painter, rect, ld::tokens::radius::XL, ld::glass::GlassKind::Control, backdrop);
```

`GlassKind::Control` for icon-only things, `GlassKind::Text` for anything with words on it.
Their tints are the contrast floor; do not lighten them. Call `b.destroy()` in `on_exit`.

## 4. The dock over the film (the canvas layout)

Today the control bar is a `TopBottomPanel` under the video. The canvas keeps the film
full-bleed and floats a glass dock over it. To get that:

1. Keep the `CentralPanel` video as it is, and stop adding the bottom panel while watching.
2. After painting the film in `video()`, lay out the dock in
   `ui.new_child(UiBuilder::new().max_rect(dock_rect))` (see `examples/gallery.rs`), with
   `widgets::play_button` and `widgets::DockButton` for every control.
3. The seek bar sits on the dock's top edge; keep egui's `Slider` (the theme styles it) or
   paint a 4 pt rail in `color::AMBER` over `color::WHITE_16`.

The chat panel works the same way: an `Area` over the film painted with `GlassKind::Text`, or,
in the "beside the film" layout, the existing `SidePanel` with `color::SMOKE` (no glass,
since there is no film behind it).

## 5. Auto-hide

```rust
// App: autohide: ld::autohide::AutoHide, motion: ld::motion::Motion
let alpha = self.autohide.update(ctx, &self.motion, ld::autohide::Keep {
    paused, pointer_over_controls, focus_in_controls, menu_open: cc_menu_open,
    tray_open: self.tray_open, typing: ctx.wants_keyboard_input(), in_lobby: self.in_lobby(),
}, pointer_over_film);
```

Pass `alpha` to `glass::paint_with_alpha` and `DockButton::alpha`. When a friend presses
something, call `self.autohide.wake()` so their face is seen.

## 6. Who pressed

```rust
// App: who: ld::who_pressed::WhoPressed
// in remote_control(), when a friend's Body arrives:
let line = self.who.record(Control::Pause, who, member_identity);
self.toasts.about(member_identity, line);
// when building the dock:
let presser = self.who.showing(Slot::PlayPause).map(|(p, a)| Presser { identity: p.identity.as_ref().unwrap(), name: &p.who, alpha: a, age_secs: p.at.elapsed().as_secs_f32() });
self.who.tick(ctx);
```

Never record your own presses.

## 7. Toasts

Replace `toasts: Vec<(String, Instant)>` with `ld::toast::Toasts`:

* `toasts.info("Subtitles added")`, `toasts.about(identity, "Rania joined")`
* `toasts.error("net", "Lost the room. Reconnecting…")` → `toasts.resolve("net")` when back.
* `toasts.error("desync", …)` stays until Sync now fixes it.

Paint once per frame, after the dock: `toasts.show(ctx, dock.center_top() - vec2(0., 12.), backdrop, &motion, &mut avatars)`.

## 8. Keys

Replace `shortcuts()` with:

```rust
for a in ld::keymap::read(ctx) { match a { Action::PlayPause => …, Action::React(i) => …, _ => {} } }
```

Show `ld::keymap::sheet_window(ctx, &mut self.show_keys)` on `?` and from Settings.

## 9. Reduced motion

`let motion = Motion::detect().with_override(settings.reduce_motion);` at startup (add a
Settings row: System / On / Off). Pass `&motion` everywhere that animates. Under reduced
motion the chat panel fades instead of morphing, reactions fade in place, toasts don't rise.

## 10. Characters, reactions, identity

* `AvatarKit` in `App`; `avatars.preload(ctx)` while the lobby shows.
* Seats, chat lines, room pill: `avatars.paint_identity(&painter, rect, &identity)`. Below
  36 pt it switches to the flat (drawn) set by itself.
* Tray: `ld::reactions::tray(ui, &mut avatars, me.character, backdrop, alpha)` → send the
  `Reaction`. Keys 1–6 / Shift 1–6 map with `reactions::reaction_for_key`.
* Over the film: `floats.push(name, character, Some(badge), reaction)` when one arrives,
  `floats.paint(&painter, lane, &mut avatars, &motion)` each frame. This replaces the emoji
  text in `video()`.
* Send a `ld::identity::Claim` in the presence message (it is `Serialize`). On every member
  change run `identity::resolve(&claims, room.one_character_per_person)` and use the result
  for everyone, yourself included. If `adjusted` is true for you, show
  `toasts.info("Owl was taken, so you're Spark")`.

## Assets

Everything is compiled into the binary with `include_bytes!`, so the installed app has no
asset folder to lose.

```
assets/fonts/      IBM Plex Sans (Regular, Medium, SemiBold) + Mono (Regular, Medium), OFL
assets/avatars/art/<character>.webp     Hussam's 3D characters, made in Blender: 20 expressions, 5×4 grid, 256 px tiles
assets/avatars/drawn/<character>.png    the flat set drawn to match: same grid, 96 px tiles, for < 36 pt
assets/avatars/badges/<colour>.png      the six colour discs
assets/logo/       mark (wool, amber, small/solid), scan-line llama; SVG + PNG
assets/icon/       lamma.icns (macOS), lamma.ico (Windows), PNGs 16–1024
```

macOS bundle (with `cargo install cargo-bundle`), in the app's `Cargo.toml`:

```toml
[package.metadata.bundle]
name = "Lamma Faraway"
identifier = "com.lamma.faraway"
icon = ["design/assets/icon/icon_32.png", "design/assets/icon/icon_128.png", "design/assets/icon/icon_256.png", "design/assets/icon/icon_512.png", "design/assets/icon/icon_1024.png"]
```

Windows: `lamma.ico` with `winresource` in `build.rs` when the Windows build starts.
