"""編集ソフトが書き出した動画の全コマを読み、絵に焼き込んだ印と正解を突き合わせる。
使い方: python3 check_render.py 動画 [最初に映る本番のコマ]"""
import subprocess, sys
from collections import Counter
import numpy as np
import world as w

path = sys.argv[1]; shift = int(sys.argv[2]) if len(sys.argv) > 2 else 0
W, H = 960, 540
p = subprocess.Popen(["ffmpeg", "-v", "error", "-i", path, "-map", "0:v:0", "-vf", f"scale={W}:{H}:flags=area,format=gray", "-fps_mode", "passthrough", "-f", "rawvideo", "-"], stdout=subprocess.PIPE)
S = W / 640
xs = [int((16 + 12 * i + 6) * S) for i in range(24)]
rows = {0: int(7 * S), 1: int((360 - 7) * S)}
plan = w.on_air(); reco = {c: w.recorded(c) for c in w.CAMS}


def read(img, y):
    v = np.array([img[y - 2:y + 3, x - 3:x + 4].mean() for x in xs])
    return None if ((v > 90) & (v < 165)).any() else w.unbits(v > 128)


ok = Counter(); wrong = []; unread = []; k = shift; diffs = Counter(); mixes = 0
while True:
    b = p.stdout.read(W * H)
    if len(b) < W * H: break
    img = np.frombuffer(b, np.uint8).reshape(H, W)
    if k < w.N:
        a, nxt, _ = plan[k]
        if nxt:
            mixes += 1
        else:
            top, bot = read(img, rows[0]), read(img, rows[1])
            got = top if top and top[0] == 0 and top[1] else bot if bot and bot[0] == 1 else None   # 真っ暗な帯は「0番」と読めてしまうので除く
            if got is None:
                unread.append(k)
            elif a == w.SUPER:
                (ok.update(["本線"]) if got == (1, 0, k) else wrong.append((k, "本線", got)))
            else:
                t = w.seen(a, k); have = any(f[1] <= t < f[2] for f in reco[a])
                if got[0] == 0 and got[1] == a:
                    d = (got[2] - t) // (2 if w.CAMS[a]["half"] else 1); diffs[d] += 1
                    ok.update([f"元素材CAM{a}"]) if abs(d) <= 1 else wrong.append((k, a, got, t))
                elif got[0] == 1 and got[1] == a:
                    ok.update([f"ISO CAM{a}{'' if not have else '（元素材があるのにISO）'}"]) if got[2] == k else wrong.append((k, a, got))
                else:
                    wrong.append((k, a, got))
    k += 1
n = k - shift
print(f"コマ数 {n}（正解 {w.N - shift}）")
print("合っているコマ", dict(ok), " 合計", sum(ok.values()))
print("元素材の絵と、ISOに映っていた絵の差（コマ）", dict(diffs.most_common(8)), "…" if len(diffs) > 8 else "")
print("場面転換の途中（重なって読めないので除外）", mixes)
print("間違い", len(wrong), wrong[:8], " 読めない", len(unread), unread[:12])
