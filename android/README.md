# Lamma on Android

The phone's own screens over the shared parts: rooms, syncing, history and the film player
come from `../core`, colours, characters and phone controls from `../design`.

    ./build.sh            # to try on a phone, as "Lamma test" beside the real one: app/build/outputs/apk/debug/app-debug.apk
    ./build.sh release    # for friends, signed: dist/Lamma-Faraway-<version>-Android.apk
    ./build.sh check      # to try, with a page under "You" that tries typing and films

`build.sh` lists what it needs and where it looks. The version is the one in the main
`Cargo.toml`; Android's own number is made from it (0.2.0 is 2000), so it goes up with it.
The player inside the app (mpv) is not built here: its libraries come from the published
package `dev.jdtech.mpv:libmpv` 1.1.0. Before anything is built, `check-player.sh` compares
each one with its SHA-256 in `player-libs.sha256`: a library that is not exactly the
published file, or one the package does not have, stops the build. The player libraries in
the published 0.3.0 app are these same files. `check-player.sh` says how to move to a newer
package.
The tests run on a computer:

    cd rust && cargo test

| Where | What |
|---|---|
| `rust/src/shell.rs` | between Android and the app: frames, touches, typing, the film's surface |
| `rust/src/app.rs` | what the app keeps between frames, and which screen shows |
| `rust/src/home.rs` | the home screen |
| `rust/src/join.rs` | joining with a code or an invite link |
| `rust/src/lists.rs` | watch lists with friends, and what other apps share with Lamma |
| `rust/src/evening.rs` | Tonight: setting an evening, a friend's question, its card on Home, its notifications |
| `rust/src/lobby.rs` | the lobby |
| `rust/src/curtain.rs` | the curtain at its top until the film's picture is there |
| `rust/src/skips.rs` | the scenes a room skips |
| `rust/src/offer.rs` | a small file another app sent: asked about before the room gets it |
| `rust/src/room.rs` | what opens over a room: leaving, settings, getting the film, chat, sound and subtitles |
| `rust/src/watch.rs` | the film, its room and its chat, upright and sideways |
| `rust/src/controls.rs` | the buttons over the film, and its timeline |
| `rust/src/react.rs` | reactions: the tray, holding the film, pinned moments |
| `rust/src/behind.rs` | the room while Lamma is off the screen, and what its notification says |
| `rust/src/me.rs` | your name, character, colour and face |
| `rust/src/you.rs` | the settings |
| `rust/src/relay.rs` | a relay of one's own |
| `rust/src/updates.rs` | new versions: the card on Home, and Settings → Updates |
| `rust/src/past.rs` | History: what was watched, by week, and one card's sheet |
| `rust/src/field.rs` | a text box; Android's own box sits over it while someone types |
| `rust/src/friends.rs` | friends on Home, the sheet about one, asking them over |
| `rust/src/glide.rs` | a flicked list goes on by itself and slows down like Android's own |
| `rust/src/invite.rs` | a friend's invitation: the full-screen scene, and ringing while Lamma is off the screen |
| `app/.../Door.java` | which files Lamma takes from another app: only Android's "content://" addresses, never a plain path, never something Lamma keeps. `tests/phone_door.rs` (the project's own tests) keeps it in the way |
| `app/.../MainActivity.java` | the window: the painting while Lamma starts, files, sharing, typing, turning the screen |
| `app/.../RoomService.java` | keeps a room open in the background, with the film's buttons on a notification |
| `app/.../WaitService.java` | keeps Lamma reachable outside a room, so friends can ask you over, and awake while tonight's film comes or goes |
| `app/.../Invitation.java` | rings: the invitation's notification, and the way in front of the lock screen |
| `app/.../Hour.java` | the hour of tonight's film, kept by Android |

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

While tonight's film comes to this phone, or goes from it to friends, the same service holds the
phone awake and its notification is about the film: how far it is, Pause and Stop, or "Stop giving
it". It ticks every second while the film moves and every 15 while it waits. Then it also goes on after
Lamma is swiped away. It waits for Wi-Fi unless told otherwise, and never gives a film away over mobile
data. A friend's question makes a sound; "Everyone has it" doesn't. The evening's hour is an exact
alarm of Android's own, set only once the film is here: it rings as an invitation also when nothing
of Lamma runs. Android forgets it when the phone restarts, until Lamma is opened.

