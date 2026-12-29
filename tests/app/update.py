#!/usr/bin/env python3
"""自動アップデートで本当に入れ替わり、入れてあった素材が戻るかを確かめる。

使い方: tests/app/update.py 古いアプリ 新しいバージョンのファイル バージョン 素材のフォルダ 画面写真の置き場所

古いアプリは old.json を足して作った物（Macは .app、Windowsは setup.exe）。
新しいバージョンのファイルは、アップデート用の物（Macは .app.tar.gz、Windowsは setup.exe）。となりに .sig があること。

1. 古いアプリを入れて開き、架空の本番を合わせさせる
2. 合わせ終わったら、新しいバージョンがあると教える。古いアプリが自分で入れ替えて開き直す
3. 控えを消しておくので、もう一度合わせ終われば、新しいアプリが素材を開き直したと分かる
4. プロジェクトファイルをダブルクリックしたのと同じように開き、アプリが立ち上がって合わせ始めるかを見る
5. Windowsでは、アンインストールして、ファイルが残らないかを見る

Macでは先に読み取り専用のdmgから起動し、更新ファイルを取りに行かずに案内するかも確かめる。
Windowsでは、インストールとアンインストールの画面も1枚ずつ撮る。
"""
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from common import NAMES, answers, data_dir, keep_log, picture, w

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


def setup(exe, name, finish, *args):
    """インストールの画面を、「次へ」で進めながら1枚ずつ撮る。finish でなければ、最後まで進めずにやめる"""
    import ctypes
    from ctypes import wintypes

    user = ctypes.windll.user32
    p = subprocess.Popen([str(exe), *args])

    def window():
        """いま出ている、このインストーラーの窓"""
        found = []

        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def see(h, _):
            pid, kind = wintypes.DWORD(), ctypes.create_unicode_buffer(64)
            user.GetWindowThreadProcessId(h, ctypes.byref(pid))
            user.GetClassNameW(h, kind, 64)
            if pid.value == p.pid and kind.value == "#32770" and user.IsWindowVisible(h):
                found.append(h)
            return True

        user.EnumWindows(see, 0)
        return found[0] if found else None

    t = time.time()
    while not window() and time.time() - t < 60:
        time.sleep(0.5)
    last = None
    for page in range(1, 12):
        time.sleep(2.5)
        h = window()
        if h is None:
            break
        user.SetWindowPos(h, -1, 60, 60, 0, 0, 0x0001)  # いちばん手前に出す
        time.sleep(0.5)
        to = SHOTS / f"setup_{name}_{page}.png"
        picture(to)
        # ファイルを入れている間は「次へ」が押せないので、同じ画面になる。続けて同じなら残さない
        now = to.read_bytes()
        if now == last:
            to.unlink()
        last = now
        if not finish and page == 4:
            user.PostMessageW(h, 0x0111, 2, 0)  # キャンセル
            time.sleep(1)
            if q := window():
                user.PostMessageW(q, 0x0111, 6, 0)  # 「中止しますか」に、はい
            break
        if user.IsWindowEnabled(wintypes.HWND(user.GetDlgItem(wintypes.HWND(h), 1))):
            user.PostMessageW(h, 0x0111, 1, 0)  # 次へ
    try:
        p.wait(120)
    except subprocess.TimeoutExpired:
        p.kill()


def wait(what, ok, limit):
    t = time.time()
    while not ok():
        if time.time() - t > limit:
            picture(SHOTS / "止まったとき.png")
            sys.exit(f"{limit}秒待っても進みません：{what}")
        time.sleep(1)
    print(f"{what}：{time.time() - t:.0f}秒", flush=True)


def close():
    for p in running():
        subprocess.run(["kill", str(p)] if MAC else ["taskkill", "/F", "/PID", str(p)], check=False)
    time.sleep(2)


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


