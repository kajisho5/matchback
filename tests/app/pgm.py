#!/usr/bin/env python3
"""できたアプリに、PGM収録だけを渡して、カットを正しく見つけるかを確かめる。

使い方: tests/app/pgm.py アプリの実行ファイル 素材のフォルダ 画面写真の置き場所

run.py のあとに動かす。答えは、アプリの保存場所にできる控えを読む。
"""
import json
import subprocess
import sys
import time
from pathlib import Path

from common import data_dir, keep_log, picture, speak, w


def cuts():
    """控えにある、見つけたカット。(始まり, 終わり, 素材の名前)"""
    for f in (data_dir() / "results").glob("*.json"):
        try:
            all_ = json.loads(f.read_text(encoding="utf-8")).get("cuts") or []
        except (OSError, ValueError):
            continue
        if all_:
            return [(t["start"], t["end"], Path(t["path"].replace("\\", "/")).name if t["path"] else None) for t in all_[-1]["takes"]]
    return []


def main():
    app, media, shots = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
    speak("ja")
    t = time.time()
    p = subprocess.Popen([str(app), f"--pgm={media / w.SHOW / (w.SHOW + ' 01.mp4')}", str(media / "カメラ素材")])
    try:
        while not cuts():
            if p.poll() is not None:
                sys.exit(f"アプリが途中で終わりました（{p.returncode}）")
            if time.time() - t > 900:
                sys.exit("15分たっても終わりません")
            time.sleep(1)
        print(f"カットを見つけ終わるまで {time.time() - t:.0f}秒")
        time.sleep(6)
        picture(shots / "3_PGM収録だけ.png")
    finally:
        keep_log(shots / "3_log.txt")
        p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
    owner = {f[0]: c for c, v in w.CAMS.items() for f in v["files"]}
    air, got = w.on_air(), cuts()
    wrong = sum(owner[n] not in air[k][:2] for a, b, n in got if n for k in range(a, b))
    starts = {a for a, _, _ in got}
    lost = [e[0] for e in w.EVENTS if e[1] == "cut" and e[0] not in starts]
    print(f"違うカメラ {wrong}フレーム、見つからなかったカット {lost}")
    sys.exit(1 if wrong or lost else 0)


main()
