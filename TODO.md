# Lamma to-do

## Getting films from friends: locked in 0.4.2, at Hussam's word

Fetch and Tonight are dimmed and say "Coming soon", in both apps. To open them: `OPEN` in `core/src/lock.rs`,
the three texts on the website (README, "Getting films from friends is locked"), and `NEWS.md`.
The tests below for Tonight wait until then; `LAMMA_GET_FILMS=1` opens it on one computer.

## For Tonight, once it is open again

The tests that are left for Tonight. It went to `main` in 0.4.0 on the 27th, at Hussam's word, before these were done.
- [x] A film of 100 MB to the phone on Wi-Fi, part of it with the screen dark (up to 3 minutes at a time, on
  the cable): it kept its speed and arrived whole. Hussam chose 100 MB instead of 2 GB on the 27th.
- [ ] Not tried: hours of copying, and a dark screen on battery (Android putting Lamma to sleep).
- [x] Mobile data: the phone waits and says so, "Use mobile data" goes on. It did give a film that way after
  "Use mobile data": put right in `core/`, and seen right on the phone.
- [x] A phone with too little room for the film.
- [x] "Won't have it by" on a real phone: move it, another evening. ("Leave it" itself was not pressed.)
- [ ] "Choose the file" with Android's own picker.
- [ ] The notices "Tonight's film is on" and "Everyone has it", with the phone's sleep mode off.
- [ ] The new parts on a Windows PC, staying awake while a film goes out above all.
- [ ] Restart the phone before the hour. It forgets the hour until Lamma is opened: decide if that is good enough.

## Hussam's wishes for after 0.3.0 (26 December)

### Installing Lamma should feel like Lamma
Today both are the plain standard ones. Hussam wants each to be an experience of its own, nothing cheap.
- [ ] **Mac**: the window that opens from the .dmg gets its own design: big icons (Lamma, and the
  Applications folder to drag it to), tips, and a joke or something else only Lamma would do. It also has to
  say, in the picture, what `packaging/mac-readme.txt` says about the first opening ("Open Anyway"), because
  Lamma has no Apple signature. Made in `scripts/make-mac-app.sh`, on GitHub's Mac too, where nobody can
  arrange a window by hand.
- [ ] **Windows**: the same care for the installer (`packaging/windows.iss`): Lamma's pictures, colours and
  words on its pages, and something fun while it copies. Keep the AppId, and keep silent updates silent.
- [x] Hussam sees a drawing of both before they are built.