def check_disk_image(advice):
    """読み取り専用のディスクイメージで、確認だけ行いダウンロード前に止まるか。"""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        stage, image = root / "stage", root / "test.dmg"
        stage.mkdir()
        subprocess.run(["ditto", OLD, stage / "matchback.app"], check=True)
        subprocess.run(["hdiutil", "create", "-srcfolder", stage, "-format", "UDRO", "-volname", "matchback", image], check=True)
        # /var のようにシンボリックリンクを含む起動パスを避け、通常のマウント先を使う。
        mounted = subprocess.check_output(["hdiutil", "attach", "-readonly", "-nobrowse", "-plist", image])
        mount = next(Path(v["mount-point"]) for v in plistlib.loads(mounted)["system-entities"] if "mount-point" in v)
        try:
            exe = mount / "matchback.app/Contents/MacOS/matchback"
            assert os.statvfs(exe).f_flag & os.ST_RDONLY
            log = data_dir() / "matchback.log"
            app = subprocess.Popen([exe, "-AppleLanguages", "(ja)"], env=os.environ | {"MATCHBACK_UPDATE_NOW": "1"})
            try:
                wait("更新の確認が届くまで", lambda: bool(asked), 60)
                matched.set()
                wait("読み取り専用の案内が出るまで", lambda: log.exists() and
                     f"update: read-only app volume, advice={advice}" in log.read_text(encoding="utf-8"), 60)
                time.sleep(2)
                picture(SHOTS / f"2_読み取り専用_{advice}.png")
                assert app.poll() is None, "アプリが終了しました"
                assert asked == ["/latest.json"], f"読み取り専用で更新ファイルを要求しました：{asked}"
                assert not (data_dir() / "reopen.json").exists()
                print("読み取り専用のdmgでは確認のみ", advice, asked, flush=True)
            finally:
                print("起動場所", exe, "聞かれた物", asked, "終了コード", app.poll(), flush=True)
                keep_log(SHOTS / f"2_log_{advice}.txt")
                app.terminate()
                app.wait(timeout=15)
                matched.clear()
                asked.clear()
        finally:
            subprocess.run(["hdiutil", "detach", mount], check=True)


shutil.rmtree(data_dir(), ignore_errors=True)
if MAC:
    shutil.rmtree(HOME, ignore_errors=True)
else:
    setup(OLD, "ja", True)
    time.sleep(3)
# 最後の画面の「実行する」で開いた分は、いったん閉じる
close()

# インストーラーが開いた分の問い合わせは数えず、試験する起動だけを受け付ける
threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", PORT), Shop).serve_forever, daemon=True).start()
if MAC:
    check_disk_image("Copy")
    subprocess.run(["ditto", str(OLD), str(HOME)], check=True)
    check_disk_image("Open")
before = installed()
print("はじめ", before, flush=True)
assert before and before != VERSION, "古いアプリが入っていないか、バージョンが新しい物と同じです"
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
assert asked == ["/latest.json", f"/{NEW.name}"], f"更新の確認とダウンロードは1回ずつのはずです：{asked}"
assert running() and not first & running(), "古いアプリが残っているか、新しいアプリが動いていません"
keep_log(SHOTS / "4_log.txt")
close()

# プロジェクトファイルを、別の名前のフォルダに置いて開く。場所は、プロジェクトファイルから見た書き方だけを頼りに見つけさせる
shutil.rmtree(data_dir() / "results", ignore_errors=True)
clips = sorted(f for f in (MEDIA / "カメラ素材").rglob("*") if f.name in NAMES)
place = lambda p: {"path": f"/もう無い場所/{p.name}", "near": p.relative_to(MEDIA).as_posix()}
book = {"matchback": 1, "version": VERSION, "name": w.SHOW, "recording": place(MEDIA / w.SHOW), "clips": [place(c) | {"size": None, "found": None, "shift": 0, "used": True} for c in clips]}
file = MEDIA / "冬の試験.matchback"
file.write_text(json.dumps(book, ensure_ascii=False), encoding="utf-8")
if MAC:
    subprocess.run(["open", str(file), "--args", "-AppleLanguages", "(ja)"], check=True)
else:
    os.startfile(file)
wait("プロジェクトファイルから開いて、合わせ終わるまで", lambda: NAMES <= answers().keys(), 600)
time.sleep(5)
picture(SHOTS / "5_プロジェクトファイルから開いた.png")
keep_log(SHOTS / "5_log.txt")
close()
if not MAC:
    setup(NEW, "en", False)
    # 消す。_?= を付けると、写しを作らずにその場で動くので、画面を追いかけられる（代わりに uninstall.exe 自身は残る）
    setup(HOME / "uninstall.exe", "remove", True, f"_?={HOME}")
    left = [f.name for f in HOME.iterdir() if f.name != "uninstall.exe"] if HOME.exists() else []
    tied = subprocess.run(["reg", "query", r"HKCU\Software\Classes\.matchback", "/ve"], capture_output=True, text=True, errors="replace").stdout.strip()
    print("アンインストールのあと 残ったファイル", left, "関連付け", tied or "なし")
    assert not left, "アンインストールしたのに、ファイルが残っています"
