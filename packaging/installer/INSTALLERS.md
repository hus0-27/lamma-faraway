# Lamma's two installer windows

For Claude Code. Hussam chose and approved this design on 26 December 2026. The pictures are final: do not
redraw, recolour or crop them. Build both windows, then show him real screenshots before anything goes to `main`.

Put this folder at `packaging/installer/`. `preview/` shows how every page must look when it is done.

What was checked and what was not: the pictures were rendered and looked at. **Nothing here has been run on a
Mac or on Windows.** Code below is a starting point, and every "test this" is a real open question.

| Folder | What it is |
|---|---|
| `mac/` | The picture behind the Mac window, at 1x and 2x |
| `windows/` | One picture per page, each at 1988 x 1440 and 994 x 720, and the corner picture |
| `preview/` | The approved pages, with icons and controls. For comparing only |
| `source/` | What draws the pictures. `python3 final.py` makes them all again |

## 1. Mac

`mac-background.png` (720 x 544) and `mac-background@2x.png` (1440 x 1088). The words and the steps are part
of the picture. The three icons and their names are not.

| Thing | Value |
|---|---|
| Window | 720 x 480 points. The picture is 64 points taller, in case the window is |
| Icon size | 128 |
| Name size | 13, below the icon |
| Lamma Faraway | centre at 104, 170 |
| Applications | centre at 616, 170 |
| Read me first | centre at 632, 365 (it was 640: Finder then shows scroll bars on Macs that always show them) |

Positions are icon centres, from the top left of the window's content. Hide the toolbar, the sidebar, the path bar
and the status bar. Hide the extensions, so the names read "Lamma Faraway" and "Read me first".

`scripts/make-mac-app.sh` makes the .dmg with a plain `hdiutil create`, which cannot set any of this. `dmgbuild`
(from pip) can, without opening Finder, so it also works on GitHub. It finds the `@2x` file by itself when it sits
next to the first one.

```python
# packaging/installer/dmg-settings.py
# dmgbuild -s packaging/installer/dmg-settings.py -D app="$APP" "Lamma Faraway" "$DMG"
app = defines["app"]
files = [app, ("packaging/mac-readme.txt", "Read me first.txt")]
symlinks = {"Applications": "/Applications"}
hide_extensions = ["Lamma Faraway.app", "Read me first.txt"]
background = "packaging/installer/mac/mac-background.png"
window_rect = ((200, 200), (720, 480))
default_view = "icon-view"
show_toolbar = show_sidebar = show_pathbar = show_status_bar = show_tab_view = False
arrange_by = None
icon_size = 128
text_size = 13
label_pos = "bottom"
icon_locations = {
    "Lamma Faraway.app": (104, 170),
    "Applications": (616, 170),
    "Read me first.txt": (632, 365),
}
format = "UDZO"
```

Test this:

- Open the .dmg on his Mac in light and in dark mode. Each name must sit on the carpet or on the stone block.
- `window_rect` may count the title bar. If the bottom of step 1 is cut, make the height 508. **It does: 508.**
- The app updates itself from the .dmg (`core/src/updates.rs`). Check that it still finds the app inside.
- `mac-readme.txt` is for the "is damaged" case. Its steps already match the picture.

## 2. Windows

Inno Setup 6.7. Keep the `AppId`, and keep silent updates silent: they never show any of this.

### Look

```ini
WizardStyle=modern dark hidebevels
WizardBackColor=#0E0D12
WizardBackImageFile=installer\windows\back-ready-994.png,installer\windows\back-ready.png
WizardBackImageOpacity=255
WizardSmallImageFile=installer\windows\corner.png
```

| Colour | Where |
|---|---|
| #0E0D12 | behind everything |
| #24212B, border #423D4C | ordinary buttons |
| #16131C | the folder box |
| #F2EBDD | titles, text, the filled part of the bar |
| #CFC8D8 | the line under a title |
| #34303C | the empty part of the bar |
| #FFB547 with #16131C words | only the main button: Install, Finish, Back on the error page |

Inno's dark style ignores most colours set from code. Amber buttons and a cream bar probably need a style file of
our own (`WizardStyleFile`). If that is more than small work, stop and ask him: plain dark buttons are fine, a
drawn fake button is not.

### Where things sit

On a page of 596 x 432, the size at 100 %. Scale with `ScaleX` and `ScaleY`.

| Thing | Left | Top | Width | Height |
|---|---|---|---|---|
| Title, 20 px semibold | 24 | 16 | 440 | 26 |
| Line under it, 14 px | 24 | 44 | 440 | 20 |
| Corner picture | 518 | 14 | 58 | 58 |
| Ready: "Lamma will live here", 13 px | 24 | 286 | 300 | 18 |
| Ready: folder box | 24 | 307 | 448 | 28 |
| Ready: Change | 480 | 307 | 92 | 28 |
| Ready: checkbox | 24 | 348 | 400 | 20 |
| Copying: bar | 24 | 372 | 548 | 5, or the thinnest that looks right |
| Done: checkbox | 24 | 352 | 400 | 20 |
| Error: text, 14 px, 20 px lines | 24 | 98 | 318 | 220 |
| Buttons | 480 for the last, 380 for the one before | 392 | 92 | 28 |

Hide the usual labels these replace, such as the file name while copying.

### Pages and words

Window title: `Set up Lamma Faraway`