Both are built on the branch `installers`, as `packaging/installer/INSTALLERS.md` says. They wait for Hussam's
OK on the real screenshots. `.github/workflows/installer.yml` walks through both and photographs them.
- [ ] The amber main button and the cream tick on Windows need a style file (.vsf), which is made with a
  program for Windows (Delphi's style designer). Until Hussam decides, Inno's own dark buttons stay.

### Fetch while away
A film is chosen for tonight. One friend has it, the others do not. They press once, leave the app, and it
arrives in the background during the evening, so by night everyone has the same file and can start together.

There already: fetching straight from the friends who have the film, several at once, and carrying on after
a break. Built on the branch fetch-while-away, for the computer and the phone:
- [x] A fetch belongs to the open room and its lobby. It has to live on after leaving them, and start again
  by itself when the friend comes back or the app is opened.
- [x] The one who has the film can leave the room too: their Lamma keeps giving it, to the people of that
  evening only, while the computer is awake. Say so plainly, with a switch to stop.
- [x] Android: a notification with the progress and Stop, going on with the screen off. Ask before using
  mobile data, and check that there is room for the film.
- [x] Everyone sees who has how much, when it should be ready, and "Everyone has it" at the end.
- [x] Two homes that cannot connect directly go through the relay, at about 100 KB/s in our tests: a film of
  2 GB would take over five hours. Say this at the start, not at night.

Decided by Hussam, 26 December:
- The evening is set from a watch list: once everyone in the list has said "I'm in", the film gets a "Tonight"
  button. A room can offer the same thing later.
- An hour, if they want one. It is there to warn early when a copy won't arrive in time, and to call everyone
  in with the normal invitation. Nobody is pulled in and nothing plays by itself.
- The drawing came first, and Hussam said yes to it. The wording may still change: all of it is in one place,
  `core/src/tonight.rs`, `words`.
- It should feel like a movie night date or a movie night party. The same thing could serve events later.

Seen while trying it: "Not watched after all" on a film in a watch list came undone when a friend's list
arrived. Put right in 0.4.2, below.

## After 0.3.1 (noted 27 December)

- [ ] Fetch: checksums for the pieces of a film, from its owner (a new kind of message; both sides updated).
- [ ] Rooms: ask to come in.
- [ ] Invite picture: Arabic letters drawn from a font kept with the site (emoji stay as they are).
- [ ] Invitations: after three full-screen rings from one friend in ten minutes, a quiet notice instead.
- [x] Watch lists: "Not watched", and adding back a film that was removed, hold when a friend's copy of the
  list arrives (28 December, in 0.4.2). A film added back is a new entry, so
  a friend on 0.4.1 sees it too, and everyone says "I'm in" again. Until a friend on 0.4.1 updates: a film you
  marked "Not watched" still says watched on their side, and those two buttons pressed on their side don't hold.

## Lamma updates itself, 26 December (branch in-app-updates, on top of fix/windows)

Done for Windows and Mac; see "Lamma updates itself" in `README.md`. Left:
- Try it for real once: install 0.2.0 on two computers, publish 0.2.1, press Update on both.
- The updates are checked against GitHub's own checksum, not signed with a key of ours. Whoever
  can publish to the repository or the website can send an update, so keep both accounts on
  two-step sign-in. A signing key is the next step if Lamma goes beyond friends.
- Android: done on 26 December, and tried for real on a phone; see "Updates" in `android/README.md`.

## Windows fixes, 24 December (branch fix/windows)

What a friend saw on Windows: leaving a room closed the app, playback was a bit jittery, and
it used about 400 MB.

**Should be fixed, needs a test on his PC** (`docs/WINDOWS-TEST.md`):
- The library unpacked characters' pictures again on every frame, in a new thread each time,
  as soon as there was one friend in the list, so right after leaving a first film together.
  Very likely the reason for the crash, and for part of the memory. A Mac was fast enough to
  hide it.
- One frame refused by the graphics driver closed the app without a word (in eframe, the window
  library). Now it is drawn again. Our copy with the fix is in `vendor/eframe`.
- If Lamma does crash on Windows, it opens again in the library, and `lamma-log.txt` says where.
- The window was drawn flat out all the time, even in an idle library, because its title was
  sent on every frame. Over the film it is now drawn once per film frame.
- The frosted glass is blurred only while a glass control is on screen.
- Less memory: a film being fetched (150 MB ahead, now 32), and the library's posters.

**New**: Ctrl+Shift+D (Cmd+Shift+D on a Mac) shows the diagnostics panel. `lamma --check-rooms 5`
enters and leaves rooms by itself. A test build of the Windows app can be made from any branch.

**Left to look at, once there are numbers from a real PC**:
- Hardware decoding copies each frame back through the processor (`auto-copy-safe`). For 4K a
  direct way may be better on some graphics cards; it needs testing on each kind.
- The thread that draws waits for mpv's answers. Four questions a frame instead of sixteen (and
  no longer several per sound or subtitle track) did not shorten that wait on GitHub's Windows
  machine, about 25 ms either way; but it has no graphics card and draws 7 frames a second.
  "asking mpv" in the panel says what it is on a real PC. If it is above 2 ms, let mpv send
  its news instead of asking.
- Saving the history every ten seconds happens between two frames. The log says if it is slow.
- When Lamma moves to a newer eframe, delete `vendor/eframe` (see `LAMMA.md` there).

**For the Android branch when it merges main**: `Player::render` now returns whether the picture
changed, and `GlassBlur::update_if_seen` can replace `update`. Both old calls still work.

## Done on 17 December (desktop and website)

### Invitations as a cinematic screen: desktop done, Android to do
On desktop, an invitation now takes the whole window: the room goes dark, a lamp at the top
catches twice and holds, a cone of light with drifting dust opens, and the friend who asked
steps into it. Under them: "<name> is asking you over", the film's title, who else is there,
and Not now / Join the room (Esc / Enter). The app's icon also asks for attention if Lamma
is behind other windows. While a film is on screen it stays a small notice, so the picture
is never covered. Left unanswered for 90 seconds, or on Not now, it becomes a notice that
can still be pressed.

For Android (Claude Code): the core does the deciding; draw the same scene with it.
- `session.calling() -> Option<Calling>`: `{ from, name, identity, film, people, since }`.
  Call it every frame; when it is Some, draw the scene (see `src/ui_invite.rs` for the
  light, the timings and the words) instead of the page.
