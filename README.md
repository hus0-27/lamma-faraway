# Lamma Faraway

Watch movies together from far away. Native Rust app with mpv's playback
engine built in, and rooms that connect friends directly (no server of ours).

## What works now

The look and behaviour follow the design system in `design/` (see
`design/DESIGN.md` for the rules and `design/HANDOFF.md` for how each piece
plugs in).

- Home: start a room (drop a film or browse), join a room with a code, and
  the private watch history with Resume. Your name and character open the
  identity page.
- Identity: a character, a colour and a profile face. In a room nobody
  shares a character (the room setting "One character per person"); the
  earliest pick keeps it and a later one is moved to the nearest free
  character, the same way on every computer.
- Lobby: a large poster, title and facts about the file, your copy of the
  film, the room's settings, a seat for each person, and the ready button.
  Behind it hangs a painted curtain; when the film's own still arrives from
  TMDB it opens onto it. The chat opens here too, before the film.
  Friends slide into their seats as they arrive; copying the invite shows a
  green "Copied".
  Everyone ready starts a countdown (3 s, 5 s or off) and the film starts
  on every screen together. Someone who arrives later presses "Join the
  film".
- Player: the film fills the window. A glass room pill (the title opens
  the room menu, including Back to the lobby; each face shows whose it is;
  ping, drift, then Sync) and a glass dock (seek rail, play, 10 s steps,
  sound, volume, subtitles and sound tracks, reactions, a chat box, chat,
  full screen) float over it and fade after 2.5 s without moving the mouse.
  Friends ride the seek rail where they are in the film. The film keeps one
  picture size while the chat slides in, so it does not stutter.
- Sync: nothing speeds up, slows down or jumps on its own. The pill shows
  the drift; outside the allowed drift a note stays on screen until Sync
  fixes it. Sync pauses whoever is ahead until the others catch up.
- Who pressed: when a friend plays, pauses, seeks or syncs, their face
  sits on that button for 3 s and a note says what happened.
- Chat: the panel sits beside the film (the film makes room) or floats
  over it as glass; the button in its header switches. Lines show each
  sender's name, yours included. The dock is placed in the
  window, so opening the chat never moves the controls. While the panel is
  closed, new lines show at the top right of the film for a few seconds; a
  line sent while it was open never pops up later. Chat belongs to a film
  and a room, and is saved with the film only when the room turns that on.
- Emoji in chat: six quick emoji above the message box type into the
  message, and the plus opens all of them (Mine, Recent, Faces, Hearts,
  Hands, Film). Real emoji are drawn with the Noto Emoji 3D pictures, so
  they look the same for everyone; "Mine" are your character's twelve
  reactions, shown to everyone as your character. A line of one to three
  emoji is shown large.
- Reactions: twelve in a tray (R, keys 1 to 6 and Shift 1 to 6), rising
  over the film for everyone at random spots. Settings chooses whether the
  quick emoji and reactions are your character or Noto emoji.
- Moments: hold a reaction in the tray for a moment to pin it to that
  second of the film. Everyone in the room keeps it with the film, and next
  time it sits on the seek bar: hover to see who pinned it, click to jump
  there. History counts them; removing a film from history removes them.
- Keys while watching: Enter starts writing in the dock's chat box (Enter on
  an empty box leaves it); Esc leaves the box and clears the screen until
  the mouse moves.
- Resume together: "With friends" on a film in History opens it at your
  spot and starts a room; friends who join start there with you.
- Rejoin: Home keeps your last room. Each profile keeps a lasting network
  key (`network-key` in its data folder), so friends are found again by it;
  whoever comes back first waits for the rest.
- Whose words: everything an app says in a room is signed with that person's own
  network key, so a chat line, a play, pause or seek from a friend really is theirs.
  A friend whose Lamma is from before this (0.3.0 or older) still sits in the room,
  with one notice ("Ben is on an older Lamma"): what they send carries no signature
  until they update. Once a friend's Lamma has signed, nothing unsigned is taken as
  theirs again.
