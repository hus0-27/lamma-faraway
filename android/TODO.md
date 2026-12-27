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

Also on 2026-12-26, with the signed 0.3.0 installed over 0.2.0 and three test friends on the Mac: the
faces on the timeline (writing or pausing brings a face to the front, friends elsewhere in the film stand
apart, dragging can start on the faces); the You page (scrolling, the keyboard, sideways); taps beside the
reactions, the side chat and the keyboard, with double tap and holding while the chat is open; History
(posters, an episode, resuming, a film whose file is gone, removing one). Sideways, this phone's keyboard
floats, so a keyboard fixed to the bottom there was not seen.

After that, on Hussam's wish: the timeline has its dot back for the finger, and the faces float over it in
the same pile, as on the desktop.

Tonight, on 2026-12-26 with the test app and three test friends on the Mac: a friend's question; "Get it"; the
film arriving with Lamma left, and with Lamma swiped away from the recent apps, the same file to the last
byte; Pause and Carry on; the hour ringing with nothing of Lamma open; both landing in one lobby, and the film
playing; an evening set, changed and called off from the phone, with and without a copy; a friend who says no;
the phone giving the film to a friend while Lamma is closed; "Everyone has it". On 2026-12-27: mobile data
(waiting for Wi-Fi, "Use mobile data", never giving that way); too little room; "You won't have it by"; 100 MB on Wi-Fi, partly with the screen dark.

Still to try:

- [ ] The paintings of 27 December. Seen on the A36: one of the three while Lamma starts, another one the
  next time, whole for just under half a second and then a fade; the curtain at the top of the lobby.
  Not tried yet: no painting over a friend's invitation, and none when Lamma was still running.
- [ ] Tonight: a copy over hours with the screen off, on battery too; "Choose the file" with Android's
  own picker; the notices "Tonight's film is on" and "Everyone has it" (this phone was in its sleep
  mode and put them aside). The hour's alarm is forgotten when the phone restarts, until Lamma is opened.
- [ ] Another app's music, on a phone that lets one app play at a time. The A36 has Samsung's "several
  apps at once" switched on, so Android never tells Lamma about the music and both play.
- [ ] An invite link opening Lamma by itself: only once `assetlinks.json` is on the live website.
- [ ] The website's "Open in Lamma" button inside chat apps' own browsers.
- [ ] After 0.3.1 (`Door.java`, read and type-checked but never run on a phone): in a room, share a
  subtitle file to Lamma from Files or a chat app, and pick a file from the room's sheet ("Scenes to
  skip"). Both still arrive.
- [ ] After 0.3.1 (`offer.rs`, seen only in the pictures the tests make): a file shared to Lamma from
  another app opens the sheet "Share this with the room?". Share sends it; Not now, the back button
  and a swipe down do not. A file picked from the room's own sheet is sent without the question.
- [ ] After 0.3.1: Copy invite, on Android 13 or newer: the small preview of what was copied shows dots,
  and the link still pastes whole in a chat app. In "Your own relay", an address saved with a token
  comes back without it, and Check it and Save still work.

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

- [ ] Films received from friends stay inside Lamma, and the phone has nowhere to delete them. The desktop
  has it in Settings (`fetched_films`, `delete_fetched` in core).
- [ ] "The whole film has arrived. It is saved in /data/user/0/…" means nothing on a phone (the words are core's).
- [ ] Two files whose lengths are within 2 s count as copies of one film. With episodes that all last the
  same, someone who still has last week's open is not told, and gets the wrong one. Desktop too (`speaks_for_film`).
- [ ] Sideways, a notice that stays ("has fallen behind") covers the word "Chat" on the open side chat.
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
