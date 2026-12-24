"""アプリの試験で使い回す物。"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "show"))
import world as w  # noqa: E402

ID = "io.github.kajisho5.matchback"
NAMES = {f[0] for c in w.CAMS.values() for f in c["files"]}


def data_dir() -> Path:
    if sys.platform == "darwin":
        return Path.home() / "Library/Application Support" / ID
    if sys.platform == "win32":
        return Path(os.environ["LOCALAPPDATA"]) / ID
    return Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / ID


def speak(lang: str):
    """画面の言葉を決めておく。何もしなければ、パソコンの言葉になる"""
    data_dir().mkdir(parents=True, exist_ok=True)
    (data_dir() / "settings.json").write_text(json.dumps({"lang": lang, "check": True}))


def keep_log(to: Path):
    """アプリのログを、画面写真と一緒に残す"""
    log = data_dir() / "matchback.log"
    if log.exists():
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_bytes(log.read_bytes())


def answers():
    """アプリの控えにある、素材ごとの答え"""
    for f in (data_dir() / "results").glob("*.json"):
        try:
            return {Path(p.replace("\\", "/")).name: e["found"] for p, e in json.loads(f.read_text(encoding="utf-8"))["files"].items()}
        except (OSError, ValueError):
            pass
    return {}


def picture(to: Path):
    """いまの画面を撮る"""
    to.parent.mkdir(parents=True, exist_ok=True)
    if sys.platform == "darwin":
        subprocess.run(["screencapture", "-x", str(to)], check=False)
    elif sys.platform == "win32":
        code = ("Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;"
                "$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;$g=[System.Drawing.Graphics]::FromImage($i);"
                f"$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size);$i.Save('{to}')")
        subprocess.run(["powershell", "-NoProfile", "-Command", code], check=False)
    else:
        subprocess.run(["import", "-window", "root", str(to)], check=False)
