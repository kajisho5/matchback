# Macで配る .dmg の窓。背景は brand/make.py が書く。
#
#   dmgbuild -s installer/settings.py -D stage=<matchback.app の入ったフォルダ> matchback matchback.dmg
#
# リリースのときは、kajisho5/runway の mac-notarize.yml が、署名した .app をフォルダに集めてから呼ぶ。
import inspect
import os

here = os.path.dirname(os.path.abspath(inspect.currentframe().f_code.co_filename))
stage = defines["stage"]  # noqa: F821  dmgbuild が渡す

files = [os.path.join(stage, "matchback.app")]
symlinks = {"Applications": "/Applications"}
icon_locations = {"matchback.app": (170, 184), "Applications": (490, 184)}

background = os.path.join(here, "background.png")
badge_icon = os.path.join(here, "..", "src-tauri", "icons", "icon.icns")
# 中身は660×400。残りは窓の題名の分
window_rect = ((240, 160), (660, 428))
default_view = "icon-view"
icon_size = 112
text_size = 13
label_pos = "bottom"
arrange_by = None
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
show_item_info = show_icon_preview = False

format = "ULFO"  # LZFSE。macOS 10.11以降
filesystem = "HFS+"
