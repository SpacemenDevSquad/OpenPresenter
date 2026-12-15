# How the OpenPresenter disk image looks when opened (ADR-0017): read by
# dmgbuild, which build-app.sh runs as
#
#   dmgbuild -s dmg-settings.py -D app=PATH -D background=TIFF \
#       -D volume_icon=ICNS OpenPresenter OUTPUT.dmg
#
# The positions match the boxes, pills and arrow drawn in background.svg.
# `defines` is given by dmgbuild.

import os

app = defines["app"]  # noqa: F821 (given by dmgbuild)
app_name = os.path.basename(app)

# LZMA: the smallest download; opens on macOS 10.15 and later (ADR-0017).
format = "ULMO"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines["volume_icon"]  # noqa: F821
background = defines["background"]  # noqa: F821

# The window: just the picture, no toolbar, sidebar or status bar.
window_rect = ((200, 120), (720, 440))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
include_icon_view_settings = True

icon_size = 128
text_size = 12
arrange_by = None
label_pos = "bottom"
icon_locations = {
    app_name: (190, 212),
    "Applications": (530, 212),
}
# No hide_extensions: it marks the app with Finder data, which breaks
# its signature (codesign: "detritus not allowed"). Finder hides ".app"
# anyway.
