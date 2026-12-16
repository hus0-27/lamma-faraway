# Phone to-do list

What is left for the Android app, with what Hussam has already decided about it. The guides in
`design/android-guides/` win over this list where they say something different.

## To try on the Galaxy A36

Tried on 2026-12-17 with a test friend on the Mac, and working: a stored film and "Continue"; friends'
status, invitations both ways, hiding yourself; the cover; skip files picked, and a skipped scene;
watch lists (an IMDb link, a screenshot, posters, votes); the relay's check; an invite link opening
Join; the You page; the film upright and sideways (controls, double tap, the timeline, hold and slide,
side chat, lock, subtitles); sound in the background, the notification, swiping Lamma away; "Lost touch".

Still to try:

- [ ] Getting a film from a friend, start to end.
- [ ] Holding a reaction to pin it, the catch-up button, turning the phone by hand, the 4K film.
- [ ] The film screens laid beside guides 2b, 2c, 3a and 3b.
- [ ] The lock screen, a call, another app's music, ten minutes with the screen off.
- [ ] A skip file shared from another app; real shares from TikTok, YouTube and Letterboxd.

## For the shared core (the desktop app has these too; ask Hussam first)

- [ ] Our own id is known only after entering a room, so watch lists hide after a restart. The phone works it out itself (`my_id` in `app.rs`).
- [ ] "Yacine jumped to 00:03:24" can name the old place: it reads the player before the jump lands, not the message.
- [ ] A caption like "you HAVE to watch Interstellar (2014)" finds the hashtags instead of the film.
- [ ] After a friend's app is killed and opened again, linking up in a new room took 40 seconds once.

## Not decided

- [ ] Headphones pulled out: the film goes on through the speaker now. Pausing would stop it for everyone.
- [ ] The next episode of a film picked on the phone is not found: Android gives one file, not its folder. It needs a folder to be chosen once.
- [ ] Watch lists never say "has it" for films picked on the phone: `update_holdings` in `core/` asks `Path::exists()`.
- [ ] The release signing key, and with it the website's `assetlinks.json` (README).
- [ ] ML Kit brings Google's data transport services. The picture is read on the phone; what else it reports was not looked into. It reads Latin letters only.

## Later

- [ ] A chat notification with Reply, and the small window (guide 2d).
- [ ] Guide 4b's "Skip intros by itself": core's `Prefs` has no such setting.
- [ ] The guide shows the room's name and how many are inside before joining. It would need a change in `core/`.
- [ ] TalkBack, larger text sizes, other phones and Android versions.
- [ ] A signed APK from GitHub, and the mpv source note that goes with it.
