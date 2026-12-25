# Layout of the disk image window, read by dmgbuild.
app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = app + "/Contents/Resources/dynmac.icns"
background = defines["background"]
window_rect = ((200, 160), (640, 398))  # 370 points of picture under a 28 point title bar
icon_size = 112
text_size = 13
icon_locations = {"dynmac.app": (165, 212), "Applications": (475, 212)}
