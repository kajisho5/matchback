#!/usr/bin/env python3
"""できたアプリを実際に開き、架空の本番を入れて、合わせ終わった答えが正しいかを確かめる。

使い方: tests/app/run.py アプリの実行ファイル 素材のフォルダ（TESTSHOW と カメラ素材 が入っている所） 画面写真の置き場所

素材は、アイコンに落としたときと同じように渡す。答えは、アプリの保存場所にできる控えを読む。
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "show"))
import world as w  # noqa: E402

ID = "io.github.kajisho5.matchback"


def data_dir() -> Path:
    if sys.platform == "darwin":
        return Path.home() / "Library/Application Support" / ID
    if sys.platform == "win32":
        return Path(os.environ["LOCALAPPDATA"]) / ID
    return Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / ID


def answers():
    for f in (data_dir() / "results").glob("*.json"):
        try:
            return {Path(p.replace("\\", "/")).name: e["found"] for p, e in json.loads(f.read_text(encoding="utf-8"))["files"].items()}
        except (OSError, ValueError):
            pass
    return {}


def wrong(name, f):
    cam = next(c for c, v in w.CAMS.items() if any(x[0] == name for x in v["files"]))
    if f["camera"] != cam or f["status"] != "matched":
        return f"カメラ{f['camera']} {f['status']}（正解はカメラ{cam}）"
    first, last = next((a, b) for n, a, b in w.recorded(cam) if n == name)
    half = 2 if w.CAMS[cam]["half"] else 1
    fps = w.F / half
    worst = 0
    for k in range(0, w.N, 20):
        t = w.seen(cam, k)
        if first <= t < last:
            s = k / w.F
            i = int((s + f["lag"] + f["slope"] * s) * fps + 1e-6)
            worst = max(worst, abs(i - (t - first) // half))
    # 時計のずれは、あとで1コマずつ詰めて直す。ここでは直す前の位置を見ている
    return f"{worst}コマずれている" if worst > 1 else None


def picture(to: Path):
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


def main():
    app, media, shots = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
    names = {f[0] for c in w.CAMS.values() for f in c["files"]}
    t = time.time()
    p = subprocess.Popen([str(app), str(media / w.SHOW), str(media / "カメラ素材")])
    try:
        time.sleep(12)
        picture(shots / "1_合わせている間.png")
        while time.time() - t < 900:
            if p.poll() is not None:
                sys.exit(f"アプリが途中で終わりました（{p.returncode}）")
            got = answers()
            if names <= got.keys():
                break
            time.sleep(1)
        else:
            sys.exit(f"15分たっても終わりません。終わった素材：{sorted(answers())}")
        print(f"{len(names)}本を合わせ終わるまで {time.time() - t:.0f}秒")
        time.sleep(6)
        picture(shots / "2_そろったとき.png")
    finally:
        p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
    bad = {n: x for n in sorted(names) if (x := wrong(n, answers()[n]))}
    for n in sorted(names):
        print("×" if n in bad else "○", n, bad.get(n, ""))
    sys.exit(1 if bad else 0)


main()
