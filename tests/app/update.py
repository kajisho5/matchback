#!/usr/bin/env python3
"""自動アップデートで本当に入れ替わり、入れてあった素材が戻るかを確かめる。

使い方: tests/app/update.py 古いアプリ 新しいバージョンのファイル バージョン 素材のフォルダ 画面写真の置き場所

古いアプリは old.json を足して作った物（Macは .app、Windowsは setup.exe）。
新しいバージョンのファイルは、アップデート用の物（Macは .app.tar.gz、Windowsは setup.exe）。となりに .sig があること。

1. 古いアプリを入れて開き、架空の本番を合わせさせる
2. 合わせ終わったら、新しいバージョンがあると教える。古いアプリが自分で入れ替えて開き直す
3. 控えを消しておくので、もう一度合わせ終われば、新しいアプリが素材を開き直したと分かる
"""
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from common import NAMES, answers, data_dir, picture, w

PORT = 8123
MAC = sys.platform == "darwin"
if MAC:
    HOME = Path("/Applications/matchback.app")
    EXE = HOME / "Contents/MacOS/matchback"
    KEYS = ["darwin-aarch64", "darwin-x86_64"]
else:
    HOME = Path(os.environ.get("LOCALAPPDATA", "")) / "matchback"
    EXE = HOME / "matchback.exe"
    KEYS = ["windows-x86_64"]


def installed():
    """いま入っているバージョン"""
    if MAC:
        c = ["defaults", "read", str(HOME / "Contents/Info"), "CFBundleShortVersionString"]
    else:
        c = ["powershell", "-NoProfile", "-Command", f"(Get-Item '{EXE}').VersionInfo.ProductVersion"]
    return subprocess.run(c, capture_output=True, text=True).stdout.strip()


def running():
    """動いているアプリの番号"""
    if MAC:
        out = subprocess.run(["pgrep", "-f", str(EXE)], capture_output=True, text=True).stdout.split()
    else:
        out = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-Process matchback -ErrorAction SilentlyContinue).Id"], capture_output=True, text=True).stdout.split()
    return {int(x) for x in out}


def wait(what, ok, limit):
    t = time.time()
    while not ok():
        if time.time() - t > limit:
            picture(SHOTS / "止まったとき.png")
            sys.exit(f"{limit}秒待っても進みません：{what}")
        time.sleep(1)
    print(f"{what}：{time.time() - t:.0f}秒", flush=True)


OLD, NEW, VERSION, MEDIA, SHOTS = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3], Path(sys.argv[4]).resolve(), Path(sys.argv[5]).resolve()
matched, asked = threading.Event(), []


class Shop(BaseHTTPRequestHandler):
    """新しいバージョンを配る所の代わり"""

    def do_GET(self):
        asked.append(self.path)
        if self.path == "/latest.json":
            matched.wait()
            it = {"signature": Path(f"{NEW}.sig").read_text().strip(), "url": f"http://127.0.0.1:{PORT}/{NEW.name}"}
            body = json.dumps({"version": VERSION, "platforms": {k: it for k in KEYS}}).encode()
        else:
            shutil.rmtree(data_dir() / "results")
            body = NEW.read_bytes()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", PORT), Shop).serve_forever, daemon=True).start()
shutil.rmtree(data_dir(), ignore_errors=True)
if MAC:
    shutil.rmtree(HOME, ignore_errors=True)
    subprocess.run(["ditto", str(OLD), str(HOME)], check=True)
else:
    subprocess.run([str(OLD), "/S"], check=True)
before = installed()
print("はじめ", before, flush=True)
assert before != VERSION, "古いアプリのバージョンが、新しい物と同じです"

subprocess.Popen([str(EXE), str(MEDIA / w.SHOW), str(MEDIA / "カメラ素材")], env=os.environ | {"MATCHBACK_UPDATE_NOW": "1"})
wait("古いアプリが合わせ終わるまで", lambda: NAMES <= answers().keys(), 600)
first = running()
picture(SHOTS / "3_入れ替える前.png")
matched.set()
wait("入れ替わるまで", lambda: installed() == VERSION, 180)
wait("開き直すまで", lambda: running() - first, 60)
wait("新しいアプリが、同じ素材を合わせ終わるまで", lambda: NAMES <= answers().keys(), 600)
time.sleep(5)
picture(SHOTS / "4_入れ替わったあと.png")
print("おわり", installed(), "動いているか", bool(running()), "聞かれた物", asked)
assert running() and not first & running(), "古いアプリが残っているか、新しいアプリが動いていません"
for p in running():
    subprocess.run(["kill", str(p)] if MAC else ["taskkill", "/F", "/PID", str(p)], check=False)