| Page | Picture | Title | Line |
|---|---|---|---|
| Ready | `back-ready` | Ready when you are | One click, and the bear lets everyone in. |
| Copying 1 | `back-copying-1` | Doors are open | Everyone’s on the list. Even the popcorn. |
| Copying 2 | `back-copying-2` | Finding everyone a seat | Bring your own chair. |
| Copying 3 | `back-copying-3` | The llama is late | Sorry. Excuse me. Sorry. |
| Copying 4 | `back-copying-4` | Everyone’s watching | Don’t tell them it’s only a progress bar. |
| Copying 5 | `back-copying-5` | Nearly full | The ghost didn’t use the door. |
| Copying 6 | `back-copying-6` | Lights down | Phones away, please. Android can stay. |
| Done | `back-done` | All set | We saved you a seat. Bring someone along. |
| Error | `back-error` | That didn’t work | The llama tripped on a cable. Nothing was installed. |

**Ready** is one page. It has the folder, `Change`, a ticked `Create a desktop shortcut`, `Install` and `Cancel`.
Use the folder page for it and skip the tasks page and Inno's own Ready page. Put the checkbox on it and pass its
state to the real task with `WizardSelectTasks`. Keep the `[Tasks]` entry, or a silent update forgets what the
person chose and may add a shortcut they did not want.

**Done** has a ticked `Open Lamma Faraway` and `Finish`.

**Error** is Inno's "Preparing to install" page, shown when `PrepareToInstall` returns a text. That happens before
any file is copied, so "Nothing was installed" is true. Buttons: `Back` and `Close`. Test this: whether Back can be
pressed there (**it can**). If not, use `Close` alone and change the words to "Close this, open it again and pick another
folder." Reasons to check for, and the text for each:

- Cannot write to the folder: `Windows didn’t let Lamma write to the folder you chose.` Then the steps
  `1 Press Back.` `2 Pick another folder, or keep the one we suggest.` `3 Press Install again.`
- Disk full: `There isn’t enough room on this disk. Free some space, or press Back and pick another disk.`
- Lamma is running: `Lamma is still open. Close it, press Back, then Install.`

Each ends with `Still stuck? Write to contact@hesoken.com.`

**Small messages**

| When | Title | Text | Buttons |
|---|---|---|---|
| Cancel | Leave before the film? | Lamma isn’t installed yet. You can start again any time. | Yes, No |
| A file will not copy | One file wouldn’t copy | An antivirus may be holding it. Wait a moment, then try again. | Try again, Skip this file (not recommended), Stop installing |

### The little film

The picture follows the bar: picture = whole part of (progress x 6), from 1 to 6. **Each one stays at least 1.2
seconds.** When the next is due too early, wait. When several are due, jump to the newest. An install of three
seconds then shows 1, 3 and 5, and never flickers. Never slow the install down to show more.

```pascal
function GetTickCount: DWORD; external 'GetTickCount@kernel32.dll stdcall';

var
  Shown: Integer;
  ShownAt: DWORD;

procedure SetPicture(const Name: String);
var
  Pics: TArrayOfGraphic;
begin
  SetLength(Pics, 2);
  Pics[0] := TPngImage.Create;
  Pics[1] := TPngImage.Create;
  try
    ExtractTemporaryFile(Name + '-994.png');
    ExtractTemporaryFile(Name + '.png');
    Pics[0].LoadFromFile(ExpandConstant('{tmp}\' + Name + '-994.png'));
    Pics[1].LoadFromFile(ExpandConstant('{tmp}\' + Name + '.png'));
    WizardSetBackImage(Pics, True, True, 255);
  finally
    Pics[1].Free;
    Pics[0].Free;
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  Want: Integer;
begin
  if WizardSilent or (MaxProgress <= 0) then Exit;
  { Wrong: "/" drops what is left over here, so this stays 1 until the end. See packaging/windows.iss. }
  Want := Trunc(CurProgress / MaxProgress * 6) + 1;
  if Want > 6 then Want := 6;
  if (Want > Shown) and ((Shown = 0) or (GetTickCount - ShownAt >= 1200)) then begin
    SetPicture('back-copying-' + IntToStr(Want));
    { set the title and the line for this picture here }
    Shown := Want;
    ShownAt := GetTickCount;
  end;
end;
```

List the pictures first in `[Files]`, with `Flags: dontcopy noencryption`. With solid compression, a picture listed
last means unpacking everything before it, and the window would freeze.

A picture that fails to load must never stop an install: catch it, log it, carry on.

Test this on a real Windows PC, at 100 % and 150 % or more:

- The words stay readable and nothing overlaps at both sizes.
- The pictures change without a white flash. If there is one, load all six before copying starts.
- With `/VERYSILENT`, no picture is loaded and the update works as before.
- The installer grows by about 5 MB for the pictures.

## 3. The download page

One line beside the Windows button, because Windows' blue warning comes before our window:

> Windows hasn’t met Lamma yet. Press More info, then Run anyway.

## 4. Changing the pictures later

The scenes are drawn from `source/f/` (characters, 256 x 256) and `source/a/` (site paintings, houses, logo). If
the characters are ever made again, replace the files in `source/f/` under the same names and run:

```
pip install playwright pillow imagequant
cd packaging/installer/source && python3 final.py ..
```

It needs Chrome, and writes `mac/` and `windows/` again. The words on the Mac picture are in `full.py`.
