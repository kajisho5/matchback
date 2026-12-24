#!/usr/bin/env python3
"""ロゴとアプリのアイコンを、寸法から書き出す。

    python3 brand/make.py            SVG、アプリのアイコン（src-tauri/icons）、インストールの画面の絵（installer）を全部書き直す
    python3 brand/make.py --font X   文字の線を、Outfit SemiBold（X）から取り直す

要る物: rsvg-convert、Pillow。文字の線は brand/logo/matchback-wordmark-black.svg に残してあるので、書体は無くてもよい。

印は「継ぎ手」。左の灰色がISO収録、右の黄色がカメラの元素材。
形が決まっているので、合う所は1つしかない。
"""
import io
import json
import math
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ICONS = HERE.parent / "src-tauri" / "icons"
WORD = HERE / "logo" / "matchback-wordmark-black.svg"
SETUP = HERE.parent / "installer"

YELLOW, GRAY, GROUND, INK, PAPER = "#ffd400", "#8d8d96", "#0b0b0d", "#111113", "#f2f2f4"


def outline(points):
    """[(x, y, 角の丸み)] を結んで、1本の線にする"""
    d, n = "", len(points)
    num = lambda v: f"{v:.2f}".rstrip("0").rstrip(".")
    for i, (x, y, r) in enumerate(points):
        (ax, ay, _), (bx, by, _) = points[i - 1], points[(i + 1) % n]
        u, v = (ax - x, ay - y), (bx - x, by - y)
        lu, lv = math.hypot(*u), math.hypot(*v)
        go = "L" if d else "M"
        if r == 0:
            d += f"{go}{num(x)} {num(y)}"
            continue
        t = r / math.tan(math.acos((u[0] * v[0] + u[1] * v[1]) / lu / lv) / 2)
        p = (x + u[0] / lu * t, y + u[1] / lu * t)
        q = (x + v[0] / lv * t, y + v[1] / lv * t)
        sweep = 1 if u[1] * v[0] - u[0] * v[1] > 0 else 0
        d += f"{go}{num(p[0])} {num(p[1])}A{num(r)} {num(r)} 0 0 {sweep} {num(q[0])} {num(q[1])}"
    return d + "Z"


def mark(gap=9.0, soft=5.0):
    """256の升目に、（左の部品, 右の部品）を書く。小さく使うときは gap を広げる"""
    left, right, top, bottom, big = 10, 246, 50, 206, 32
    seam, tip, neck, wide = 128 + (gap - 9) / 2, 70, 18, 40  # 合わせ目、ほぞの先、ほぞの根元と先の半分の高さ
    k = (wide - neck) / (seam - tip)
    off = gap * math.hypot(1, k)
    at = lambda x: neck + k * (seam - x) + off
    s, t = seam - gap, tip - gap
    a = [(left, top, big), (s, top, 0), (s, 128 - at(s), soft), (t, 128 - at(t), soft), (t, 128 + at(t), soft), (s, 128 + at(s), soft), (s, bottom, 0), (left, bottom, big)]
    b = [(seam, top, 0), (right, top, big), (right, bottom, big), (seam, bottom, 0), (seam, 128 + neck, soft), (tip, 128 + wide, soft), (tip, 128 - wide, soft), (seam, 128 - neck, soft)]
    return outline(a), outline(b)


def pair(a, b, **k):
    x, y = mark(**k)
    return f'<path fill="{a}" d="{x}"/><path fill="{b}" d="{y}"/>'


def svg(w, h, body, label="matchback"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:g} {h:g}" width="{w:g}" height="{h:g}" role="img" aria-label="{label}"><title>{label}</title>{body}</svg>\n'


def tile(edge, corner, size, **k):
    """黒い角丸の四角に、印を載せる。edge は外側の余白、size は印の幅"""
    s = size / 256
    o = 512 - 128 * s
    return svg(1024, 1024, f'<rect x="{edge}" y="{edge}" width="{1024 - 2 * edge}" height="{1024 - 2 * edge}" rx="{corner}" fill="{GROUND}"/><g transform="translate({o:g} {o:g}) scale({s:g})">{pair(GRAY, YELLOW, **k)}</g>')