- Whose room: a room is named after whoever opened it (worked out from their network
  key and a number drawn for that room), so every app in it can check who wears the
  crown, and saying "the host is me" takes nothing. In a room opened by a Lamma from
  before this (0.3.0 or older) nothing proves it: there the first word about the
  host stays. The room's settings can always be changed again, and keep to the
  numbers the screens offer.
- How many: a room holds 32 others. After the first 32, new people are let in
  one every two seconds, so one program cannot come in as a crowd. Friends always
  find a place: a friend who arrives at a full room takes the place of the
  stranger who came last. Whoever has no place is not heard, not answered and not
  handed the film. Newcomers who arrive together are told about the room
  together, and one evening adds at most 32 new people to your friends (the list
  holds 500).
- How much: each person in a room is heard for so much of each kind at once, and
  a little more every second: sixty lines of chat in a row, then one every two
  seconds, and the same idea for film details, shared files and the room's
  settings. It is far more than anyone does by hand and far less than a program
  needs to keep everyone's app busy. Play, pause, seek and Sync are never held
  back. A film keeps at most 5,000 lines of saved chat, 500 moments and 64 last
  places; when chat or moments are full, what is there stays and nothing is
  added. A friend's Lamma is answered twelve knocks in a row, then one every
  three seconds.
- Shared files: one person shares three subtitle or skip files in a row, then
  one every ten seconds, so nobody's program can swap the room's subtitles over
  and over. The sixteen newest shared subtitle files are kept in the computer's
  temporary folder; older ones are cleared away when a new one arrives.
- Watch lists: a friend's copy of a list is cut to size before it is taken in
  (names, ids, up to 400 films and 24 people, votes only by the list's own
  people), and no date in it counts as later than now, so nothing is settled
  for good. On your own computer nobody else votes for you, says which films
  you have or makes you leave a list; and what a friend says about themselves,
  straight from their own Lamma, is what counts for them. One friend shares at
  most 12 lists with you. A film's "where it came from" opens only when it is a
  real web address. A link you paste or share to find a film is read only from
  a real website, over https: one that names a device at home or this
  computer is not visited. When a list has grown too large for one knock, the
  smaller lists go and friends still find each other.
- Subtitles: add a subtitle file and everyone in the room gets it; each
  person picks their own track and sound track. A shared file has to read as
  subtitles (.srt, .vtt, .ass, .ssa, .sub): another kind of file that only has
  a subtitle's name is neither sent nor kept.
- The player plays the one film it is given and nothing else. It follows
  nothing written inside a file (a list of other files or web addresses, parts
  kept in other files), opens no network connection because a file says so,
  and runs no helper programs or scripts. A "film" that is text is not opened
  at all, from disk, from the phone's picker or from a friend, where the first
  piece that arrives is looked at before anything is kept or played. One cost:
  a film split into linked files ("ordered chapters") plays only its main file.
- **Locked for now ("Coming soon"), with Tonight below: see "Getting films from friends is
  locked".** Fetch the film from friends: someone in the lobby without the file sees
  "Fetch from <names>". The file comes straight from the friends who have
  it whole, in the original quality, into `Movies/Lamma`. Once the
  beginning has arrived you can be ready and watch while the rest comes
  in; seeking ahead makes that part arrive first; an interrupted fetch
  carries on. What arrives is always saved with a video's ending (a name
  that ends any other way gets `.mkv` after it). A file that is already in
  the folder under that name is never written to: the new film is saved
  beside it as `Name (2).mkv`, and if the very same film is already there,
  whole, it is used as it is. A size no film has (nothing at all, or more
  than 256 GB) is refused, and a full disk stops the fetch with a message;
  what has arrived stays, and Fetch goes on from there later. Only people you can see in your room can fetch (holding the
  invite is not enough: they have to take a seat like everyone else), only
  the film you have open, at most three times over for one person, and
  Settings has a switch for it.
