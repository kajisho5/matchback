#!/usr/bin/env python3
"""画面に見えている物を、本物のマウスで1つずつ押して、何か起きるかを確かめる。

使い方: npm run build のあとで tests/ui/press.py [画面写真の置き場所]（Playwright と Google Chrome を使う）

押せそうに見えて押せない物と、押しても何も起きない物があれば、名前と場所を出して失敗する。
中身は fake.js の架空の本番。場面ごとに、6ドットおきに下にある物を調べる。
日本語と英語、大きい窓と小さい窓で、文字のはみ出しも調べる。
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
# 場面と、そこから先に押しておく物
SCENES = {
    "最初": [], "預かり": [], "収録だけ": [], "同期中": [], "要確認あり": [], "オフライン": [], "そろった": [], "送った": [], "送信中": [], "素材確認": [],
    "開けない素材": [], "受け付けない": [], "書けない": [], "失敗": [], "動画が無い": [], "最新": [], "更新失敗": [], "更新中": [], "別の物を開く": [], "PGMだけ": ["row 2"], "PGMだけの検出中": [], "PGMだけの一時停止": [], "カットの失敗": [],
    "そろった：ファイル": ["menu 0"], "そろった：最近使った物": ["menu 0", "over 1"], "そろった：編集": ["row 2", "menu 1"], "そろった：表示": ["menu 2"], "そろった：ヘルプ": ["menu 3"],
    "そろった：右クリック": ["right 3"], "そろった：設定": ["key Control+,"], "そろった：アプリについて": ["menu 3", "last"], "送信中：閉じる": ["key Control+Shift+W"],
    "そろった：音声": ["audio both"], "そろった：カメラ音声": ["davinci"], "音声の確認": [], "PGM音声なし": ["audio"], "元素材音声なし": ["audio"], "音声なし": ["audio"],
    "ISO収録のみ": ["davinci"], "ISO音声": ["audio iso"], "WAVのみ": ["audio"], "ISO動画のみ": ["audio"],
    "WAVのみ：DaVinci": ["davinci"], "未コピー": [], "コピー済み": [], "コピー先不明": [], "ヘルプの窓": [],
}
# 英語の言葉は長い。はみ出さないかを、いちばん小さい窓でも見る
SIZES = [(1440, 900), (1100, 680)]
# モニターとタイムラインの絵の代わり
PICTURE = base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNywtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT0//wAARCAAkAEADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDjaKKK6yAqza2F1eZ+zQs4HU9B+Z4zzU+i2Av70LICYUG58cZ9Bn3/AJZrtFVUUKihVUYAAwAK5a+J9m+Vbm9Kjzq7OGutNvbRN89uyp/eBDAfXHSqlei1yXiHTltLhZoE2wy9QOit/Qf/AF6VDE875ZbhUo8qujHooorrMAooooA6DwnIoluYyfnYKwHsM5/mK6WuAtbiS0uUnhI3ocjIyDXW2Wt2V0vzyCBwOVkOB+B6H+ftXnYqjLm50ddCouXlZpVh+K5FFjDGT87SbgPYA5/mKu3WsWFsm4zrKT0WIhif6D8a5PUb2S/ujPIAvG1VH8I9Pepw1GTmpPZDrVEo2RVooor0zjCiiigAooooAKKKKACiiigD/9k=")

# 言うだけの物。押せるように見せていない理由
SAYS = [
    ".tab, .tab *",                             # パネルの名前。押すと、そのパネルに黄色い線が移る
    "article *",                                # ヘルプの本文
    "h2, h2 *, .l, .c, .hint, .hint *",         # 見出し、欄の名前、説明の文
    "section[aria-live] > span, section[aria-live] > span *",  # 「次は」の文と、進み具合
    ".prop > div, .prop > div *",               # プロパティの値。直せる物は、欄かメニューになっている
    "[data-says], [data-says] *",               # ボタンにはさまれた数と、その名前
    "footer > span",                            # 下の1行の、ただの文
    "dialog p, dialog div, dialog span, dialog li, dialog img",  # 知らせの文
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
      if (at.getAttribute("aria-current") === "true") continue; // ヘルプで、いま読んでいる項目
      if (!live.has(at)) live.set(at, [name(at), x, y, at.disabled === true || at.getAttribute("aria-disabled") === "true", at.title, getComputedStyle(at).cursor === "ew-resize", !!at.closest("[role=menu]")]);
      continue;
    }
    const words = [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim());
    if ((words || e.matches("img, canvas, svg, svg *")) && !e.matches(says)) dead[name(e)] = [x, y];
  }
  return { dead, live: [...live.values()] };
}"""

