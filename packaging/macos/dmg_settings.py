# dmgbuild settings: `dmgbuild -s dmg_settings.py -D app=<MP3Glitch.app> -D bg=<dmg_bg.tiff> -D icon=<MP3Glitch.icns> "MP3Glitch" out.dmg`
app = defines["app"]  # noqa: F821  (injected by dmgbuild)

format = "UDZO"
filesystem = "HFS+"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]  # noqa: F821
background = defines["bg"]  # noqa: F821

show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
window_rect = ((200, 120), (660, 400))
default_view = "icon-view"
icon_size = 128
text_size = 13
arrange_by = None
label_pos = "bottom"
icon_locations = {"MP3Glitch.app": (170, 190), "Applications": (490, 190)}
