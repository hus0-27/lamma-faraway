# How the window of the .dmg looks (see INSTALLERS.md). Used by scripts/make-mac-app.sh:
#   dmgbuild -s packaging/installer/dmg-settings.py -D app="$APP" "Lamma Faraway" "$DMG"
app = defines["app"]
files = [app, ("packaging/mac-readme.txt", "Read me first.txt")]
symlinks = {"Applications": "/Applications"}
hide_extensions = ["Lamma Faraway.app", "Read me first.txt"]
# The @2x picture beside it is found by itself.
background = "packaging/installer/mac/mac-background.png"
# 480 for the picture and 28 for the title bar, which macOS counts too.
window_rect = ((200, 200), (720, int(defines.get("height", 508))))
default_view = "icon-view"
show_toolbar = show_sidebar = show_pathbar = show_status_bar = show_tab_view = False
arrange_by = None
grid_spacing = 1
icon_size = 128
text_size = 13
label_pos = "bottom"
icon_locations = {
    "Lamma Faraway.app": (104, 170),
    "Applications": (616, 170),
    "Read me first.txt": (640, 365),
}
format = "UDZO"
