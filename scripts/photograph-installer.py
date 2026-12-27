# Walks through the Windows installer on a real Windows desktop, photographs every page, and checks what
# INSTALLERS.md asks. Used by .github/workflows/installer.yml:
#   python scripts/photograph-installer.py <setup.exe> <slow-setup.exe> <pictures folder> <percent>
# The slow one holds the same Lamma many times over, so that all three pictures of the little film have time.
import ctypes, glob, os, subprocess, sys, time
from ctypes import wintypes as w
from PIL import Image, ImageChops, ImageGrab, ImageStat

setup, slow, out, percent = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
u, d = ctypes.windll.user32, ctypes.windll.dwmapi
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
u.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.SetWindowPos.argtypes = [w.HWND, w.HWND] + [ctypes.c_int] * 4 + [w.UINT]
os.makedirs(out, exist_ok=True)
home = os.path.join(os.environ["LOCALAPPDATA"], "Programs", "Lamma Faraway")
link = os.path.join(os.environ["USERPROFILE"], "Desktop", "Lamma Faraway.lnk")
told = os.path.join(os.environ["TEMP"], "told.txt")
wrong = []


def check(what, ok):
    print(("ok    " if ok else "WRONG ") + what, flush=True)
    if not ok:
        wrong.append(what)


def text(h):
    s = ctypes.create_unicode_buffer(600)
    u.SendMessageW(h, 0x000D, 600, ctypes.cast(s, ctypes.c_void_p).value)
    return s.value


def kind(h):
    s = ctypes.create_unicode_buffer(200)
    u.GetClassNameW(h, s, 200)
    return s.value


def listed(parent=None):
    found = []
    each = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)(lambda h, _: found.append(h) or True)
    u.EnumChildWindows(parent, each, 0) if parent else u.EnumWindows(each, 0)
    return [h for h in found if u.IsWindowVisible(h)]


def wait(find, what, seconds=30):
    end = time.time() + seconds
    while time.time() < end:
        got = find()
        if got:
            return got
        time.sleep(0.05)
    ImageGrab.grab().save(f"{out}/{percent}-stuck.png")
    print("on the screen:", [(kind(h), text(h)) for h in listed() if text(h)])
    raise SystemExit(f"never came: {what}")


def window(title, cls=None):
    return lambda: next((h for h in listed() if text(h) == title and (not cls or kind(h) == cls)), None)


def part(win, words):
    return lambda: next((h for h in listed(win) if text(h).replace("&", "") == words), None)


def press(win, words):
    u.PostMessageW(wait(part(win, words), f"the button {words}"), 0x00F5, 0, 0)


def grab(win):
    r = w.RECT()
    d.DwmGetWindowAttribute(w.HWND(win), 9, ctypes.byref(r), ctypes.sizeof(r))
    return ImageGrab.grab((r.left, r.top, r.right, r.bottom))


def middle(page):
    """What is between the title and the controls, small enough to compare quickly."""
    return page.convert("RGB").resize((298, 216)).crop((0, 45, 298, 140))


approved = {os.path.basename(f)[5:-8]: middle(Image.open(f)) for f in glob.glob("packaging/installer/windows/back-*-994.png")}


def scene(shot):
    """Which of the approved pictures is behind this page: the one most like it."""
    here = middle(shot.crop((0, shot.height - round(shot.width * 432 / 596), shot.width, shot.height)))
    return min(approved, key=lambda n: sum(ImageStat.Stat(ImageChops.difference(here, approved[n])).mean))


def photo(win, name, behind=None):
    time.sleep(0.5)
    shot = grab(win)
    shot.save(f"{out}/{percent}-{name}.png")
    if behind:
        # By the picture, not its name: "Nearly full" and "All set" share one.
        check(f"{name}: the picture is {behind}", approved[scene(shot)] == approved[behind])


def start(exe):
    p = subprocess.Popen([exe, f"/LOG={told}"])
    win = wait(window("Set up Lamma Faraway", "TWizardForm"), "the window")
    u.SetWindowPos(win, -1, 60, 40, 0, 0, 1)
    wait(part(win, "Install"), "the first page")
    return p, win


def folder(win, path):
    box = next(h for h in listed(win) if "Edit" in kind(h))
    if path:
        words = ctypes.create_unicode_buffer(path)
        u.SendMessageW(box, 0x000C, 0, ctypes.addressof(words))
        check(f"the folder is typed in: {path}", text(box) == path)
    return text(box)


def ticked(win, words):
    return u.SendMessageW(wait(part(win, words), words), 0x00F0, 0, 0) == 1


def refused(win, path, name, says):
    folder(win, path)
    press(win, "Install")
    wait(part(win, "That didn’t work"), f"the page for: {says}", 15)
    photo(win, name, "error")
    words = [text(h) for h in listed(win)]
    check(f"{name}: says why", any(says in t for t in words))
    check(f"{name}: Back and Close, and no other button", [t for t in words if t.strip("&") in ("Back", "Close", "Install", "Next", "Cancel")].__len__() == 2)
    press(win, "Back")
    wait(part(win, "Ready when you are"), "the first page again", 10)
    time.sleep(0.3)
    check("and the first picture is back", scene(grab(win)) == "ready")


