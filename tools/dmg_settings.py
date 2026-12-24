"""dmgbuild settings of the Mac installer window (used by desktop.yml after `cargo tauri build`; dmgbuild -s tools/dmg_settings.py -D app=... -D background=... mzLab out.dmg).

Why not only Tauri's own .dmg: on a CI runner Tauri skips the Finder step that sets the window (it passes --skip-jenkins when CI is set), so the Mac installer
opened as a plain wide window with two small icons. dmgbuild writes the window settings itself, no Finder needed. Sizes and positions match the art of
tools/make_installer_art.py and tauri.conf.json bundle.macOS.dmg.
"""
import os

app = defines["app"]                                  # noqa: F821 (dmgbuild puts `defines` in the namespace)
background = defines["background"]                    # noqa: F821  a .tiff with the 1x and 2x art (tiffutil -cathidpicheck)
name = os.path.basename(app)

format = "ULMO"                                       # lzma, read since macOS 10.15 (the app asks for 11); zlib (UDZO) is about a tenth heavier
files = [app]
symlinks = {"Applications": "/Applications"}
background = background
icon_size = 128
text_size = 13
icon_locations = {name: (180, 190), "Applications": (480, 190)}
window_rect = ((200, 120), (660, 400))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