An invitation rings like a call, with a full-screen intent: a locked phone opens Lamma on the
scene in front of the lock screen, a phone in use shows a notice to press. "Join the room" asks for
the lock first; "Not now" goes back behind it. One that nobody answers makes way for a quiet notice,
like a missed call, until Lamma is opened. Google Play allows full-screen intents only to calls
and alarms without asking, so a version there would have to ask for it in Android's settings.

## The key

Android replaces an app only by one signed with the same key. **Without this key nobody who has
Lamma can ever update it**, so it is kept in two more places than this Mac (a USB stick, a password
manager), together with its password. It is made once, by hand, in the Terminal app; it lives
outside the project and is never committed.

    mkdir -p ~/lamma-keys && chmod 700 ~/lamma-keys
    /opt/homebrew/opt/openjdk@21/bin/keytool -genkeypair -keystore ~/lamma-keys/lamma-android.p12 -storetype PKCS12 -alias lamma -keyalg RSA -keysize 4096 -validity 10950 -dname "CN=Lamma Faraway"
    security add-generic-password -a "$USER" -s lamma-android-key -w

The second line asks for a new password, twice; the third asks for the same one, twice, and puts it
in the Mac's keychain, where `build.sh release` takes it from without showing it. On another Mac:
copy the key file to the same place and run the third line.

## Updates

As on the desktop ("Lamma updates itself" in the main README), with the kind `android`: a card on
Home and Settings → Updates, never in a room. "Update" fetches the APK from the website, keeps it
only if it is the file of a sealed release (main README, "The seal"), and hands it to Android's own
installer. The first time, Android asks whether Lamma may install apps. Android itself refuses a
file that is not signed with the key above.

To send a new version to friends: raise `version` in the main `Cargo.toml`, write its lines in
`NEWS.md`, and once the Mac and Windows files of that version are out:

    ./build.sh release && ../scripts/publish-release.sh android/dist/Lamma-Faraway-<version>-Android.apk
    bash ../scripts/seal-release.sh

GitHub does not build the APK: the key would have to be there. The second line seals the whole
release, for the computers too; no friend's Lamma offers the version before it.

To try an update on a phone with a cable, without publishing anything: set a lower `version` for a
moment, `./build.sh release check`, put `version` back, `./build.sh release`. Android goes back to a
lower version, with its data, only from a build made for testing: build one without the
`applicationIdSuffix` in `app/build.gradle.kts`, sign `app-debug.apk` with the release key, `adb install -r` it, then `adb install -r -d` the lower one. Then

    adb reverse tcp:8899 tcp:8899
    python3 ../scripts/pretend-site.py android dist/Lamma-Faraway-<version>-Android.apk /tmp/release.seal.json

Only a `check` build asks the pretend website; the version it becomes is the real one. It takes
the pretend release only under a test seal, so make a throwaway key first, build the `check` build
with its public half, and seal the real APK with it:

    (cd .. && cargo run --release --example seal -- test-key /tmp/lamma-test.key)      prints one line
    LAMMA_SEAL_TEST_KEY=<that line> ./build.sh release check
    (cd .. && cargo run --release --example seal -- make /tmp/lamma-test.key /tmp --yes android/dist/Lamma-Faraway-<version>-Android.apk)

`build.sh` refuses that setting for anything but a `check` build.

## Invite links

`https://lamma-faraway.vercel.app/join/<code>` opens Join with the code filled in. Android does
that without asking only if the website says the app is its own, in a file served at
`/.well-known/assetlinks.json` (`site/public/.well-known/assetlinks.json`):

    [{"relation": ["delegate_permission/common.handle_all_urls"],
      "target": {"namespace": "android_app", "package_name": "faraway.lamma",
                 "sha256_cert_fingerprints": ["<the release key's SHA-256>"]}}]

Chat apps' own browsers may keep the link to themselves, so on Android the page itself has an "Open in
Lamma" button (`site/app/join/[code]/page.tsx`), from the first release with an APK on.
`build.sh release` prints the key's fingerprint, which is not a secret. Android looks at that file
when Lamma is installed or updated. A build signed with another key, or a phone that couldn't reach
the website then, opens the web page, or Lamma if the person allows it in Android's settings.

The app draws only when something changes. Signing keys are never committed.
