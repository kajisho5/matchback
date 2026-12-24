#!/usr/bin/env python3
"""できたアプリを実際に開き、架空の本番を入れて、合わせ終わった答えが正しいかを確かめる。

使い方: tests/app/run.py アプリの実行ファイル 素材のフォルダ（TESTSHOW と カメラ素材 が入っている所） 画面写真の置き場所

素材は、アイコンに落としたときと同じように渡す。答えは、アプリの保存場所にできる控えを読む。
"""
import subprocess
import sys
import time
from pathlib import Path

from common import NAMES, answers, keep_log, picture, speak, w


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
    # クロックのずれは、あとで1フレームずつ詰めて直す。ここでは直す前の位置を見ている
    return f"{worst}フレームずれている" if worst > 1 else None


def menu(to):
    """Macの画面上端のメニューを開いて撮る。見た目を見るためだけなので、開けなくても先へ進む"""
    script = 'tell application "System Events" to tell process "matchback" to click menu bar item 3 of menu bar 1'
    got = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=60)
    print("メニュー:", (got.stdout + got.stderr).strip())
    time.sleep(1)
    picture(to)


def main():
    app, media, shots = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
    speak("ja")
    t = time.time()
    p = subprocess.Popen([str(app), str(media / w.SHOW), str(media / "カメラ素材")])
    try:
        time.sleep(12)
        picture(shots / "1_同期している間.png")
        while time.time() - t < 900:
            if p.poll() is not None:
                sys.exit(f"アプリが途中で終わりました（{p.returncode}）")
            got = answers()
            if NAMES <= got.keys():
                break
            time.sleep(1)
        else:
            sys.exit(f"15分たっても終わりません。終わった素材：{sorted(answers())}")
        print(f"{len(NAMES)}本を合わせ終わるまで {time.time() - t:.0f}秒")
        time.sleep(6)
        picture(shots / "2_そろったとき.png")
        if sys.platform == "darwin":
            menu(shots / "2_メニュー.png")
    finally:
        keep_log(shots / "1_log.txt")
        p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
    bad = {n: x for n in sorted(NAMES) if (x := wrong(n, answers()[n]))}
    for n in sorted(NAMES):
        print("×" if n in bad else "○", n, bad.get(n, ""))
    sys.exit(1 if bad else 0)


main()
