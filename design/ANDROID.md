# Lamma on Android — handoff for the build

The phone app is the same Lamma: same rooms, same sync, same characters, same tokens. People
on Android, Mac and Windows sit in one room together. This crate (`lamma_design`) is shared
by all three; the phone adds one module, `lamma_design::mobile`.

Look first:

* `android-guides/board-*.png` — the four Android boards from the design canvas.
* `android-guides/screen-*.png` — each phone screen on its own, at 2×.
* `cargo run --release --example phone` and `… -- sideways` — the watching screens built
  from this crate's code, at phone size, over a test film.

The canvas pictures are the target. Where the code and a picture disagree, the picture wins;
tell the designer if a picture can't be built.

## Screens → pieces

| Screen (guide) | Built from |
|---|---|
| Home (`screen-1a`) | `mobile::widgets::button` (Start a room: `Kind::Primary`; Join with a code: `Secondary`), `mobile::widgets::faces`, `mobile::navbar` |
| Library (`screen-1b`) | `mobile::widgets::filter_chips` — **nothing selected by default, everything shows together**; tapping a kind filters, tapping it again clears. Every card looks the same whatever its kind. |
| A show (`screen-1c`) | episode rows; season chips are `filter_chips` with one always selected |
| Join (`screen-1d`) | `mobile::sheet::Sheet`, code field in `theme::mono_medium`, `button(Kind::Primary)` |
| Lobby (`screen-2a`) | `mobile::widgets::seat` (crown for the creator), `button(Kind::Primary)` "I'm ready". Watching starts only with two or more people in the room: no watching alone. |
| Watching upright (`screen-2b`) | `mobile::layout::upright` gives every rect; `glass::paint` over the film; `button(Kind::Sync)` |
| Reacting (`screen-2c`) | tray rect from `upright().tray`; faces from `AvatarKit`; who-pressed face on the play button (`who_pressed`) |
| Leaving the app (`screen-2d`) | Android picture-in-picture + media notification (see Platform) |
| Sideways (`screen-3a`, `3b`) | `mobile::layout::sideways`; `mobile::gestures`; `mobile::widgets::seek_ripple`; next-episode card at `sideways().next_card` |
| You (`screen-4a`) | identity picker in a full screen; taken characters dimmed with the owner's name (`identity::taken_by_others`) |
| Settings (`screen-4b`) | `mobile::widgets::row`, `segmented`, `switch` |
| History (`screen-4c`) | grouped by show and season; `faces`; "Resume together" |

## Rules the pictures assume

* Every tap target ≥ 48 pt (`mobile::tokens::TOUCH`); play 60 upright, 54 sideways.
* Body text 16, never under 12. IBM Plex Mono only for codes, ping, drift, times.
* Glass only over the film. Elsewhere Night / Night 2 / Smoke.
* Accent jobs as on desktop: amber plays, teal syncs, rose reacts.
* The room's creator wears the crown (`mobile::widgets::paint_crown`) on every avatar of
  theirs (seats, room strip, room pill, chat). Store the creator's member id in the room
  state so the crown stays with them after they leave and rejoin.
* Floating reactions over the film are the face alone, no colour disc (pass `None` as the
  badge to `Floating::push`), random lanes, long enough to spam.
* Your own chat lines show your name, in amber.
* Upright: film on top at full width (16:9), room strip with Sync under it, chat, message
  box at the bottom. Sideways: film full screen, controls 44 pt from the long edges.
* Controls hide after 2.5 s (`autohide`), never while paused, while the tray or chat is
  open, or while typing.
* The Android back gesture closes the top thing first: `mobile::back::BackStack`. With
  nothing open in a room it asks before leaving.

## Gestures (sideways and over the upright film)

`mobile::gestures::GestureReader::read(ctx, film_rect, ui.ctx().is_using_pointer())` each frame:

| Gesture | Do |
|---|---|
| `Tap` | show/hide controls |
| `SeekStep { total }` | draw `seek_ripple` with the running total |
| `SeekCommit { by }` | seek the room once by `by` seconds |
| `HoldStart` / `HoldMove` / `HoldEnd` | open the tray at the finger, highlight, send on release |
| `SwipeUp` | open chat; `SwipeRight` on the chat closes it |
| `Pinch { fill }` | mpv `panscan` 1.0 (fill) / 0.0 (fit) |

The recogniser is pure and tested (`cargo test`); tune thresholds in `mobile::tokens::gesture`.

## Platform work (Android side)

These are the parts the crate can't do alone. Check each against current docs before
building on it.

* **App shell.** eframe can target Android through `android-activity`
  (eframe features `android-native-activity` or `android-game-activity`), built with
  `cargo-ndk` + a small Gradle project, or `xbuild`. Targets: `arm64-v8a` first.
* **Video.** libmpv built for Android (the mpv-android project publishes build scripts),
  with the OpenGL ES render API, rendering into a texture exactly as `player.rs` does now.
  `GlassBlur` already handles GLES 3 (`#version 300 es`); there is no sRGB framebuffer
  there, so the blur is done in gamma space, which looks the same at this blur size.
* **Opening films.** Android hands out `content://` URIs (Storage Access Framework,
  `ACTION_OPEN_DOCUMENT` / `ACTION_OPEN_DOCUMENT_TREE` for a season folder). Open them with
  `ContentResolver.openFileDescriptor` and give mpv `fd://<n>`. Fingerprinting reads the
  same descriptor.
* **Safe areas.** Read `WindowInsets` (`systemBars() | displayCutout()`), convert with
  `Insets::from_pixels`, pass to `layout::upright/sideways`. Until then the defaults are safe.
* **Back.** Forward the back key / predictive back callback to `BackStack::back`.
* **Small window + notification (`screen-2d`).** Picture-in-picture and a media session need
  a few lines of Kotlin/Java in the Activity (`supportsPictureInPicture`,
  `enterPictureInPictureMode`, a `MediaSession` whose play/pause/±10/sync buttons call into
  Rust over JNI and act for the whole room, exactly like the dock).
* **Screen on.** `FLAG_KEEP_SCREEN_ON` while watching.
* **Keyboard.** Show the soft keyboard when the message box takes focus; Enter sends.
* **Rotation.** Free rotation; `layout::Orientation::of(screen)` picks the layout each frame.
* **Rooms.** iroh and the gossip protocol are unchanged, so an Android phone joins a room
  made on a Mac and the other way round. Phones may sleep: re-send presence on resume.

## Assets

Same as desktop (all compiled in): fonts, 20 characters × 20 expressions (art + drawn),
badges, logo. App icon for Android: use `assets/icon/icon_512.png` (Play Store) and the
`mark.svg` on Night for the adaptive icon foreground/background.
