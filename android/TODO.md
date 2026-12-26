# Phone to-do list

What is left for the Android app, with what Hussam has already decided about it. The guides in
`design/android-guides/` win over this list where they say something different.

## To try on the Galaxy A36

Tried on 2026-12-17 with a test friend on the Mac, and working: a stored film and "Continue"; friends'
status, invitations both ways, hiding yourself; the cover; skip files picked, and a skipped scene;
watch lists (an IMDb link, posters, votes); the relay's check; an invite link opening
Join; the You page; the film upright and sideways (controls, double tap, the timeline, hold and slide,
side chat, lock, subtitles); sound in the background, the notification, swiping Lamma away; "Lost touch";
getting a small film from a friend, start to end; holding a reaction to pin it; the catch-up button; the
4K film, also for ten minutes with the screen off (0.2 to 0.4 s behind the friend all along).

Invitations, with the real desktop app both ways: the scene with Lamma open, ringing in the background,
and on the locked phone (lights up, "Join the room" and the pattern, "Not now", and running out). One
that nobody answers, or that the power button silences, stays as "Yacine asked you over" until Lamma is
opened; one friend's does not clear another's. Where Samsung shows lock-screen notices as icons only,
it is Lamma's icon there, and the words in the shade.

The shared fixes of 17 December, with films picked on the phone: "Opened your copy of the film this room
is watching", "You have it" in a watch list, lists there right after a restart, "Yacine jumped to
00:00:40", a caption's title first, and the "fallen behind" notice.

On 2026-12-26, with the signed 0.2.0 and the published Mac 0.2.0: turning the phone by hand; a call; a
skip file shared from My Files; guide 2c beside the phone; a whole film evening (link, lobby, play,
pause, jumps, chat, reactions, airplane mode and back on mobile data, leaving); and a real update from
0.1.9 to 0.2.0 through the card, the download and Android's installer. With the phone's own turning
switched off, a film made full screen stays sideways until the button is pressed: Hussam wants it so.

Still to try:

- [ ] Another app's music, on a phone that lets one app play at a time. The A36 has Samsung's "several
  apps at once" switched on, so Android never tells Lamma about the music and both play.
- [ ] An invite link opening Lamma by itself: only once `assetlinks.json` is on the live website.
- [ ] The website's "Open in Lamma" button inside chat apps' own browsers.

For 0.3.0, built and tested on a computer only, never on a phone yet:

- [ ] The faces on the timeline (`controls.rs`, `pile`): two friends or more, one of them writing or
  pausing, and one elsewhere in the film. Dragging the timeline still has to be easy.
- [ ] The You page (`me.rs`): scrolling its panel, the keyboard over the name, sideways.
- [ ] A tap on the film closes the reactions, then the side chat, then the keyboard; only then the
  controls. Double tap and holding still work with the chat open.
- [ ] History (`past.rs`): real posters, resuming, a film whose file is gone, removing one.

Seen once or twice, not explained:

- [ ] The 4K film fell 1.5 to 2.5 s further behind in one step, twice, while the screen was being turned
  off and on by hand; the room allows 2 s. Once it was at the second the power button was pressed. It
  stayed there until the next jump put it right. Ten minutes with the screen off once, and left alone,
  stayed at 0.2 to 0.4 s, so it is likely the going dark or waking up, not the playing.
- [ ] Two invitations, 50 to 70 s after first leaving Lamma, never arrived (`invite reached=false` at the
  friend's). Seven later tries at gaps of 2 to 175 s did. The phone may have been changing how it was
  connected; nothing was recorded then. This is the sending side's word, so not the ringing.
- [ ] After a friend's app is killed and opened again, linking up in a new room took 40 seconds once. It
  looks like the same kind of slowness as above. The desktop app could have it too.
- [ ] An invite link that started Lamma fills in Join once more when Android reopens it after an update.

## Not built

- [ ] **Library** (guides 1b, 1c). Its tab only says "This screen isn't built yet". The core keeps
  what it needs already.

## Not decided

- [ ] Headphones pulled out: the film goes on through the speaker now. Pausing would stop it for everyone.
- [ ] The next episode of a film picked on the phone is not found: Android gives one file, not its folder. It needs a folder to be chosen once.

## Later

- [ ] A chat notification with Reply, and the small window (guide 2d).
- [ ] Guide 4b's "Skip intros by itself": core's `Prefs` has no such setting.
- [ ] The guide shows the room's name and how many are inside before joining. It would need a change in `core/`.
- [ ] TalkBack, larger text sizes, other phones and Android versions.

## Taken out

- Reading a film's name from a shared screenshot (26 December). It used Google's ML Kit, which is not free
  software, beside FFmpeg under the GPL.
- The word TikTok in both apps: its public service no longer gives a video's caption. Typing the name is
  enough for Hussam.