def install(win, name=None):
    """Presses Install and watches the pictures until the last page. Gives the ones seen."""
    titles = {1: "Doors are open", 3: "The llama is late", 5: "Nearly full"}
    press(win, "Install")
    seen, whitest, end = [], 0.0, time.time() + 120
    while True:
        at = time.time()
        shot = grab(win)
        behind = scene(shot)
        if part(win, "All set")():
            break
        if at > end:
            shot.save(f"{out}/{percent}-stuck.png")
            raise SystemExit("the last page never came")
        small = shot.resize((60, 45)).convert("L")
        whitest = max(whitest, sum(1 for p in small.getdata() if p > 225) / (60 * 45))
        if not behind.startswith("copying-"):
            continue
        now = int(behind[-1])
        if not seen or seen[-1][0] != now:
            seen.append((now, at))
        elif name and at - seen[-1][1] > 0.5 and not os.path.exists(f"{out}/{percent}-{name}-{now}.png"):
            shot.save(f"{out}/{percent}-{name}-{now}.png")
            check(f"picture {now} has its own words", titles[now] in [text(h) for h in listed(win)])
    stays = [round(b[1] - a[1], 2) for a, b in zip(seen, seen[1:])]
    print(f"pictures {[s[0] for s in seen]}, each stayed {stays} s, whitest moment {whitest:.0%}")
    check("each picture stays 1.2 seconds", all(s > 1.1 for s in stays))
    check("no white flash", whitest < 0.3)
    failed = [line.strip() for line in open(told, encoding="utf-8", errors="replace") if "No picture" in line]
    check(f"no picture failed to load {failed}", not failed)
    return [s[0] for s in seen]


# The first time: the page, the Cancel question, two folders that will not do, then a whole install.
p, win = start(setup)
photo(win, "ready", "ready")
check("suggests its own folder", folder(win, None) == home)
check("the shortcut is ticked", ticked(win, "Create a desktop shortcut"))
press(win, "Cancel")
box = lambda: next((h for h in listed() if kind(h) == "TTaskDialogForm"), None)
ask = wait(box, "the Cancel question")
photo(ask, "message-cancel")
press(ask, "No")
wait(lambda: not box(), "the question gone")
refused(win, os.environ["LOCKED"] + r"\Lamma Faraway", "error-cannot-write", "Windows didn’t let Lamma write")
refused(win, os.environ["TINY"] + r"\Lamma Faraway", "error-no-room", "There isn’t enough room")
check("nothing left behind", os.listdir(os.environ["LOCKED"]) == [] and not any("tmp" in f for f in os.listdir(os.environ["TINY"] + "\\")))
folder(win, home)
press(win, "Create a desktop shortcut")
time.sleep(0.3)
seen = install(win)
check("too fast for all three: 3 goes first", seen in ([1, 5], [1, 3, 5]))
photo(win, "done", "done")
check("Open Lamma Faraway is ticked", ticked(win, "Open Lamma Faraway"))
press(win, "Finish")
p.wait(60)
check("and it opened", "-- Run entry --" in open(told, encoding="utf-8", errors="replace").read())
check("Lamma is installed", os.path.exists(home + r"\Lamma Faraway.exe"))
check("no shortcut, as asked", not os.path.exists(link))

# Again, over it: the choice is remembered, Lamma open is noticed, a file that will not copy.
p, win = start(setup)
check("remembers that no shortcut was wanted", not ticked(win, "Create a desktop shortcut"))
lamma = subprocess.Popen([home + r"\Lamma Faraway.exe", "-n", "600", "127.0.0.1"], creationflags=0x08000000)
time.sleep(1)
refused(win, home, "error-still-open", "Lamma is still open")
lamma.kill()
lamma.wait()
ctypes.windll.kernel32.CreateFileW.restype = w.HANDLE
held = ctypes.windll.kernel32.CreateFileW(home + r"\Licence.txt", 0x80000000, 0, None, 3, 0, None)
press(win, "Install")
ask = wait(box, "the message about the file", 60)
photo(ask, "message-file")
photo(win, "message-file-window")
ctypes.windll.kernel32.CloseHandle(w.HANDLE(held))
press(ask, "Try again")
wait(part(win, "All set"), "the end after trying again", 60)
press(win, "Open Lamma Faraway")
time.sleep(0.3)
press(win, "Finish")
p.wait(60)
check("unticked, it did not open", "-- Run entry --" not in open(told, encoding="utf-8", errors="replace").read())

# A silent update shows nothing, loads no picture and keeps the choice.
log = os.path.join(os.environ["TEMP"], f"silent-{percent}.txt")
p = subprocess.Popen(f'"{setup}" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG={log}" "/DIR={home}"')
shown = False
while p.poll() is None:
    shown = shown or bool(window("Set up Lamma Faraway", "TWizardForm")())
    time.sleep(0.02)
said = open(log, encoding="utf-8", errors="replace").read()
check("silent: went well", p.returncode == 0)
check("silent: no window", not shown)
check("silent: no picture", "back-" not in said and "No picture" not in said)
check("silent: still no shortcut", not os.path.exists(link))

# The little film, whole, with the shortcut this time.
p, win = start(slow)
press(win, "Create a desktop shortcut")
time.sleep(0.3)
seen = install(win, "copying")
check("the film shows all three, in order", seen == [1, 3, 5])
press(win, "Finish")
p.wait(60)
check("the shortcut is there now", os.path.exists(link))

# Taking Lamma away again, which borrows the dark look.
gone = subprocess.Popen(home + r"\unins000.exe")
ask = wait(window("Lamma Faraway Uninstall"), "the uninstall question")
u.SetWindowPos(ask, -1, 60, 40, 0, 0, 1)
photo(ask, "uninstall")
press(ask, "Yes")
wait(lambda: not os.path.exists(home + r"\Lamma Faraway.exe"), "Lamma gone")
time.sleep(1)
last = window("Lamma Faraway Uninstall")()
if last:
    photo(last, "uninstalled")
    press(last, "OK")
time.sleep(2)

print(f"{len(wrong)} wrong at {percent} %" + "".join("\n  " + x for x in wrong))
sys.exit(1 if wrong else 0)
