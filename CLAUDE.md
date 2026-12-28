# Lamma Faraway

An app to watch films together from far away: friends open the same film on their own computers or phones, sit in one room, and play, pause, chat and
reactions stay in step. Rooms connect friends directly; there is no server of ours. Private, for Hussam and his friends. He is a designer, not an engineer:
explain choices in plain words. Every feature is described in `README.md`; what is left is in `TODO.md`; ready prompts are in `docs/NEXT-FIVE.md`.

## Crates and folders

| Place | What it is |
|---|---|
| `src/` | The Mac and Windows app (crate `lamma`): window and screens, `ui_*.rs`. Rust 2024, egui/eframe 0.31 |
| `core/` | Everything with nothing drawn (crate `lamma_core`): rooms `net.rs`, session, sync, fetch, history, shows, lists, skips, friends, TMDB, the mpv player |
| `design/` | The design system (crate `lamma_design`), its own workspace. Rules in `DESIGN.md`, phone in `ANDROID.md`, pictures in `android-guides/` |
| `site/` | The website: Next.js, GSAP, Lenis, on Vercel. Pictures in `site/public/` |
| `server/relay/` | Script and guide for a relay of our own, for friends who cannot connect directly |
| `packaging/`, `scripts/` | Windows installer script, the read-me files, the Mac app script |
| `android/` | The phone app: its `README.md` and `TODO.md` are the guide. GitHub does not build it: `./build.sh release` on his Mac, then `scripts/publish-release.sh` with the APK, then `scripts/seal-release.sh` |

## Branches

| Branch | For | State on 26 Dec 2026 |
|---|---|---|
| `main` | What friends and visitors get. A push deploys the website; a push that touches the app builds it, and publishes it **only when `version` in `Cargo.toml` went up** (its lines in `NEWS.md` are what friends read) | 0.2.0: updates itself, Windows fixes, the December website, the Android app |
| `android` | The phone app, and small changes to `core/` and `design/` | Merged into `main` on 26 Dec 2026. Library is not built yet |
| `hardening-0.3.1` | The fixes from the security review of 0.3.0 (27 Dec 2026): sealed releases, signed room messages, limits on what a room and a friend can send. Nearly all in `core/`, so in all three apps | Merged into `main` on 27 Dec 2026 at his word, and the version raised to 0.3.1 the same day, which publishes the Mac and Windows apps. His two keys are in `core/release-keys.txt`. A 0.3.1 Lamma takes a later version only once he has published the APK and sealed the release on his Mac (check whether he has) |
| `installers`, `new-characters`, `website-pictures`, `fetch-while-away` | Installer windows and paintings; Hussam's own 20 characters; the website's paintings; Tonight (a film set from a watch list and fetched while away) and the speed beside the finishing time | All merged for 0.4.0 on 27 Dec 2026, at his word |
| `release-0.4.2` | 0.4.1 with `fix/watch-lists`, and getting films from friends locked in both apps (one switch: `core/src/lock.rs`) | Merged into `main` on 28 Dec 2026 at his word, which publishes the Mac and Windows apps. The APK and the seal are his (check whether he has) |

So work on a branch, and ask him before anything goes to `main`. Starting "Build apps" by hand on a branch makes a test build and never touches the release.

## Build and test

| Where | Commands |
|---|---|
| Mac | `brew install mpv rust`, then `cargo run --release`. App and .dmg: `bash scripts/make-mac-app.sh --local` (this Mac only) or without `--local` to share (needs `dylibbundler`) |
| Windows | GitHub builds it (`.github/workflows/build.yml`). By hand it needs `MPV_DIR` with `mpv.lib`, made as in that file |
| Linux (cloud) | `apt-get update && apt-get install libmpv-dev`, then `LAMMA_NO_RELAY=1 cargo test -p lamma_core`: 128 pass (27 Dec, on `hardening-0.3.1`; 38 on 0.3.0). Enough to check `core/`; the window is not tested there |
| Design system | `cd design && cargo test` (33 pass). To look at it: `cargo run --release --example gallery`, or `--example phone -- sideways` |
| Website | `cd site && npm ci && npm test && npm run build` (8 small checks pass, nothing to install for them). To look: `npm run dev` |
| Android (his Mac) | `cd android && ./build.sh`; tests `cd android/rust && cargo test` |

