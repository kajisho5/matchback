"""架空の本番の音を作る。司会の話し声（音声合成）、曲、拍手、客席のざわめき。実在の音源は使わない。"""
import subprocess, sys
from pathlib import Path
import numpy as np
from scipy.signal import fftconvolve, butter, sosfilt
import world as w

FS, T = w.FS, w.WORLD
N = int(FS * T)
OUT = Path("work/audio"); OUT.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(1224)


def speech():
    import pyopenjtalk
    x = np.zeros(N, np.float32)
    lines = [
        (12.0, "皆さま、本日はお越しいただきありがとうございます。まもなく開演いたします。"),
        (20.5, "開演に先立ちまして、お願いがございます。携帯電話の電源は、お切りください。"),
        (30.2, "会場内での録音、録画は、ご遠慮ください。非常口は、客席の左右と、後方にございます。"),
        (41.3, "それでは、最初の出演者をご紹介します。架空のバンド、サンプルトーンズの皆さんです。"),
        (51.0, "一曲目は、青いテスト信号です。どうぞ、お楽しみください。"),
        (131.5, "ありがとうございました。ここで少し、お話をうかがいましょう。"),
        (138.6, "今回の新曲は、どのような思いで作られたのでしょうか。"),
        (145.0, "はい、夏の終わりの海を歩いているときに、最初のメロディーが浮かびました。"),
        (153.4, "なるほど。では、もう一曲お届けします。どうぞお楽しみください。"),
    ]
    for at, text in lines:
        v, sr = pyopenjtalk.tts(text)
        assert sr == FS
        v = (v / 32768 * 0.7).astype(np.float32)
        i = int(at * FS)
        x[i:i + len(v)] += v[:N - i]
    return x


def music():
    """打ち込みの繰り返しが多い曲を2つ。同じ小節が何度も出るので、合わせ間違いが起きやすい。"""
    x = np.zeros(N, np.float32)
    n = lambda s: np.arange(int(s * FS)) / FS
    k = n(.2); kick = np.sin(2 * np.pi * (48 * k + 6 * (1 - np.exp(-k * 28)))) * np.exp(-k * 16)
    h = n(.06); hat = rng.normal(size=len(h)) * np.exp(-h * 80)
    s_ = n(.18); snare = (rng.normal(size=len(s_)) * .6 + np.sin(2 * np.pi * 190 * s_) * .5) * np.exp(-s_ * 22)
    for a, b, bpm, root in ((60.0, 125.0, 124, 45), (165.0, 203.0, 96, 50)):
        beat = 60 / bpm
        loop = rng.choice([0, 3, 5, 7, 10, 12], 16)
        q = 0
        while a + q * beat / 4 < b:
            p = int((a + q * beat / 4) * FS)
            def put(y, g):
                m = min(len(y), N - p)
                x[p:p + m] += (g * y[:m]).astype(np.float32)
            if q % 4 == 0: put(kick, .8)
            if q % 8 == 4: put(snare, .35)
            if q % 2 == 0: put(hat, .12)
            note = root + loop[q % 16] + (12 if (q // 128) % 2 else 0)
            f = 440 * 2 ** ((note - 57) / 12); g = n(.13)
            put(np.sign(np.sin(2 * np.pi * f * g)) * np.exp(-g * 12), .13)
            if q % 32 == 0:                        # 2小節ごとの和音
                g = n(beat * 8)
                c = sum(np.sin(2 * np.pi * 440 * 2 ** ((root + d + rng.choice([0, 12]) - 45) / 12) * g) for d in (0, 7, 15))
                put(c * np.minimum(1, g * 4) * np.exp(-g * .25), .06)
            q += 1
    return x


def crowd(seed, level):
    """客席のざわめきと拍手。カメラの近くの音なので、カメラごとに違う。"""
    r = np.random.default_rng(seed)
    base = sosfilt(butter(2, [180, 2600], "band", fs=FS, output="sos"), r.normal(size=N))
    t = np.arange(N) / FS
    env = np.interp(t, np.arange(0, T + 1, 1.5), r.uniform(.4, 1.0, int(T / 1.5) + 1)) if False else \
        np.interp(t, np.linspace(0, T, 140), r.uniform(.4, 1.0, 140))
    x = level * base * env
    clap = sosfilt(butter(2, [700, 6000], "band", fs=FS, output="sos"), r.normal(size=N))
    shape = np.zeros(N)
    for a, b in ((56.5, 60.5), (124.8, 131.3), (163.0, 165.6), (202, 205)):
        shape += np.clip((t - a) * 2, 0, 1) * np.clip((b - t) * .7, 0, 1)
    x += level * 9 * clap * shape * (0.7 + .3 * np.abs(sosfilt(butter(1, 9, fs=FS, output="sos"), r.normal(size=N)) * 60).clip(0, 1))
    for _ in range(14):                            # 近くの物音
        p = r.integers(0, N - FS); m = int(.05 * FS)
        x[p:p + m] += level * 25 * r.normal(size=m) * np.exp(-np.arange(m) / m * 6)
    return x.astype(np.float32)


def air(pa, dist, seed, level=.006):
    """スピーカーから dist メートル離れたマイクの音（部屋の響きつき）。"""
    r = np.random.default_rng(seed)
    n = int(1.5 * FS); t = np.arange(n) / FS
    ir = r.normal(size=n) * np.exp(-t * 6.9 / 1.5) * .05 * min(1.8, dist / 12)
    ir[:int(.004 * FS)] = 0; ir[0] = 1
    for _ in range(9):
        ir[int(r.uniform(.006, .07) * FS)] += r.uniform(-.5, .5)
    ir = sosfilt(butter(1, 9000 / (1 + dist / 25), fs=FS, output="sos"), ir)
    y = fftconvolve(pa, ir)[:N]
    d = int(round(dist / 343 * FS))
    return (.45 * np.concatenate([np.zeros(d), y[:N - d]]) + crowd(seed + 100, level)).astype(np.float32)


def at(x, t):
    return np.interp(t, np.arange(N) / FS, x).astype(np.float32)


def write(path, chans, codec="pcm_s24le", extra=()):
    data = np.clip(np.stack(chans, 1), -1, 1).astype("<f4")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(FS), "-ac", str(len(chans)), "-i", "-",
                    "-c:a", codec, *extra, str(path)], input=data.tobytes(), check=True)


