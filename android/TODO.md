# Phone to-do list

What is left for the Android app, with what Hussam has already decided about it. The guides in
`design/android-guides/` win over this list where they say something different.

## The room and watching (copy `src/ui_lobby.rs`, `src/ui_player.rs`, `src/ui_waits.rs`)

- [x] Lobby (`rust/src/lobby.rs`), its settings, chat and fetching from a friend (`rust/src/room.rs`).
- [x] "Continue from where we left" in the lobby, with the earliest place.
- [ ] Choosing a film on the phone ("Choose a film", "Change", "Use my own", and Continue on Home all say it comes next). Android hands over an open file or a `content://` address, and reopening it by path is refused (tried). Three places in `core/` open a film by path: `media::fingerprint`, `fetch::serve` and `Player::load`. They need a small file-access layer; Hussam has to agree first.
- [ ] Watching screen. `rust/src/watch.rs` is only a stand-in until it is built. It also needs a way back to the lobby.
- [ ] The play button and the played part of the seek bar use `session.accent()`: your colour, gliding to the colour of whoever last pressed play, pause, seek or Sync. `widgets::play_button_in(.., colour)`.
- [ ] While a film is being fetched (done in the lobby), fill the timeline in each fetcher's colour from `session.fetch_fills()`, like a liquid with a bright front edge. The fetcher and the sender both see it.
- [ ] Last places as small faces on the timeline (`last_places`; done in the lobby).
- [ ] A friend with connection trouble: greyed face with `icons::bad_network` (done in the lobby), and the action notice saying they haven't left. Pressing the notice or Sync waits for them: `toasts.take_pressed()`, `wait_for_troubled()`. Every long notice is one line and runs off both sides of a phone, its close button too: `design/src/toast.rs` has to wrap at the width of the screen. That file is shared, so ask Hussam.
- [ ] Check `m.fresh()` before treating a member as present: they stay for up to 20 minutes of silence.
- [ ] Chat and reactions go through `send_or_hold()`, never straight to the network.
- [ ] "Catch up" button; a phone call mutes only that phone.
- [ ] Glass over the film may look too bright on the phone's graphics (`design/src/glass.rs`): check, and tell Hussam before changing it.

## Leaving and the background

- [x] Leave and the back gesture ask "Leave the party?", then `leave_room()`.
- [ ] Swiping Lamma away from the recent apps while in a room counts as quitting: call `leave_room()` in time.
- [ ] Going to the background or losing the connection is not leaving, and pins nothing. Android may stop the app there; it needs the playback notification to stay alive. After about 12 seconds away, friends now see "connection trouble".

## Notification icon

- [ ] A single-colour white silhouette on transparent, readable at 24 dp: a simplified llama or TV mark, not the full-colour app icon. Used for every notification: playback, fetching, room.

## Friends

- [ ] The list comes only from this phone's history: face, name, films watched together, when, moments.
- [ ] No "Online", no "In a room", no coloured dots. Leave room in the row for a small status dot: real status and direct invites may come from `core/` later.

## You

- [ ] The coloured doodles fade out going down by breaking into scattered grains: each point goes dark at its own height. No texture or map pattern. Match `src/art.rs`, `fade_in_grain` / `grain_fade`.
- [ ] Choosing the character, colour and face. Then "Change" on the join sheet opens it; for now it changes the name only.

## Joining

- [ ] Nothing makes `lamma://join/CODE` links yet: the computers copy the plain code. Chat apps will not make such a link tappable either; that needs a web address.
- [ ] The guide shows the room's name and how many are inside before joining. Nothing can know that yet; it would need a change in `core/`.

## Later

- [ ] Library, history, settings, starting a room from the phone, picture in picture.
- [ ] TalkBack, larger text sizes, other phones and Android versions.
- [ ] A signed APK from GitHub, and the mpv source note that goes with it.