- Film details and poster from TMDB when `tmdb-key.txt` is present;
  otherwise the title comes from the file name.
- Settings: Watching together, Chat & reactions, Playback, Sharing the
  film, Look & feel (reduce motion), Profile & history. Room settings are
  shared and the newest change wins.
- Keys: Space, arrows, M, S, C, R, 1 to 6, F, I, Esc, and ? for the list.

The Android app is in `android/`: its own `README.md` says how it is built, signed and updated.

Not yet: short invite codes.

Film details come from TMDB. This product uses the TMDB API but is not
endorsed or certified by TMDB. Fonts: IBM Plex, SIL Open Font License.
Emoji: Noto Emoji 3D by Google (see `assets/emoji/NOTICE.txt`).

### Always together

Lamma never plays a film alone. Opening a film (from Home, the library, a drop, or the command
line) opens a room and waits in the lobby; the film starts once a friend has joined and everyone
is ready.

### Getting films from friends is locked

Since 0.4.2 no film goes from friend to friend: everyone opens their own copy. Fetch, "Friends can get the
film from me" and Tonight stay where they are, dimmed, with a lock and "Coming soon"; pressing one says so.

- One switch, `OPEN` in `core/src/lock.rs`, for the computer and the phone. Set it to `true` to open all of it.
- To try it on one computer before that: `LAMMA_GET_FILMS=1 cargo run --release`. Both sides need it: a locked
  Lamma gives nothing. In a second window of the same Mac, start that one with it too.
- Locked means that nothing is given, asked for or carried on with, whatever an older Lamma asks: it gets its
  answer at once. An evening that was already set is called off, or answered "not tonight".
- Films fetched before stay in the library and play. Subtitles and updates of Lamma are not part of it.
- The website says "coming soon" in `site/components/landing/Send.tsx`, `site/app/party/Guide.tsx` and
  `site/app/join/[code]/page.tsx`: change those when it opens.

### Tonight

Locked for now, see above. This is how it works when it is open.

Once everyone on a watch list has said "I'm in", the film gets a **Tonight** button. It asks the others, with an
hour if you want one, and whoever needs a copy presses **Get it** once and can leave Lamma: it comes from everyone
in the evening who has it, a window can be minimised and a phone can be put away.

- Home shows who has how much and about when it will be there. With an hour, Lamma warns early if a copy
  will be late, and calls everyone in at that hour with the normal invitation. Nobody is pulled in and
  nothing plays by itself. "Another evening" keeps the copies coming without an hour.
- Only the people of that evening who said yes can get the film, and "Stop giving it" ends that for yours. A
  computer that gets or gives one stays awake meanwhile, with a switch on the card to turn that off.
- Two homes that cannot connect directly go through the relay, at about 100 KB/s in our tests: 2 GB takes over five
  hours. Lamma says so when you are asked.
- Everyone needs a Lamma that knows about it: a friend on 0.3.0 or older never sees the question.
- The evening is `core/src/tonight.rs`, with every text in `words`; what happens to it is
  `core/src/session/evenings.rs`.

### Series and anime

- A file named like `Show S01E03`, `Show 1x03` or `[Group] Show - 03` is an episode. Lamma looks the
  show up on TMDB and shows the season, episode and episode name. A Japanese animated series is
  an anime; an anime film is a film.
- Home has one switch, **Library** or **Watch lists**: what you watched (only on this computer),
  or what you and your friends want to watch. The number on it counts films waiting for your vote.
- On a watch list the last word counts, whoever said it: "Watched", then "Not watched", and a film that
  was removed can be added back. It comes back as new, so everyone says "I'm in" again.
- A click beside the chat, the reactions, the emoji or the shortcuts closes them, one at a time.
  The film and its controls carry on.
- **Library** on Home shows films, series and anime together, newest first; press Films, Series
  or Anime to show only that kind, and press it again to show everything. A show is one card that opens
  into its seasons and episodes, with what you watched, where you stopped, and Play for episodes
  whose files sit beside the ones you watched.
