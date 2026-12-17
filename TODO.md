# Lamma to-do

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

## Still open
- Android (Claude Code on the Mac): pull main, then the cinematic invitation screen (above),
  friends' real online status, Cover,
  skip files, watch lists (Share target + reading text from screenshots), relay setting,
  invite links, notification tray icon, You page grain, the watching screen, background
  playback notification, the "Lost touch" notice, opening films stored on the phone.
- Test the new Mac download (needs macOS 15+) on the M2 Pro.
- Test two real computers over the internet, and TikTok/YouTube link reading for lists.
- Relay: sign up for Oracle, run server/relay/setup.sh, set the LAMMA_RELAY_URL variable.
- Website: GITHUB_TOKEN in Vercel (or public repo) so downloads work; fill the terms'
  licence, minimum age and email; polish pass with impeccable / taste / ui-ux-pro-max /
  Emil Kowalski skills in Claude Code.
- Pictures: regenerate the Nano Banana art at 2K/4K (scenes, posters, house cut-outs).
- Ideas: a short screen recording of the real app for the website's evening scene;
  optional TV switch-on sound; a custom domain; the face picked in the website's
  cinema seat carried into the app.
