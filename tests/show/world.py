"""架空の本番の「正解」。素材づくりと検査は、この値だけを使う。

合わせる処理（engine）は、このファイルを絶対に読まない。読むのは出来上がった素材だけ。

世界の時刻 t（秒）を基準にする。ATEMの時計は正確（0ppm）とし、カメラの時計はそれぞれ少しずれている。
"""
from fractions import Fraction
import math

FPS = Fraction(60000, 1001)
F = float(FPS)
FS = 48000
WORLD = 205.0                 # 世界の長さ（秒）
A0 = 30.0                     # ATEMが録画を始めた時刻
N = 9000                      # 本番の長さ（コマ）。150.15秒
PART = 5000                   # ATEMのファイルはここで2つに分かれる（長い収録を想定）
SHOW = "TESTSHOW 1224"        # ATEMのフォルダ名（架空）
START_TC = "14:03:20;12"      # ATEMの開始タイムコード（ドロップフレーム）
S0 = 5.0                      # カメラの電源が入った時刻（HDMIに絵が出始める）
LOW_W, LOW_H = 640, 360       # 絵はこの大きさで描いて、書き出すときに拡大する


def tc_to_frame(tc: str) -> int:
    """59.94のタイムコード → コマ数。「;」はドロップフレーム。"""
    drop = ";" in tc
    h, m, s, f = (int(x) for x in tc.replace(";", ":").split(":"))
    n = ((h * 60 + m) * 60 + s) * 60 + f
    if drop:
        total = h * 60 + m
        n -= 4 * (total - total // 10)
    return n


def frame_to_tc(n: int, drop: bool = True) -> str:
    if drop:
        d, r = divmod(n, 35964)              # 10分ぶんのコマ数
        n += 36 * d + (4 * ((r - 4) // 3596) if r >= 4 else 0)
    s, f = divmod(n, 60)
    m, s = divmod(s, 60)
    h, m = divmod(m, 60)
    return f"{h:02d}:{m:02d}:{s:02d}{';' if drop else ':'}{f:02d}"


# ppm      : カメラの時計のズレ。2カメの-420は「1時間ぶんのズレ（約4コマ）を150秒に詰めた」きつい条件
# v, a     : HDMIから出てATEMに入るまでの、絵と音の遅れ（秒）
# half     : 29.97pで撮り、HDMIには59.94pで出す（同じ絵が2コマずつ続く）
# files    : (ファイル名, 録画開始の世界時刻, 録画終了の世界時刻)
# hdmi     : HDMIに乗る音のチャンネル
CAMS = {
    1: dict(folder="1カメ 引き", ppm=+31, v=0.0391, a=0.005, half=False, tc="10:21:07;14", hdmi=(0, 1),
            files=[("A001_0821.MOV", 11.374, 192.0)], codec="h264", size=(1920, 1080), sound="pcm4"),
    2: dict(folder="2カメ 手持ち", ppm=-420, v=0.0602, a=0.011, half=False, tc=None, hdmi=(0, 1),
            files=[("C0001.MP4", 5.11, 63.5), ("C0002.MP4", 71.9, 118.03), ("C0003.MP4", 118.03, 196.0)],
            codec="h264b", size=(1920, 1080), sound="aac2"),
    3: dict(folder="3カメ 4K", ppm=+12, v=0.0713, a=0.002, half=True, tc="01:00:00;00", hdmi=(2, 3),
            files=[("P1000417.MOV", 22.93, 190.0)], codec="uhd", size=(3840, 2160), sound="mono4"),
    4: dict(folder="4カメ 音なし", ppm=-25, v=0.0204, a=0.0, half=False, tc="00:00:00:00", hdmi=(0, 1),
            files=[("DSC_4410.MP4", 18.2, 188.0)], codec="h264", size=(1920, 1080), sound="silent"),
}

SUPER = 6000                  # スーパーソース（カメラ以外の画面）の番号
# (コマ, 種類, 行き先, ミックスの長さ)
EVENTS = [
    (0, "cut", 1), (312, "cut", 3), (598, "cut", 2), (905, "cut", 1), (1333, "mix", 4, 45),
    (1790, "cut", 3), (2204, "cut", 2), (2433, "cut", 4), (2871, "cut", 1), (3307, "cut", 2),
    (3559, "cut", 3), (3816, "cut", 1), (4120, "cut", 4), (4377, "cut", 2), (4702, "cut", 1),
    (5060, "cut", 3), (5400, "cut", SUPER), (5760, "cut", 2), (6015, "cut", 4), (6390, "mix", 1, 60),
    (6888, "cut", 2), (7120, "cut", 3), (7455, "cut", 2), (7777, "cut", 4), (8130, "cut", 1),
    (8511, "cut", 3), (8790, "cut", 2),
]


def rate(cam: int) -> float:
    return F * (1 + CAMS[cam]["ppm"] * 1e-6)


def shot_time(cam: int, j: int) -> float:
    """カメラの j コマ目（59.94換算の通し番号）を撮った世界時刻。"""
    return S0 + j / rate(cam)


def seen(cam: int, k: int) -> int:
    """ATEMの k コマ目に、そのカメラの何コマ目（通し番号）が映っているか。"""
    j = math.floor((A0 + k / F - CAMS[cam]["v"] - S0) * rate(cam) + 1e-9)
    return j - (j % 2) if CAMS[cam]["half"] else j


def recorded(cam: int):
    """ファイルごとの (名前, 最初の通し番号, 最後の通し番号+1)。"""
    out = []
    for name, a, b in CAMS[cam]["files"]:
        j0 = math.ceil((a - S0) * rate(cam))
        j1 = math.ceil((b - S0) * rate(cam))
        if CAMS[cam]["half"]:
            j0 += j0 % 2
            j1 += j1 % 2
        out.append((name, j0, j1))
    return out


def on_air():
    """本番の各コマに映る相手。値は (カメラ, None, 0) か、ミックス中は (前, 次, 混ざり具合)。"""
    plan, cur = [], None
    for i, ev in enumerate(EVENTS):
        end = EVENTS[i + 1][0] if i + 1 < len(EVENTS) else N
        k = ev[0]
        if ev[1] == "mix":
            for q in range(ev[3]):
                plan.append((cur, ev[2], (q + 1) / (ev[3] + 1)))
            k += ev[3]
        cur = ev[2]
        plan += [(cur, None, 0.0)] * (end - k)
    assert len(plan) == N
    return plan


# 絵に焼き込む白黒の印（24個）。種類1 + カメラ3 + 番号15 + 検査5
def bits(kind: int, cam: int, idx: int):
    v = (kind << 18) | (cam << 15) | idx
    chk = (v * 2654435761 >> 7) & 31
    v = (v << 5) | chk
    return [(v >> b) & 1 for b in range(23, -1, -1)]


def unbits(b):
    v = 0
    for x in b:
        v = v << 1 | int(x)
    chk, v = v & 31, v >> 5
    if (v * 2654435761 >> 7) & 31 != chk:
        return None
    return v >> 18, (v >> 15) & 7, v & 32767


if __name__ == "__main__":
    for tc in ("14:03:20;12", "00:01:00;04", "00:10:00;00", "23:59:59;59", "00:00:59;59"):
        assert frame_to_tc(tc_to_frame(tc)) == tc, tc
    assert tc_to_frame("00:01:00;04") == tc_to_frame("00:00:59;59") + 1
    assert tc_to_frame("01:00:00;00") == 215784
    for args in ((0, 1, 0), (1, 4, 11999), (0, 7, 32767)):
        assert unbits(bits(*args)) == args
    for c in CAMS:
        print(c, "ATEM先頭に映るコマ", seen(c, 0), "最後", seen(c, N - 1),
              "コマ飛び/重複", sum(seen(c, k + 1) - seen(c, k) != 1 for k in range(N - 1)) if not CAMS[c]["half"] else "-",
              recorded(c))
    print("本番のコマ数", len(on_air()))