def main():
    pa = speech() + music()
    pa *= .8 / np.max(np.abs(pa))
    line = pa + .0006 * rng.normal(size=N).astype(np.float32)
    mics = {
        1: [line * .7, line * .68, air(pa, 28, 11), air(pa, 28.6, 12)],
        2: [air(pa, 9, 21, .012), air(pa, 9.2, 22, .012)],
        3: [air(pa, 33, 31, .004) * .5, air(pa, 33, 32, .004) * .5, air(pa, 33.4, 33), air(pa, 34, 34)],
        4: [np.zeros(N, np.float32)] * 2,
    }
    for cam, ch in mics.items():
        c = w.CAMS[cam]
        for name, j0, j1 in w.recorded(cam):
            t0 = w.shot_time(cam, j0); n = int(round((j1 - j0) / w.F * FS))
            t = t0 + np.arange(n) / (FS * (1 + c["ppm"] * 1e-6))
            write(OUT / f"{Path(name).stem}.wav", [at(x, t) for x in ch])
        # ATEMが記録するカメラ別WAV（HDMIに乗っていた2chだけ。ATEMの時計で録られる）
        for part, (k0, k1) in enumerate(((0, w.PART), (w.PART, w.N)), 1):
            n0, n1 = round(k0 / w.F * FS), round(k1 / w.F * FS)
            t = w.A0 + np.arange(n0, n1) / FS - c["a"]
            tc = w.tc_to_frame(w.START_TC) + k0
            write(OUT / f"ATEM CAM {cam} {part:02d}.wav", [at(ch[i], t) * .9 for i in c["hdmi"]],
                  extra=("-write_bext", "1", "-metadata", f"time_reference={round(tc / w.F * FS)}"))
    t = w.A0 + np.arange(round(w.N / w.F * FS)) / FS
    write(OUT / "PGM.wav", [at(line, t) * .8, at(line, t) * .8])
    print("音の素材ができた")


main()
