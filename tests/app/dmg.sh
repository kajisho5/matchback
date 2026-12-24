#!/bin/bash
# できた .app でdmgを作り、窓の見た目を、明るい画面と暗い画面で撮る。署名と公証は、リリースのときに kajisho5/runway が行う
# 使い方: tests/app/dmg.sh matchback.app 画面写真の置き場所
set -euo pipefail
app="$1" shots="$2"
work=$(mktemp -d)
mkdir -p "$work/stage" "$shots"
ditto "$app" "$work/stage/matchback.app"
python3 -m venv "$work/venv"
"$work/venv/bin/pip" install -q "dmgbuild[badge_icons]==1.6.7"
"$work/venv/bin/dmgbuild" -s installer/settings.py -D stage="$work/stage" matchback "$work/matchback.dmg"
ls -la "$work/matchback.dmg"
osascript -e 'tell application "matchback" to quit' >/dev/null 2>&1 || true
for look in Light Dark; do
  osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $([ "$look" = Dark ] && echo true || echo false)"
  sleep 3
  hdiutil attach -nobrowse "$work/matchback.dmg" >/dev/null
  open /Volumes/matchback
  sleep 5
  screencapture -x "$shots/dmg_${look}.png"
  hdiutil detach /Volumes/matchback -force >/dev/null
done
osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to false'
# 同じ写真なら、画面の明るさが切り替わっていない
if cmp -s "$shots/dmg_Light.png" "$shots/dmg_Dark.png"; then echo "暗い画面に切り替わらなかった" >&2; exit 1; fi
