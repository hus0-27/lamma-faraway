# Lamma on Android

The phone's own screens over the shared parts: rooms, syncing, history and the film player
come from `../core`, colours, characters and phone controls from `../design`.

    ./build.sh          # app/build/outputs/apk/debug/app-debug.apk
    ./build.sh check    # the same, with a page under "You" that tries typing and films

`build.sh` lists what it needs and where it looks. The tests run on a computer:

    cd rust && cargo test

| Where | What |
|---|---|
| `rust/src/shell.rs` | between Android and the app: frames, touches, typing, the film's surface |
| `rust/src/app.rs` | what the app keeps between frames, and which screen shows |
| `rust/src/home.rs` | the home screen |
| `rust/src/join.rs` | joining with a code or an invite link |
| `rust/src/lists.rs` | watch lists with friends, and what other apps share with Lamma |
| `rust/src/lobby.rs` | the lobby |
| `rust/src/skips.rs` | the scenes a room skips |
| `rust/src/room.rs` | what opens over a room: leaving, settings, getting the film, chat, sound and subtitles |
| `rust/src/watch.rs` | the film, its room and its chat, upright and sideways |
| `rust/src/controls.rs` | the buttons over the film, and its timeline |
| `rust/src/react.rs` | reactions: the tray, holding the film, pinned moments |
| `rust/src/behind.rs` | the room while Lamma is off the screen, and what its notification says |
| `rust/src/me.rs` | your name, character, colour and face |
| `rust/src/you.rs` | the settings |
| `rust/src/relay.rs` | a relay of one's own |
| `rust/src/field.rs` | a text box; Android's own box sits over it while someone types |
| `rust/src/friends.rs` | friends on Home, the sheet about one, asking them over |
| `rust/src/invite.rs` | a friend's invitation: the full-screen scene, and ringing while Lamma is off the screen |
| `app/.../MainActivity.java` | the window: files, sharing, typing, turning the screen |
| `app/.../RoomService.java` | keeps a room open in the background, with the film's buttons on a notification |
| `app/.../WaitService.java` | keeps Lamma reachable outside a room, so friends can ask you over |
| `app/.../Invitation.java` | rings: the invitation's notification, and the way in front of the lock screen |

Emoji in chat are drawn by the desktop's `../src/emoji.rs`, used as it is.

## In the background

From entering a room to leaving it, `RoomService` runs with a notification. Off the screen no
frames are drawn: the service calls `Native.tick()` four times a second instead, the film goes
on without its picture, and a call or another app's sound makes only this phone silent. Swiping
Lamma away from the recent apps leaves the room.

Outside a room Android would put Lamma to sleep within seconds, and no invitation could arrive.
So while "Friends see when I'm online" is on and there is at least one friend, `WaitService` runs
off the screen with a quiet notification, "Friends can ask you over", and its "Go offline". Nothing
ticks then but every five minutes: the network wakes Lamma when something comes. Opening Lamma,
swiping it away or "Go offline" ends it.

An invitation rings like a call, with a full-screen intent: a locked phone opens Lamma on the
scene in front of the lock screen, a phone in use shows a notice to press. "Join the room" asks for
the lock first; "Not now" goes back behind it. One that nobody answers makes way for a quiet notice,
like a missed call, until Lamma is opened. Google Play allows full-screen intents only to calls
and alarms without asking, so a version there would have to ask for it in Android's settings.

## Invite links

`https://lamma-faraway.vercel.app/join/<code>` opens Join with the code filled in. Android does
that without asking only if the website says the app is its own, in a file served at
`/.well-known/assetlinks.json` (not there yet):

    [{"relation": ["delegate_permission/common.handle_all_urls"],
      "target": {"namespace": "android_app", "package_name": "faraway.lamma",
                 "sha256_cert_fingerprints": ["<the release key's SHA-256>"]}}]

`keytool -list -v -keystore <release key>` prints the fingerprint, which is not a secret. Until
then links open the web page, or Lamma if the person allows it in Android's settings for the app.

The app draws only when something changes. Signing keys are never committed.