- **Next episode** appears at the top of the film in the last moments of an episode, when the
  next file is in the same folder. In a room it opens the next episode for everyone, paused at
  the start. A friend who does not have the file is taken to the lobby to open their
  copy (or to fetch it, once that is open again).
- **Skip intro**: beside play, press **Mark intro** when the opening starts and again when it
  ends (once per show; the room shares it). Every later episode shows **Skip intro** until it is
  used. An opening at the very start is skipped to its end; one that comes after a scene is
  skipped by its length from where you press. "Mark the intro again" is in the title menu.

## Run on macOS

    brew install mpv rust
    cargo run --release

Options: `--profile NAME`, `--name NAME`, `--create`, `--join CODE`,
`--sub SUBTITLE_FILE`, and a video file path.

A profile keeps its own name, history and saved chat. Use one for the second
window when trying a room on a single computer, so the two windows behave
like two people.

What Lamma saves (settings, history, friends, saved chat, moments, last
places, watch lists) is written whole or not at all. A saved file that can't
be read is never written over: it is set aside beside itself with `.damaged`
after its name, and a fresh one is started. Erasing history, a film or a
friend erases those set-aside copies too.

To try a room alone, open two windows:

    cargo run --release -- --name Hussam
    ./target/release/lamma --profile karim --name Karim      (in a second Terminal tab)

Press ? in the app for the keyboard shortcuts.

### When something goes wrong

- **Ctrl+Shift+D** (Cmd+Shift+D on a Mac) shows a panel with numbers: the graphics card, the
  screen's rate, who decodes the film, dropped and late frames, drift, memory. Hidden by default.
- **`lamma-log.txt`** in Lamma's data folder (Windows: `%APPDATA%\Lamma Faraway`; Mac:
  `~/Library/Application Support/Lamma Faraway`) lists the steps, and where a crash happened.
  No film, name, message or invite code is in it, and nothing sends it anywhere.
- `docs/WINDOWS-TEST.md` is a ten-step test to send to a friend on Windows.

To see the design system by itself:

    cd design && cargo run --release --example gallery

## Installable apps

macOS, on your own Mac (an app with its icon, plus a .dmg):

    bash scripts/make-mac-app.sh --local     (uses Homebrew's mpv; this Mac only)
    bash scripts/make-mac-app.sh             (packs mpv inside, to share; needs `brew install dylibbundler`)

Windows and macOS installers are built by GitHub (`.github/workflows/build.yml`)
on every push to main that touches the app. **A new version reaches friends only when its number
goes up**: raise `version` in `Cargo.toml`, write its lines at the top of `NEWS.md`, and push to
main. The installers then go to the repository's Releases page, once both are built. With the
same number, the build only checks that everything works.

What the build takes from other people is fixed, so it cannot change under it: each helper in the
build file is named by its exact commit, and libmpv for Windows is one named build whose SHA-256
is checked before it is used. The people who make those libmpv builds take old ones away after
some weeks; when the build says it can no longer fetch it, `bash scripts/pin-libmpv.sh` names
the newest one (it rewrites three lines in the build file: try a test build, then commit). Only
the build's last job, `publish`, may write to the repository, and it runs nothing but
`scripts/publish-release.sh`. `tests/build_file.rs` keeps all of this so.

### Lamma updates itself

A few seconds after opening, and every six hours, Lamma asks the website (`/api/release`) for the
newest version. If there is one, a card in the library shows what is new (from `NEWS.md`), with
"Update" and "Later"; it is also in Settings → Updates, where the asking can be switched off.
"Update" fetches the installer from the website and keeps it only if it is exactly a file of a
sealed release. "Restart now" closes Lamma, changes it over and opens it again. Nothing of this
shows in a room. The code is `core/src/updates.rs` and `src/ui_updates.rs`; `scripts/pretend-site.py`
stands in for the website in tests.

**The seal.** A release counts only once Hussam has sealed it. On his Mac,
`bash scripts/seal-release.sh` lists the release's files with their sizes and SHA-256, asks, signs
that list with a key that is on no server, and puts it beside the files. The website passes it
on; the app checks it against the two public keys inside it (`core/release-keys.txt`: the key in
use and a spare) and takes the version, the size and the SHA-256 from the sealed list alone. So
neither the website nor GitHub can make a friend's Lamma install anything by itself. The keys are
made once (the top of `core/examples/seal.rs` says how) and are never committed. If the key in use
is lost, the spare seals; if both are lost, friends install the next version by hand, once.

- The website must be able to read the releases: a public repository, or `GITHUB_TOKEN` in Vercel.
- Seals start with 0.3.1. The website still answers 0.3.0 and older the way they expect, so they
  can move up to it.
- Versions before 0.2.0 can't update themselves: those friends install 0.2.0 by hand, once.

### Test builds

A test build of the Windows app: on GitHub, Actions → Build apps → Run workflow → pick a branch.
The app is then on that run's page under "Artifacts" for three days (unless the account's
storage there is full), and the Releases page stays as it is. The installer is there as well
for a day (`for-release-windows`), and a last job, `rehearse`, goes through the motions of
publishing and says what would happen from main, without writing anything.
Neither is signed by a paid developer certificate, so each system warns once
on first open.