- `session.answer_calling(true)` joins, `answer_calling(false)` is "Not now".
- Use `since` for the arrival: dark 0–0.25 s, lamp from 0.16 s (two flickers), friend from
  0.34 s, words from 0.6 s, buttons from 0.78 s. With reduced motion, show it all at once.
- When Lamma is in the background, post a full-screen-intent notification that opens it.

### Website: the cinema ending is a vote
The last scene is now a cinema seen from the back row: everyone faces the screen, with one
empty seat for the visitor. The screen shows "so what we watching" for next Friday, with
three posters. The friends' votes fly up from their seats one by one and stop at 5 / 5 / 4:
"Too close to call. Your vote decides." The visitor presses a poster, their vote and two
waiting friends follow, the winner lights up, and the screen turns into "<film> it is."
with the Download button. A Download button also sits under the seats for people who
don't vote. Picking a face for the empty seat still works, and is remembered.

### Website: the 17 December update pack
The whole site was rebuilt from the Design session's update pack.
- Landing: the hero is a small planet of nine homes under a TV that surfs channels, then
  lands on tonight's film and the page falls into it. A film timeline runs down the left
  edge with a playhead that follows the scroll (hidden under 900 px). Everything sits in a
  1200 px column, left-aligned. Saved moments hold on screen until every card has landed,
  and the cards answer to hover, click and keyboard. Faces and icons are a size up.
  The headline and Download button stay on the hero, and the ending keeps the cinema vote.
- /download: the TV tunes to the visitor's system, three tiles (their own lit), a button that
  fills before the file starts, first-open steps for Mac and Windows, every file listed.
- /terms: eight icon cards. Still to fill: [LICENSE NAME], [MINIMUM AGE], [YOUR EMAIL].
- /join/<code> and its preview picture: the invite is a cream ticket with the film's poster.
  The app's Copy invite now adds the film's own TMDB poster to the link (`p=`), through
  `net::invite_link_with_poster`; `net::invite_link` still works as before.
- /party: a new cross-platform guide with an "I'm on Mac / Windows / Android" switch, six
  steps, the same moment on three screens, little rescues, and every key and gesture.
- Pictures now come from the full-size originals (film still, cinema, coasts, posters,
  homes). The night sky behind the hero is still 1412 px wide.

### Website: the shelf vote plays with the scroll, and the TV hands over to the story
- The shelf now holds on screen and the scroll plays the vote, forwards and back: each friend
  throws a vote at a different film, the room talks it over beside the heading, the votes
  come round to The Long Ridge, and it lifts with a glow. Posters lift on hover.
- The TV stays solid as you push through its glass, and the push eases to a stop. Then the
  story rises over the film as a rounded sheet while the picture dims behind it.

### Shared code: fixes from the Android tests (17 December)
Found by Claude Code on the phone, fixed on main for both apps:
- A notice raised again with the same words no longer starts its arrival over, so the
  "fallen behind" notice is fully visible on the desktop (`design/src/toast.rs`).
- "Yacine jumped to 00:03:24" now names the place from the message, not the old place.
- Our own id is known from the start (from the network key), so watch lists show after a restart.
- Films picked on the phone ("content://…") count as at hand: "Opened your copy of the film"
  and "has it" in watch lists work for them (`at_hand` in `core/src/session.rs`).
- "you HAVE to watch Interstellar (2014)" now reads as Interstellar (`title_run` in `lists.rs`).
The two shared icons that differed from guide 2b (the 10-second arrows, the send arrow) are drawn
like it now, on both apps (`design/src/icons.rs`).

## Still open
- "Open in Lamma" on the invite page: Android has it. For computers, the desktop app has to register a link type
  (lamma://join/<code>) on Mac and Windows first. Until then the page says "Copy the invite".
- Android: all of it is built; what is left to try or decide is in `android/TODO.md`.
- Test the new Mac download (needs macOS 15+) on the M2 Pro.
- Test two real computers over the internet, and YouTube link reading for lists.
- TikTok links: its public service no longer gives a video's caption, so `read_link` finds nothing (seen
  26 December). Typing the name works, and neither app mentions TikTok any more.
- Relay: sign up for Oracle, run server/relay/setup.sh, set the LAMMA_RELAY_URL variable.
- Website: fill the terms'
  licence, minimum age and email; polish pass with impeccable / taste / ui-ux-pro-max /
  Emil Kowalski skills in Claude Code.
- Pictures: regenerate the hero's night sky at 2K/4K (the rest now use the full-size originals).
- Ideas: a short screen recording of the real app for the website's evening scene;
  optional TV switch-on sound; a custom domain; the face picked in the website's
  cinema seat carried into the app.