def word(font):
    from fontTools.pens.boundsPen import BoundsPen
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.pens.transformPen import TransformPen
    from fontTools.ttLib import TTFont

    f = TTFont(font)
    glyphs, names = f.getGlyphSet(), [f.getBestCmap()[ord(c)] for c in "matchback"]
    box = lambda n: (lambda p: (glyphs[n].draw(p), p.bounds)[1])(BoundsPen(glyphs))
    k, x, d = 100 / f["head"].unitsPerEm, 0, ""
    top, low = max(box(n)[3] for n in names), min(box(n)[1] for n in names)
    start = box(names[0])[0]
    for n in names:
        p = SVGPathPen(glyphs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
        glyphs[n].draw(TransformPen(p, (k, 0, 0, -k, (x - start) * k, top * k)))
        d, x = d + p.getCommands(), x + f["hmtx"][n][0]
    w = (x - f["hmtx"][names[-1]][0] + box(names[-1])[2] - start) * k
    WORD.write_text(svg(round(w, 2), round((top - low) * k, 2), f'<path fill="{INK}" d="{d}"/>'))


def letters():
    """文字の、幅と高さと線"""
    s = WORD.read_text()
    w, h = map(float, re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)', s).groups())
    return w, h, re.search(r' d="([^"]+)"', s)[1]


def lockup(ink):
    """印と文字を横に並べる。小文字の高さの真ん中を、印の真ん中に合わせる"""
    w, _, d = letters()
    h, small, rise = 116, 48.3, 72.3 - 48.3  # 印の高さ、小文字の高さ、b や h が小文字より高い分
    k = h / 256
    return svg(round(256 * k + 24 + w, 1), h, f'<g transform="scale({k:g})">{pair(GRAY, YELLOW)}</g><path transform="translate({256 * k + 24:.2f} {(h - small) / 2 - rise:.2f})" fill="{ink}" d="{d}"/>')


def png(text, w, h=None):
    from PIL import Image

    out = subprocess.run(["rsvg-convert", "-w", str(w), "-h", str(h or w)], input=text.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(out)).convert("RGBA")


def put(x, y, w, body):
    """幅256の絵を、幅wにして置く"""
    return f'<g transform="translate({x:g} {y:g}) scale({w / 256:g})">{body}</g>'


def tracks(x, y, w):
    """タイムラインの帯。左はISO収録（灰色）、右は元素材（黄色）に替わっている"""
    cuts = [(12, 0), (9, 2), (11, 1), (15, 0), (8, 3), (13, 2), (10, 1), (14, 3), (9, 0), (12, 2), (11, 1)]
    at, k, out = 0, w / sum(n for n, _ in cuts), ""
    for row in range(4):
        out += f'<rect x="{x:g}" y="{y + row * 13:g}" width="{w:g}" height="8" rx="2" fill="#1d1d20"/>'
    for n, row in cuts:
        a, b = x + at * k, x + (at + n) * k - 1
        out += f'<rect x="{a:.2f}" y="{y + row * 13:g}" width="{b - a:.2f}" height="8" rx="2" fill="{GRAY if (a + b) / 2 < x + w / 2 else YELLOW}"/>'
        at += n
    return out


def setup():
    """インストールの画面の絵。画面の拡大率が高いパソコンでもにじまないように、2倍の大きさで作る"""
    SETUP.mkdir(exist_ok=True)
    w, h, d = letters()
    name = lambda x, y, width, ink: f'<path transform="translate({x:g} {y:g}) scale({width / w:g})" fill="{ink}" d="{d}"/>'
    # Windows：最初と最後の画面の左側
    side = svg(164, 314, f'<rect width="164" height="314" fill="{GROUND}"/>{put(30, 62, 104, pair(GRAY, YELLOW))}{name(30, 172, 104, PAPER)}{tracks(16, 246, 132)}')
    png(side, 328, 628).convert("RGB").save(SETUP / "sidebar.bmp")
    # Windows：途中の画面の上端。地が白
    head = svg(150, 57, f'<rect width="150" height="57" fill="#ffffff"/>{put(10, 9, 38, pair(GRAY, YELLOW))}{name(56, 20.5, 84, INK)}')
    png(head, 300, 114).convert("RGB").save(SETUP / "header.bmp")
    # Mac：dmgの窓。名前はFinderが白か黒で書くので、どちらでも読める灰色の上に置く
    arrow = f'<path d="M296 190H352" stroke="{YELLOW}" stroke-width="9" stroke-linecap="round"/><path d="M340 172L360 190L340 208" fill="none" stroke="{YELLOW}" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>'
    dmg = svg(660, 400, f'<rect width="660" height="400" fill="{GROUND}"/><rect x="40" y="88" width="580" height="216" rx="14" fill="#75757d"/>{put(40, 26, 42, pair(GRAY, YELLOW))}{name(94, 39, 108, PAPER)}{arrow}')
    words = '<g text-anchor="middle" font-family="Hiragino Sans, Noto Sans CJK JP, sans-serif"><text x="330" y="342" font-size="15" font-weight="600" fill="{0}">アプリケーションにドラッグしてインストール</text><text x="330" y="365" font-size="13" fill="{1}">Drag matchback to Applications to install</text></g>'.format(PAPER, "#a6a6ad")
    dmg = dmg.replace("</svg>", words + "</svg>")
    png(dmg, 660, 400).convert("RGB").save(SETUP / "background.png")
    png(dmg, 1320, 800).convert("RGB").save(SETUP / "background@2x.png")


def main():
    if "--font" in sys.argv:
        word(sys.argv[sys.argv.index("--font") + 1])
    (HERE / "mark.svg").write_text(svg(256, 256, pair(GRAY, YELLOW)))
    (HERE / "logo" / "matchback-mark-black.svg").write_text(svg(256, 256, pair(INK, INK)))
    (HERE / "logo" / "matchback-mark-white.svg").write_text(svg(256, 256, pair(PAPER, PAPER)))
    (HERE / "logo" / "matchback-wordmark-white.svg").write_text(WORD.read_text().replace(INK, PAPER))
    (HERE / "logo" / "matchback-lockup-dark.svg").write_text(lockup(PAPER))
    (HERE / "logo" / "matchback-lockup-light.svg").write_text(lockup(INK))

    # Macは、Appleの型（1024のうち824）に合わせる。Windowsは、余白を詰めて大きく見せる
    mac, win = tile(100, 185, 640), tile(32, 212, 760)
    # 32ドット以下は、すき間がつぶれないように広げた別の絵にする
    tiny = dict(gap=17, soft=3)
    mac_small, win_small = tile(100, 185, 720, **tiny), tile(16, 200, 880, **tiny)
    (HERE / "app-icon.svg").write_text(mac)
    ICONS.mkdir(exist_ok=True)
    for name, size in {"32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512}.items():
        png(mac_small if size <= 32 else mac, size).save(ICONS / name)
    at = lambda big, small, s: png(small if s <= 32 else big, s)
    w = [at(win, win_small, s) for s in (256, 128, 64, 48, 32, 24, 20, 16)]
    w[0].save(ICONS / "icon.ico", sizes=[i.size for i in w], append_images=w[1:])
    m = [at(mac, mac_small, s) for s in (1024, 512, 256, 128, 64, 32, 16)]
    m[0].save(ICONS / "icon.icns", append_images=m[1:])

    # macOS 26以降のアイコン（Icon Composerの形）。地の色と、2枚の部品を重ねる
    glass = ICONS / "matchback.icon"
    (glass / "Assets").mkdir(parents=True, exist_ok=True)
    k = 1024 * 0.78 / 256
    o = 512 - 128 * k
    for name, color, d in zip(("recording", "original"), (GRAY, YELLOW), mark()):
        (glass / "Assets" / f"{name}.svg").write_text(svg(1024, 1024, f'<g transform="translate({o:g} {o:g}) scale({k:g})"><path fill="{color}" d="{d}"/></g>', name))
    layer = lambda n: {"image-name": f"{n}.svg", "name": n, "position": {"scale": 1, "translation-in-points": [0, 0]}}
    look = {
        "fill": {"solid": "display-p3:0.04314,0.04314,0.05031,1.00000"},
        "groups": [{"layers": [layer("original"), layer("recording")], "shadow": {"kind": "neutral", "opacity": 0.5}, "specular": True, "translucency": {"enabled": False, "value": 0.5}}],
        "supported-platforms": {"squares": "shared"},
    }
    (glass / "icon.json").write_text(json.dumps(look, indent=2) + "\n")
    setup()


main()
