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
| `rust/src/join.rs` | joining with a code |
| `rust/src/lobby.rs` | the lobby |
| `rust/src/room.rs` | what opens over a room: leaving, settings, getting the film, chat |
| `rust/src/watch.rs` | the film; a stand-in for now |
| `rust/src/field.rs` | a text box; Android's own box sits over it while someone types |
| `rust/src/friends.rs` | faces of people met in rooms, kept on this phone only |
| `app/` | the Android window (Java), the icon and the manifest |

The app draws only when something changes. Signing keys are never committed.
