# Lamma Faraway on Android: brief for the building session

Lamma Faraway is a private watch-together player. Friends open the same film on their own
devices, sit in one room, and the app keeps play, pause, seek, chat and reactions in step.
It runs on Mac and Windows today. This brief is for adding Android so that a phone, a Mac and
a Windows PC can share one room with no friction for anyone.

The owner is Hussam. He is a designer, not an engineer: explain choices in plain words, and
show him things on a real phone as early as possible.

## The outcome

1. An installable Android app (APK, arm64 first) that joins and creates the same rooms as the
   desktop apps: same invite codes, same sync, chat, reactions, moments, crown, series and
   anime, Next episode, Skip intro, fetching the film from friends, TMDB details, library.
2. It looks and feels like Lamma: the phone screens in `design/android-guides/` are the
   target, built from `lamma_design::mobile`.
3. Mac and Windows keep working exactly as now, and their CI builds stay green.
4. Nobody in a mixed room is worse off because someone is on a phone, and the person on the
   phone is not worse off either. See "No friction".

## Read first, in this order

1. `README.md`: every feature and how it behaves.
2. `design/ANDROID.md`: the phone handoff (screens → code, gestures, platform work). Its
   pictures win over code when they disagree.
3. `design/HANDOFF.md` and `design/DESIGN.md`: the shared design system.
4. `src/net.rs` (wire messages), `src/sync.rs`, `src/fetch.rs`, `src/shows.rs`,
   `src/history.rs`, `src/settings.rs`, `src/tmdb.rs`, then `src/main.rs` (app state and
   message handling) and the `ui_*.rs` desktop screens.
5. `.github/workflows/build.yml`: how the Mac and Windows installers are built and published.

`cargo run --release --example phone` (and `-- sideways`) in `design/` shows the phone
watching screens at phone size on a desktop.

## Where things stand

- Repository: `github.com/hus0-27/lamma-faraway` (private), branch `main`. CI publishes the
  Mac .dmg and Windows installer to the release tagged `latest`.
- Hussam's project folder on his Mac holds the same files but is **not a git checkout**. Set
  it up to track `origin/main` without losing anything: `git init`, add the remote, fetch,
  compare with `git status`/`git diff` before any reset, and show Hussam any difference
  rather than discarding it. `tmdb-key.txt`, `target/`, `dist/` and the two design zips are
  local only and must stay untracked.
- Stack: Rust 2024. UI is eframe/egui 0.31 (glow). Video is libmpv through `libmpv2`'s render
  API into our own texture (`src/player.rs`). Networking is iroh 1.7 + iroh-gossip 0.103,
  messages encoded with postcard. Film details come from TMDB.
- Everything lives in one binary crate (`lamma`) plus the design crate (`design/`,
  `lamma_design`). There is no shared core library yet.

## Rules that must not be broken

**One room for everyone**
- The wire format is `net::Body`, encoded with postcard, which is positional. Never reorder
  or remove a variant, and never add a field to an existing variant or to a struct that
  travels inside one (`Presence`, `RoomSettings`, `MovieCard`, `ShowCard`, `FileInfo`,
  `Identity`, `Sticker`). New things go in as **new variants at the end** of `Body`.
- A phone must behave as a full member: it can create a room, be the host with the crown,
  steer, mark an intro, move to the next episode, pin moments, and provide the film to others.
- Add a way for apps to tell each other their version (a new last variant, for example
  `Hello { protocol, platform }`), and show a friendly line when someone in the room is on an
  older build. Today an old build silently ignores messages it does not know.

**How Lamma behaves**
- Never watch alone: opening a film opens a room and waits in the lobby; the film starts
  once a second person has joined and everyone is ready.
- No automatic speed changes and no automatic jumps while watching. One to two seconds of
  drift is tolerated and shown. The Sync button pauses whoever is ahead until the others
  arrive. Play, pause and seek act for the whole room.
- Chat lines over the film appear top right. Your own messages show your name. Controls fade
  after a few seconds without input. The room's creator wears the crown, also after a rejoin.

**Privacy and safety**
- Never read, print, log or commit the TMDB key. It lives in `tmdb-key.txt` (ignored) and in
  the GitHub secret `TMDB_KEY`; `build.rs` embeds it scrambled. Error messages must never
  show the request URL, because the key is in it.
- Watch history, saved chat, moments and the library are local to the device and never sent.
- Each profile's `network-key` file stays on the device.
- Only members of the room may fetch the film; `fetch::FileServer` rechecks on every piece.
- Signing keys for the APK are generated on Hussam's machine and never committed.

**Working rules**
- Commit as `Hussam <hus0-27@users.noreply.github.com>`. Push only to this repository.
- Desktop behaviour and looks must not change unless Hussam asks. Run `cargo test` and build
  the desktop app before every push; `LAMMA_NO_RELAY=1` keeps tests off the internet.
- Ask before installing large tools (Android Studio, SDK, NDK, emulator images) and before
  anything that cannot be undone.

## Suggested order of work

Check each platform claim against current documentation before building on it. Stop and tell
Hussam if a step turns out not to be possible as described.

1. **Prove the risky parts on a real phone first**, as three small throwaway apps or one
   spike: (a) an eframe/egui window on Android with the design crate's fonts and a text box
   that brings up the soft keyboard and receives typed text, including Arabic; (b) libmpv
   on Android playing a local MKV into a GLES texture through the render API, with hardware
   decoding; (c) iroh joining a room created by the Mac app and exchanging presence. Report
   what worked. If egui text input cannot be made good, propose the alternative (for example
   a native text field laid over the egui surface for chat, name and code entry) before
   going further.
