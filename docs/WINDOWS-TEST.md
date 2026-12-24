# Lamma on Windows: a short test

Thank you for helping. It takes about 20 minutes, with Hussam in the room with you.
This is a test version. The Lamma you already have stays as it is.

1. **Open the test version.** Close Lamma if it is open. Right-click the zip file from Hussam,
   choose **Extract All**, and open **Lamma Faraway.exe** in the new folder. If Windows shows a
   blue window, press **More info**, then **Run anyway**. If it asks about the network, allow it.
2. **Join Hussam's room** with the code he sends you, and start the film together.
3. **Watch for two minutes without touching the mouse.** Look at slow camera movements.
   Is it smooth? Does the picture jump now and then?
4. **Press Ctrl + Shift + D.** A dark box with numbers opens at the top left.
   Wait 10 seconds and take a screenshot (**Windows + Shift + S**). This is **picture 1**.
   Press Ctrl + Shift + D again to close it.
5. **Go to full screen** (press **F**), watch one minute, and take the same screenshot again.
   This is **picture 2**. Press **F** to come back.
6. **Leave the room the normal way**: press the film's name at the top left, then **Leave room**.
   Do not use the X of the window. You should see your library, with Hussam under "Friends".
7. **Stay in the library for one minute.** Then press Ctrl + Shift + D and take **picture 3**.
8. **Press "Rejoin"**, start the film again, and leave again. Do this three times, once from
   full screen. Lamma should stay open every time.
9. **Close Lamma** with the X.
10. **Find the log.** Press **Windows + R**, paste `%APPDATA%\Lamma Faraway` and press Enter.
    The file is called **lamma-log.txt**.

## What to send back to Hussam

- Pictures 1, 2 and 3.
- The file `lamma-log.txt`. It is a list of steps ("in the film", "left the room") and
  numbers. It has no film titles, no names and no messages.
- Your answers: Was it smooth in step 3? In full screen? Did Lamma ever close by itself, and
  at which step?

If Lamma closes by itself, it should open again on its own after a few seconds. Please still
tell us, and send the log.

---

## For Hussam: what the numbers mean

| In the picture | Good | Worth a look |
|---|---|---|
| **Decoder** | `graphics card (…)` | `processor`: the film is unpacked the slow way |
| **Shown** | about 24 a second, 0 dropped, late or early under 2 in 100 | dropped going up, or late above 5 in 100 |
| **Window** | under 10 ms each, "asking mpv" under 2 | worst above 40 |
| **Refused** | not there at all | any number: this is what used to close the app |
| **Memory** | about the same in pictures 1 and 3 | growing from one to the next |

If he wants the test version gone: delete the folder. His history and settings are shared by
both versions and stay.

In the log, a line with `CRASH` or `STUCK` is the one to give to Claude, with the ten lines
above it.
