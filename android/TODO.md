# Phone to-do list

What is left for the Android app, with what Hussam has already decided about it. The guides in
`design/android-guides/` win over this list where they say something different.

## To try on the Galaxy A36

Built and tested on the computer only. None of this has run on a phone yet.

- [ ] Choosing a film stored on the phone, and "Continue" opening it again another evening.
- [ ] Friends' status on Home, an invitation's notice, and pressing it.
- [ ] Covering the picture; skip files picked and shared; a skipped scene.
- [ ] Watch lists: sharing a TikTok, a link and a screenshot to Lamma; look-ups and posters.
- [ ] A relay's check; an invite link opening Join.
- [ ] The You page's grain.
- [ ] The film upright and sideways, beside guides 2b, 2c, 3a and 3b: every gesture, turning, the lock, subtitles above the timeline, frosted glass.
- [ ] The background: sound goes on, the notification's buttons, the lock screen, a call, another app's music, coming back to the picture, ten minutes with the screen off, swiping Lamma away.
- [ ] "Lost touch": cut the network of one side, press the notice, let them come back.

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
