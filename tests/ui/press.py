#!/usr/bin/env python3
"""画面に見えている物を、本物のマウスで1つずつ押して、何か起きるかを確かめる。

使い方: npm run build のあとで tests/ui/press.py [画面写真の置き場所]（Playwright と Google Chrome を使う）

押せそうに見えて押せない物と、押しても何も起きない物があれば、名前と場所を出して失敗する。
中身は fake.js の架空の本番。場面ごとに、8ドットおきに下にある物を調べる。
"""
import base64
import re
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import quote

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
SHOTS = Path(sys.argv[1]) if len(sys.argv) > 1 else None
SCENES = ["最初", "預かり", "収録だけ", "合わせ中", "未定あり", "見つからない", "そろった", "送った", "送信中", "開けない素材", "受け付けない", "書けない"]
# モニターとタイムラインの絵の代わり
PICTURE = base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNywtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT0//wAARCAAkAEADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDjaKKK6yAqza2F1eZ+zQs4HU9B+Z4zzU+i2Av70LICYUG58cZ9Bn3/AJZrtFVUUKihVUYAAwAK5a+J9m+Vbm9Kjzq7OGutNvbRN89uyp/eBDAfXHSqlei1yXiHTltLhZoE2wy9QOit/Qf/AF6VDE875ZbhUo8qujHooorrMAooooA6DwnIoluYyfnYKwHsM5/mK6WuAtbiS0uUnhI3ocjIyDXW2Wt2V0vzyCBwOVkOB+B6H+ftXnYqjLm50ddCouXlZpVh+K5FFjDGT87SbgPYA5/mKu3WsWFsm4zrKT0WIhif6D8a5PUb2S/ujPIAvG1VH8I9Pepw1GTmpPZDrVEo2RVooor0zjCiiigAooooAKKKKACiiigD/9k=")

# 言うだけの物。押せるように見せていない理由
SAYS = [
    ".tab, .tab *",                             # パネルの名前。押すと、そのパネルに黄色い線が移る
    "h2, h2 *, .l, .c, .hint, .hint *",         # 見出し、欄の名前、説明の文
    "section[aria-live] > span, section[aria-live] > span *",  # 「次は」の文と、進み具合
    ".prop > div, .prop > div *",               # プロパティの値。直せる物は、欄かメニューになっている
    "[data-says], [data-says] *",               # ボタンにはさまれた数と、その名前
    "footer > span",                            # 下の1行の、ただの文
    "dialog p, dialog div, dialog span, dialog li",  # 知らせの文
    "[aria-hidden=true], [aria-hidden=true] *", # これから並ぶ物の影、飾りの絵
]

# 場所ごとに、押せる物まで親をたどる。Reactは、押されたときの動きを __reactProps に持っている
LOOK = """(says) => {
  const acts = (e) => {
    if (e.matches("button, input, select, a[href]")) return true;
    if (e.matches("label")) return !!e.control;
    const p = e[Object.keys(e).find((k) => k.startsWith("__reactProps$"))] ?? {};
    return ["onClick", "onPointerDown", "onDoubleClick"].some((k) => p[k]);
  };
  const name = (e) => (e.getAttribute?.("aria-label") || e.textContent?.trim() || e.title || "").trim().replace(/\\s+/g, " ").slice(0, 40) || e.tagName.toLowerCase() + "." + (e.getAttribute("class") || "").split(" ").slice(0, 3).join(".");
  const dead = {}, live = new Map();
  for (let y = 2; y < innerHeight; y += 6) for (let x = 2; x < innerWidth; x += 6) {
    const e = document.elementFromPoint(x, y);
    if (!e || e.matches("html, body, #root")) continue;
    let at = e;
    while (at && !acts(at)) at = at.parentElement;
    if (at) {
      if (!live.has(at)) live.set(at, [name(at), x, y, at.disabled === true, at.title, getComputedStyle(at).cursor === "ew-resize"]);
      continue;
    }
    const words = [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim());
    if ((words || e.matches("img, canvas, svg, svg *")) && !e.matches(says)) dead[name(e)] = [x, y];
  }
  return { dead, live: [...live.values()] };
}"""

# 押す前とあとで比べる物。パネルの名前に付く線だけが替わっても、押せたことにはしない
STATE = """() => {
  const c = document.body.cloneNode(true);
  c.querySelectorAll(".act").forEach((e) => e.classList.remove("act"));
  const f = document.activeElement;
  return [c.innerHTML, [...document.querySelectorAll("input, select")].map((e) => e.value + e.checked).join(), f?.matches("input, select") ? f.outerHTML : "", window.__asked.join()].join("|");
}"""


class Site(SimpleHTTPRequestHandler):
    def do_GET(self):
        if not self.path.startswith("/pic/"):
            return super().do_GET()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(PICTURE)))
        self.end_headers()
        self.wfile.write(PICTURE)

    def log_message(self, *_):
        pass


def main():
    web = ThreadingHTTPServer(("127.0.0.1", 0), partial(Site, directory=str(HERE.parent.parent / "dist")))
    threading.Thread(target=web.serve_forever, daemon=True).start()
    bad, count, seen = [], 0, set()
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome")
        page = b.new_page(viewport={"width": 1440, "height": 900})
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(path=str(HERE / "fake.js"))

        def scene(s):
            page.goto(f"http://127.0.0.1:{web.server_address[1]}/?scene={quote(s)}")
            page.wait_for_selector("section")
            page.wait_for_timeout(180)

        def press(x, y, drag):
            """押して、何かが変わったか"""
            before = page.evaluate(STATE)
            page.mouse.move(x, y)
            page.mouse.down()
            if drag:
                page.mouse.move(x + 60, y, steps=3)
            page.mouse.up()
            page.wait_for_timeout(120)
            return page.evaluate(STATE) != before

        for s in SCENES:
            scene(s)
            if SHOTS:
                SHOTS.mkdir(parents=True, exist_ok=True)
                page.screenshot(path=str(SHOTS / f"{s}.png"))
            got = page.evaluate(LOOK, ", ".join(SAYS))
            bad += [f"{s}：「{n}」（{x}, {y}）は、押せる物になっていません" for n, (x, y) in got["dead"].items()]
            for name, x, y, off, title, drag in got["live"]:
                # 同じ物は、場面が替わっても1回だけ押す。数字だけの違いは同じ物とみなす
                kind = (re.sub(r"\d+", "0", f"{name} {title}"), off)
                if kind in seen:
                    continue
                seen.add(kind)
                count += 1
                if off:
                    # 灰色のボタンには、押せない理由が要る
                    if not title or title == name:
                        bad.append(f"{s}：「{name}」（{x}, {y}）は、押せない理由が出ません")
                    continue
                scene(s)
                if not press(x, y, drag):
                    # もう選ばれている物は、別の物を選んでから押し直す
                    other = page.locator("[data-panel=timeline] button", has_text="1カメ")
                    if other.count():
                        other.first.click()
                        page.wait_for_timeout(120)
                    if not press(x, y, drag):
                        bad.append(f"{s}：「{name}」（{x}, {y}）は、押しても何も起きません")
        b.close()
    print(f"{len(SCENES)}場面、{count}個を押しました")
    for x in bad + [f"画面のエラー：{e}" for e in dict.fromkeys(errors)]:
        print("×", x)
    sys.exit(1 if bad or errors else 0)


main()
