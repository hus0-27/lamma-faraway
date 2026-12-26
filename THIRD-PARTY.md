# What Lamma is made with

Lamma's own code is under the GNU General Public License, version 3 or later (`LICENSE`).

**Not under that licence:** Lamma's name and logo, its characters and faces, its painted pictures
(`design/assets`, `design/android-guides`, `site/public`), and everything of Hesoken Design
(`site/public/hesoken`, `site/components/hesoken`). They belong to Hussam Kechid, all rights
reserved. You may pass them on unchanged as part of Lamma; for an app or a site of your own, use
your own name and pictures.

The installers also contain work by others, under its own licences:

| What | Where it is from | Licence |
|---|---|---|
| mpv (libmpv), the video player | https://github.com/mpv-player/mpv · Windows build: https://github.com/shinchiro/mpv-winbuild-cmake · Mac build: https://formulae.brew.sh/formula/mpv | GPL 2 or later |
| mpv and FFmpeg in the Android app, unchanged | https://github.com/jarnedemeulemeester/libmpv-android (package `dev.jdtech.mpv:libmpv`, version 1.1.0) | GPL 3 or later as built there |
| ML Kit text recognition, Android only, by Google: reads the words in a screenshot, on the phone | https://developers.google.com/ml-kit | Google's own terms, https://developers.google.com/ml-kit/terms |
| FFmpeg and the libraries mpv uses | https://ffmpeg.org, and as listed by the two builds above | GPL and LGPL, among others |
| egui, iroh and other Rust libraries | `Cargo.lock` lists each one and its version; the source of each is on https://crates.io | mostly MIT or Apache 2.0 |
| eframe, with two changes of ours | `vendor/eframe` | MIT or Apache 2.0 |
| Noto Emoji 3D, by Google | `assets/emoji/NOTICE.txt` | Apache 2.0 and SIL Open Font License |
| IBM Plex, the typeface | `design/assets/fonts/OFL.txt` | SIL Open Font License |

The source of Lamma for each version is this repository; the build steps, with where mpv is taken
from, are in `.github/workflows/build.yml` and `android/build.sh`. If you can't get the source of a part, write to
contact@hesoken.com and you will receive it.

Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.
