# The next five tasks

24 December 2026. Each block is one prompt: paste it into a new session. They come from `TODO.md` and, on the branch `android`, `android/TODO.md`.
`CLAUDE.md` is read by itself only on a branch that holds it: merge `docs/pro-ready` first, or add to each prompt "first read the rules: `git show origin/docs/pro-ready:CLAUDE.md`" (the branches
`android` and `landing-polish` need that line until they take in `main`). No task pushes to `main` or merges: a push to `main` builds the installers and deploys the website.

| No. | Task | Needs |
|---|---|---|
| 1 | Fill the website's terms, so the December polish can go out | **His decision**: licence, minimum age, email |
| 2 | Check that `android` can join `main` without changing the desktop app | Nothing to start. The merge is **his decision**; the look at the desktop app is **on his Mac** |
| 3 | One lowest macOS version everywhere | A quick look **on his Mac** at the end |
| 4 | Invite links open Lamma on Windows | A friend's Windows computer for the last check |
| 5 | The phone tests that are left | **His phone** (Galaxy A36) and **his Mac** |

## 1. The website's terms

```text
Repository hus0-27/lamma-faraway, branch landing-polish. Hussam's answers: licence [HE FILLS THIS IN], minimum age [HE FILLS THIS IN], contact email [HE FILLS THIS IN].
If one is empty, ask him and stop. Do not suggest an age or a licence as if it were legal advice.
Read: site/app/terms/page.tsx, site/README.md.
Replace the three placeholders in site/app/terms/page.tsx. If nothing else uses the Fill helper, remove it. Change no other sentence. The page says "open source" while the
repository is private: tell him, change nothing.
Proof: cd site && npm ci && npm run build ends without error, and searching site/ for "[LICENSE NAME]", "[MINIMUM AGE]" and "[YOUR EMAIL]" finds nothing. Look at /terms at 390 and 1280 px.
Stop: push to landing-polish and tell him it is ready. Do not merge; the merge puts the whole polish online.
```

## 2. Can android join main?

```text
Repository hus0-27/lamma-faraway. Start from origin/android on a new branch check/android-into-main. Do not merge into main.
Read: android/README.md, android/TODO.md, and git diff origin/main...origin/android -- core design src TODO.md. Do not read the phone screens in android/rust one by one.
Question: does anything in core/ or design/ change what the desktop app does or how it looks? The message list Body in core/src/net.rs must be untouched, or only longer at the end.
Run, each from the top folder: LAMMA_NO_RELAY=1 cargo test -p lamma_core; (cd design && cargo test); (cd android/rust && cargo test). On Linux first: apt-get update && apt-get install libmpv-dev.
Write docs/android-into-main.md, at most 40 lines: each shared file that changed, what it means for the desktop in plain words, what to look at on the Mac (the icons for 10 seconds and send), and the test counts.
Proof: the three test commands with their counts, or the exact reason one could not run.
Stop: push the branch, open a draft pull request into android, and stop. Hussam looks at the desktop app on his Mac and decides about the merge.
```

## 3. One lowest macOS version

```text
Repository hus0-27/lamma-faraway, new branch fix/mac-lowest-version from origin/main.
The GitHub build makes the app for macOS 15 (.github/workflows/build.yml, MACOSX_DEPLOYMENT_TARGET) and the download page says 15, but packaging/mac-readme.txt says "macOS 26 or newer" and
scripts/make-mac-app.sh writes LSMinimumSystemVersion 12.0.
Read those three files. Set both others to 15. In README.md, correct only the sentence "Not yet: Windows build, a friends list ... short invite codes": the first two exist
(.github/workflows/build.yml, src/ui_friends.rs). Leave short invite codes in it.
Proof: a search for "26 or newer" and "12.0" in packaging/ and scripts/ finds nothing; bash -n scripts/make-mac-app.sh passes.
Stop: push the branch, open a draft pull request, and stop. On his Mac Hussam runs: bash scripts/make-mac-app.sh --local, then opens the app once.
```

## 4. Invite links open Lamma on Windows

```text
Repository hus0-27/lamma-faraway, new branch feat/open-in-lamma-windows from origin/main. Windows only; the Mac needs another way and is not part of this.
Read: "Open in Lamma" in TODO.md; packaging/windows.iss; the part of src/main.rs that reads the command line (search for "--join"); code_part and invite_link in core/src/net.rs (code_part already finds the code in a web link).
Build: 1) the installer registers lamma:// for this user (HKCU\Software\Classes\lamma, removed on uninstall) and opens the app with the whole link as its argument;
2) an argument that starts with lamma://join/ does what --join does, with the code taken from it. Any other lamma:// address is ignored, never opened as a film.
Put the reading of the link in a small function in core/ with tests: a good link, one with a trailing slash, one with a query, a wrong one, an empty one. No new dependency.
Do not change the website: its button waits until the Mac can do it too.
Proof: LAMMA_NO_RELAY=1 cargo test -p lamma_core passes with the new tests.
Say plainly what is not tested: the installer itself, and what happens when Lamma is already open (a second window; do not solve it here).
Stop: push, open a draft pull request, and stop. Do not start "Build apps" by hand on this branch: it would replace the installers friends download.
```

## 5. The phone tests that are left

```text
On Hussam's Mac, branch android, with his Galaxy A36 on a cable. Tests only: change no code.
Read: android/TODO.md, "Still to try" and "Seen once or twice, not explained"; android/README.md, the first 15 lines.
Build and install: cd android && ./build.sh, then adb install -r app/build/outputs/apk/debug/app-debug.apk.
Guide him one step at a time and wait for his answer: turning the phone by hand during a film; a call; another app's music; a skip file shared from another app; a real share from TikTok,
YouTube and Letterboxd into a watch list; the film screens beside guide 2c in design/android-guides/.
For the invitations that never arrived: leave Lamma for one minute, let a friend ask, five times; note the time, the kind of connection, and whether it rang.
Proof: every item in "Still to try" is ticked, or has one line with what happened, the date and the phone.
Stop: commit android/TODO.md to android, push, and list what broke, worst first. Fix nothing in this session.
```