2. **Split out a shared core** so desktop and phone run the same logic: move networking,
   sync, fetch, history, shows, settings, TMDB, media and subtitles handling, and the app
   state machine that is not drawing code, into a library crate used by both. Keep the
   desktop screens as they are. Desktop must behave identically afterwards.
3. **The phone app shell**: Gradle project, Activity, JNI bridge, permissions, icon
   (`design/assets/icon`, `mark.svg` for the adaptive icon), safe areas, rotation, back
   gesture through `mobile::back::BackStack`, keep-screen-on while watching.
4. **Screens**, one at a time against `design/android-guides/screen-*.png`: Home, Join,
   Lobby, Watching upright, Watching sideways with gestures, Reacting, Library and a show,
   History, You, Settings.
5. **Phone-only platform work**: opening films and season folders, picture-in-picture and
   the media notification, background behaviour, sharing an invite.
6. **CI**: an Android job that builds a signed APK with the `TMDB_KEY` secret and uploads it
   to the `latest` release beside the Mac and Windows installers.
7. **Mixed-room testing** (below), then update `README.md`.

## No friction: what a phone needs that a desktop does not

These are the places a phone can spoil the evening for itself or for the room. Each needs a
deliberate answer, not a default.

- **Opening the film.** Android gives `content://` addresses, not paths. Open through the
  Storage Access Framework and hand mpv a file descriptor. The fingerprint, the fetch code
  and `shows::next_after` all assume real paths today, so give them a small file-access
  layer that works for both. Ask once for the season folder so Next episode and the
  library's Play buttons can find sibling files, and keep that permission across restarts
  so Resume works from history.
- **Leaving the app.** A phone is locked, rotated, interrupted and switched away from. The
  room must survive: keep the connection alive while a room is open (foreground service with
  the media notification), keep playing in picture-in-picture, and re-send presence on
  return. If Android stopped the film while away, the phone is behind when it comes back:
  the phone should offer to catch itself up to the room without pausing anyone else.
  **Confirm with Hussam** whether that catch-up is automatic or a button, because the desktop
  rule is "no automatic jumps".
- **Interruptions.** A phone call, an alarm or unplugged headphones must never pause the
  film for the whole room. Handle audio focus locally (mute or duck this phone), and let the
  person rejoin the moment with Sync. **Confirm with Hussam.**
- **Changing network.** Moving between Wi-Fi and mobile data changes the phone's address.
  Make sure the room reconnects by itself and says so quietly; test it.
- **Mobile data and storage.** Fetching a film is many gigabytes. Before fetching, show the
  size and free space, warn on a metered connection, keep the phone awake while fetching,
  and resume after an interruption (the fetch code already keeps a progress marker). Let the
  person choose where films are saved. When the phone is the one providing the film, do not
  upload over mobile data unless they agree.
- **Weak phones, heavy films.** Use hardware decoding with a software fallback. A 4K or
  10-bit file may not play smoothly on every phone: detect dropped frames and say so plainly
  ("this phone is struggling with this file") rather than letting it show up as drift that
  makes the room press Sync all night.
- **Subtitles.** Shared subtitles must render on the phone, including Arabic: mpv on Android
  needs a font it can find, so bundle one and point mpv at it.
- **Typing.** Chat, name and invite code need a keyboard that works properly, with paste.
  The message box must stay visible above the keyboard.
- **Invites.** Share the invite through Android's share sheet, offer Paste on the Join
  screen, and accept a pasted code with spaces or line breaks around it.
- **Small screen, same information.** Who is in the room, who is ready, drift, connection
  quality, who pressed play or pause: all of it is on the desktop and must be reachable on
  the phone, as the guides show.
- **Touch, not hover.** Desktop hover effects have no meaning here. Use the press and
  gesture behaviour in `mobile::gestures` and `mobile::widgets`.
- **Battery.** Do not repaint when nothing changes, and drop the blur quality if it costs
  frames.

## Mixed-room test list

Run each with the phone as host and as guest, against the Mac app (and Windows if a friend
can help). Say clearly which ones were not run and why.

- Create on phone, join from Mac; create on Mac, join from phone. Crown on the right person.
- Ready, countdown, start together. Play, pause, seek from each side. Drift shown; Sync works.
- Chat both ways (English and Arabic), reactions, pinned moments on the bar.
- A series: episode details, Mark intro on one device, Skip intro on the other, Next
  episode from each side, and the case where one device lacks the next file.
- Fetch the film Mac → phone and phone → Mac, including pausing and resuming the fetch.
- Shared subtitle file shows on both.
- Phone: rotate while playing, lock and unlock, switch to another app, picture-in-picture,
  a phone call, Wi-Fi to mobile data and back, leave and Rejoin.
- Library and history on the phone after all of that; nothing private left the device.

## Useful switches (desktop, for testing)

`LAMMA_NO_RELAY=1` (local network only), `LAMMA_DATA=<folder>` (separate profile),
`LAMMA_DEBUG=1`, `LAMMA_TMDB_API` / `LAMMA_TMDB_IMG` (point at a stand-in TMDB),
`LAMMA_MPV=key=value,...`, `LAMMA_WINDOW=1280x800`, `LAMMA_FETCH_FOLDER`,
`LAMMA_GET_FILMS=1` (opens getting films from friends and Tonight, locked since 0.4.2).
Command line: `lamma [--profile NAME] [--name NAME] [--create | --join CODE] [FILE]`.
Two windows on one computer can share a room; the second one gets a temporary identity.
