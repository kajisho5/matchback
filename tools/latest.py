#!/usr/bin/env python3
"""アプリが新しいバージョンを知るためのファイル（updater/latest.json）を書く。

使い方: tools/latest.py バージョン リリースに付けるファイルのフォルダ
署名（.sig）がそろっている物だけを載せる。
"""
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

version, dist = sys.argv[1], Path(sys.argv[2])
base = f"https://github.com/kajisho5/matchback/releases/download/v{version}"
mac = f"matchback_{version}_macos.app.tar.gz"
files = {"darwin-aarch64": mac, "darwin-x86_64": mac, "windows-x86_64": f"matchback_{version}_x64-setup.exe"}
platforms = {}
for key, name in files.items():
    sig = dist / f"{name}.sig"
    if (dist / name).is_file() and sig.is_file():
        platforms[key] = {"signature": sig.read_text().strip(), "url": f"{base}/{name}"}
if set(platforms) != set(files):
    sys.exit(f"そろっていません：{sorted(set(files) - set(platforms))}")
out = {"version": version, "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "platforms": platforms}
to = Path(__file__).resolve().parent.parent / "updater" / "latest.json"
to.parent.mkdir(exist_ok=True)
to.write_text(json.dumps(out, indent=2) + "\n")
print(to.read_text())