The TMDB key is built into the apps: GitHub's builds take it from the
repository secret `TMDB_KEY`, and builds on your own computer from
`tmdb-key.txt` in the project folder. It never goes into the code on GitHub.
A `tmdb-key.txt` in Lamma's data folder still wins over the built-in one.

## Tests

    cargo test --release

Runs two room members on one machine and checks chat, reactions and ping.
Also fetches a file between two apps and checks the copy is identical.

    lamma --check-rooms 5 [FILM]

opens the real window, watches with a stand-in friend, leaves, and repeats; it must still be
in the library at the end. It prints how smoothly the film ran and what it cost. `cargo test`
runs it too where there is a screen (elsewhere: set `LAMMA_WINDOW_TESTS=1`).

## Layout

- `design/`        the design system: tokens, glass, characters, icons, motion
- `src/main.rs`    the window, keys and which screen shows
- `src/ui_player.rs`   the film with the glass pill, dock, tray and chat
- `src/ui_lobby.rs`    the lobby
- `src/ui_home.rs`     home and watch history
- `src/ui_settings.rs` settings and the identity page
- `src/ui_common.rs`   buttons, toggles and other shared controls
- `src/emoji.rs`       emoji and character stickers inside chat text
- `src/curtain.rs`     the painted curtain and how it opens
- `src/art.rs`         lobby backdrop, identity doodles, TMDB mark
- `assets/art/`        those pictures, from the design canvas (TMDB mark from
                       TMDB's logos page, via Simple Icons)
- `assets/emoji/`      the Noto Emoji 3D pictures, packed (see NOTICE.txt)
- `core/`          what every Lamma app shares, with nothing drawn: the files below
- `core/src/session.rs` what happens in a room: people, chat, ready check, syncing, history
- `core/src/player.rs`  mpv engine rendering into an OpenGL texture; `only_the_film` is its guard
- `core/src/net.rs`     rooms over iroh (peer-to-peer) and gossip
- `core/src/signed.rs`  the signature after each room message, and hearing each one once
- `core/src/media.rs`   file fingerprint, title from the file name, and telling a film from text
- `core/src/tmdb.rs`    movie details and poster from TMDB
- `core/src/subs.rs`    subtitle files shared through the room
- `core/src/history.rs` private watch history
- `core/src/settings.rs` room settings, personal settings, saved chat
- `core/src/saved.rs`    how saved files are read and written so nothing is lost
- `core/src/sync.rs`     the Sync now rules
- `core/src/fetch.rs`    fetching the movie file from friends in the room

## Licence

The code is under the GNU GPL, version 3 or later (`LICENSE`). Lamma's name, characters and pictures
are not: see `THIRD-PARTY.md`, which also lists what others made.
