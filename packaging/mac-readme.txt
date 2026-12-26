Lamma Faraway for Mac — read me first
=====================================

1. Drag "Lamma Faraway" onto the Applications folder.

2. Open it once from Applications. macOS will say it cannot check the app
   ("Apple could not verify…" or "…is damaged and can't be opened").
   That is because Lamma is a private app without a paid Apple signature,
   not because anything is wrong with it. Press Done (not Move to Trash).

3. Open System Settings > Privacy & Security, scroll down to
   "Lamma Faraway was blocked…" and press Open Anyway, then confirm.
   From then on it opens normally.

   If there is no "Open Anyway" button (the "is damaged" message), open
   Terminal, paste this line, press Return, then open the app again:

   xattr -dr com.apple.quarantine "/Applications/Lamma Faraway.app"

Needs a Mac with Apple Silicon (M1 or newer) and macOS 15 or newer.