All tests: `LAMMA_NO_RELAY=1 cargo test --release` (keeps them off the internet). The screens in `src/` have no tests: look at them. Two windows on one
computer make a room: see "Run on macOS" in `README.md`. Test switches (`LAMMA_DATA`, `LAMMA_WINDOW` and others): end of `ANDROID_BRIEF.md`.

## Rules that must not be broken

**One room for everyone.** The messages are `Body` in `core/src/net.rs`, sent by position. Never reorder or remove a variant, never add a field to one or to a
struct inside one (`Identity`, `FileInfo`, `RoomSettings`, `MovieCard`, `ShowCard`, `Sticker`). New things are new variants at the end; an older app ignores what it does not know.
After each message comes its sender's signature (`core/src/signed.rs`): the stay, the number, then the signature last. An app from before 0.3.1 sends none and
reads none, and must keep its seat. Never change what is signed or its order; a later version may only add bytes between the number and the signature.

**How Lamma behaves**
- Never watch alone: opening a film opens a room and waits in the lobby until a second person is there and everyone is ready.
- Nothing speeds up, slows down or jumps by itself. Drift is shown; Sync pauses whoever is ahead. Play, pause and seek act for the whole room.
- Chat lines over the film sit top right; your own lines show your name; controls fade after 2.5 s; the room's creator keeps the crown.
- Desktop behaviour and looks do not change unless Hussam asks. On the phone, the pictures in `design/android-guides/` win over code.
- Colours, glass, type and motion follow `design/DESIGN.md`, "Never" list included.

**Privacy and keys**
- Never read, print, log or commit the TMDB key (`tmdb-key.txt`, or the GitHub secret `TMDB_KEY`). Errors never show the request address: the key is in it.
- History, saved chat, moments, library and `network-key` stay on the device. Only people in the room can fetch the film, and for an evening set from a watch list (Tonight) the people of that evening who have not said no, once its giver said yes.
- The player plays only the film it is given: never loosen `only_the_film` in `core/src/player.rs` (it is set last, so `LAMMA_MPV` cannot undo it), and keep
  `player::tests::a_film_that_is_a_list_opens_nothing_else` passing. A "film" that is text is refused before the player sees it (`media::can_be_a_film`).
- Android signing keys are made on his machine and never committed.
- A release reaches friends' apps only once he has sealed it on his Mac (`scripts/seal-release.sh`; README, "The seal"). The two release keys are made on his
  machine and never committed: only their public halves are in `core/release-keys.txt`. Never weaken or skip the seal's check in `core/src/updates.rs`.

**Working**
- Commit as `Hussam <hus0-27@users.noreply.github.com>`. Push only to this repository.
- Before a push that touches the app: run the tests and build the desktop app. A change in `core/` or `design/` reaches both apps: say so.
- In `.github/workflows/build.yml` every helper is named by its exact commit and libmpv for Windows by one build and its SHA-256 (`scripts/pin-libmpv.sh`
  moves it); only the job `publish` may write, and nothing starts it but a push to main or his own hand. `tests/build_file.rs` checks this: keep it passing.
- The phone's player is not built here: `android/build.sh` copies the published libmpv 1.1.0 package's libraries only after `android/check-player.sh`
  found each one in `android/player-libs.sha256`. Never skip that check; `tests/phone_player.rs` keeps it in place.
- Ask before installing large tools and before anything that cannot be undone.

## By hand, only Hussam

- Trying it: two real computers over the internet, the Mac download on macOS 15 or newer, the phone list in `android/TODO.md`.
- Relay: an Oracle account, `server/relay/setup.sh`, then the GitHub variable `LAMMA_RELAY_URL`. Check whether it is set; it cannot be seen from the code.
- The Android release key: made on 26 Dec 2026, outside the project, with two backups (`android/README.md`, "The key").

## Older text to read with care

`ANDROID_BRIEF.md` was written before the split: its `src/net.rs`, `src/sync.rs` and similar are now under `core/src/`. `README.md` still says "Not yet: Windows
build, a friends list"; both exist. The Mac's lowest version is 15 (the GitHub build); a build on your own Mac allows older ones.