# 文字が枠からはみ出したり、途中で切れたりしている所。素材の名前や場所は長さが決まらないので、切れてよい
SPILL = """() => {
  const out = [];
  for (const e of document.querySelectorAll("body *")) {
    if (e.closest("[data-spill], canvas, svg, .scroll > .relative") || !e.offsetParent) continue;
    const own = [...e.childNodes].filter((n) => n.nodeType === 3 && n.data.trim()).map((n) => n.data.trim()).join(" ");
    const data = /\\.(MOV|MP4|matchback|fcpxml)|[/\\\\]|架空|冬の公演|TESTSHOW/i;
    if (own && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline" && !data.test(own)) out.push(own.slice(0, 60));
    if (e.matches(".frame, .frame > div, section, nav, header, footer, dialog, [role=menu], [role=menubar]") && !e.matches(".scroll") && (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1)) out.push("枠：" + (e.getAttribute("aria-label") || e.className).slice(0, 50));
  }
  // 真ん中にそろえた物は、上や左へもはみ出す
  for (const f of document.querySelectorAll(".frame > *:not(.scroll)")) {
    const r = f.getBoundingClientRect();
    for (const c of f.children) {
      const q = c.getBoundingClientRect();
      if (q.width && (q.top < r.top - 1 || q.left < r.left - 1 || q.bottom > r.bottom + 1 || q.right > r.right + 1)) out.push("中身：" + c.textContent.slice(0, 40));
    }
  }
  return [...new Set(out)];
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
    bad, count, seen, now = [], 0, set(), ""
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome")
        page = b.new_page(viewport={"width": 1440, "height": 900})
        errors = []
        page.on("pageerror", lambda e: errors.append(f"{now}：{e}"))
        page.add_init_script(path=str(HERE / "fake.js"))

        def step(s):
            """先に押しておく物"""
            what, _, to = s.partition(" ")
            if what == "key":
                page.keyboard.press(to)
            elif what == "davinci":
                page.locator("section[aria-live] button", has_text="DaVinci").first.click()
            elif what == "audio":
                page.locator("section[aria-live] button", has_text="Premiere").click()
                if to:
                    page.locator("dialog select:not(#timeline-layout)").select_option(to)
            elif what == "last":
                page.locator("[role=menu] button").last.click()
            elif what == "menu":
                page.locator("[role=menubar] > button").nth(int(to)).dispatch_event("pointerdown", {"button": 0})
            elif what == "over":
                page.locator("[role=menu] button").nth(int(to)).hover()
            else:
                page.locator("[role=option]").nth(int(to)).click(button="right" if what == "right" else "left")
            page.wait_for_timeout(120)

        def scene(s, lang="ja"):
            """場面を開き直す。先に押しておく物があるときは、押す前のようすも返す"""
            page.goto("about:blank")
            at = "?lang=" + lang + ("#help/window" if s == "ヘルプの窓" else "&scene=" + quote(s.split("：")[0]))
            page.goto(f"http://127.0.0.1:{web.server_address[1]}/{at}")
            page.wait_for_selector("section, article")
            page.wait_for_timeout(180)
            before = None
            for i, x in enumerate(SCENES[s]):
                if x.split()[0] in ("menu", "right") and before is None:
                    if x.startswith("right"):
                        step(x.replace("right", "row"))
                    before = page.evaluate(STATE)
                step(x)
            return before

        def press(x, y, drag, before):
            """押して、何かが変わったか。メニューの項目は、メニューを出す前と比べる。閉じるだけでは、効いたことにならない"""
            before = before or page.evaluate(STATE)
            page.mouse.move(x, y)
            page.mouse.down()
            if drag:
                page.mouse.move(x + 60, y, steps=3)
            page.mouse.up()
            page.wait_for_timeout(120)
            return page.evaluate(STATE) != before

        for lang in ("ja", "en"):
            for case, ja, en in [
                ("未コピー", "「アプリケーション」に移してください", "Move matchback to Applications"),
                ("コピー済み", "「アプリケーション」からmatchbackを開いてください", "Open matchback from Applications"),
                ("コピー先不明", "この場所では更新できません", "Can’t update from this location"),
            ]:
                scene(case, lang)
                message = page.locator("dialog").inner_text()
                assert (ja if lang == "ja" else en) in message, message
                assert "時間をおいて" not in message and "Try again later" not in message
                page.locator("dialog button.go").click()
                page.wait_for_function("() => window.__asked.some(x => x.startsWith('close_trouble '))")
            for size in SIZES:
                page.set_viewport_size({"width": size[0], "height": size[1]})
                for s in SCENES:
                    scene(s, lang)
                    if SHOTS:
                        SHOTS.mkdir(parents=True, exist_ok=True)
                        page.screenshot(path=str(SHOTS / f"{lang}-{size[0]}-{s}.png"))
                    bad += [f"{s}（{lang}、幅{size[0]}）：「{t}」が、はみ出しています" for t in page.evaluate(SPILL)]
                # 書き出しが終わる前に、数値とバーに同じ進み具合が出る
                page.goto(f"http://127.0.0.1:{web.server_address[1]}/?lang={lang}&scene=" + quote("書き出し中"))
                page.locator("section[aria-live] button", has_text="Premiere").click()
                assert page.locator("dialog select:not(#timeline-layout)").input_value() == "pgm"
                page.locator("dialog button.go").click()
                page.locator('dialog [role=progressbar][aria-valuenow="37"]').wait_for()
                assert "37%" in page.locator("dialog").inner_text()
                page.evaluate("window.finishExport()")
                page.locator("dialog [role=progressbar]").wait_for(state="detached")
        # 送信、FCPXML、Premiere用XMLがそれぞれ選んだ音声を受け取る。
        for mode in ("pgm", "originals", "both", "wav", "iso"):
            for kind in ("send", "fcpxml", "premiere"):
                name = "ファイル出力" if kind == "fcpxml" else "ISO音声"
                page.goto(f"http://127.0.0.1:{web.server_address[1]}/?lang=ja&scene=" + quote(name))
                page.locator("section[aria-live] button", has_text="Premiere" if kind == "premiere" else "DaVinci").first.click()
                assert page.locator("dialog select:not(#timeline-layout)").input_value() == ("pgm" if kind == "premiere" else "both")
                if mode == "wav" and kind != "premiere":
                    page.locator("#timeline-layout").select_option("embedded")
                page.locator("dialog select:not(#timeline-layout)").select_option(mode)
                assert ("マルチカム内" in page.locator("dialog").inner_text()) == (kind != "premiere")
                layout = "separate"
                if kind != "premiere":
                    pick = page.locator("#timeline-layout")
                    assert pick.input_value() == "separate"
                    assert pick.locator('option[value="embedded"]').count() == (0 if mode == "wav" else 1)
                    layout = "embedded" if mode == "iso" else "separate"
                    if mode == "wav":
                        assert "カメラ別WAVは編集用タイムライン" in page.locator("dialog").inner_text()
                        if kind == "fcpxml":
                            layout = "tracks"
                    if layout != "separate":
                        pick.select_option(layout)
                    if layout == "tracks":
                        assert "切り替えは入りません" in page.locator("dialog").inner_text()
                page.locator("dialog button.go").click()
                cmd = "send " if kind == "send" else "write "
                page.wait_for_function("cmd => window.__asked.some(x => x.startsWith(cmd))", arg=cmd)
                call = page.evaluate("cmd => window.__asked.find(x => x.startsWith(cmd))", cmd)
                assert f'"layout":"{layout}"' in call
                assert f'"audio":"{mode}"' in call and (kind == "send" or f'"kind":"{kind}"' in call), call
        for case, mode in [("WAVのみ", "wav"), ("ISO動画のみ", "iso"), ("PGM音声なし", "originals"), ("元素材音声なし", "pgm"), ("音声なし", "pgm")]:
            scene(case)
            assert page.locator("dialog select:not(#timeline-layout)").count() == 0
            page.locator("dialog button.go").click()
            page.wait_for_function("() => window.__asked.some(x => x.startsWith('write '))")
            assert f'"audio":"{mode}"' in page.evaluate("window.__asked.find(x => x.startsWith('write '))")
        scene("WAVのみ：DaVinci")
        assert page.locator("#timeline-layout").input_value() == "separate"
        assert not page.locator('#timeline-layout option[value="embedded"]').count()
        scene("素材確認")
        assert "25%" in page.locator("section[aria-live]").inner_text()
        scene("そろった：音声")
        page.keyboard.press("Escape")
        assert not page.evaluate("window.__asked.some(x => /^(write |send |plugin:dialog)/.test(x))")
        page.set_viewport_size({"width": 1440, "height": 900})
        for s in SCENES:
            scene(s)
            got = page.evaluate(LOOK, ", ".join(SAYS))
            bad += [f"{s}：「{n}」（{x}, {y}）は、押せる物になっていません" for n, (x, y) in got["dead"].items()]
            for name, x, y, off, title, drag, menu in got["live"]:
                # 同じ物は、場面が替わっても1回だけ押す。数字だけの違いは同じ物とみなす
                kind = (re.sub(r"\d+", "0", f"{name} {title}"), off, menu)
                if kind in seen:
                    continue
                seen.add(kind)
                count += 1
                if off:
                    # 灰色の物には、押せない理由が要る
                    if not title or title == name:
                        bad.append(f"{s}：「{name}」（{x}, {y}）は、押せない理由が出ません")
                    continue
                now = f"{s}：「{name}」"
                before = scene(s)
                if not press(x, y, drag, before if menu else None):
                    # もう選ばれている物は、別の物を選んでから押し直す
                    other = page.locator("[data-panel=timeline] button", has_text="カメラ1")
                    if other.count() and not menu:
                        other.first.click()
                        page.wait_for_timeout(120)
                    if menu or not press(x, y, drag, None):
                        bad.append(f"{s}：「{name}」（{x}, {y}）は、押しても何も起きません")
        b.close()
    print(f"{len(SCENES)}場面、{count}個を押しました")
    for x in list(dict.fromkeys(bad)) + [f"画面のエラー：{e}" for e in dict.fromkeys(errors)]:
        print("×", x)
    sys.exit(1 if bad or errors else 0)


main()
