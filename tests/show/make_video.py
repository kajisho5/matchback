"""元素材・ISO・本線の動画と、切り替えの記録（.drp）を作る。
使い方: python3 make_video.py pgm | cam 1 | program | drp（まとめて作るのは build.sh）

環境変数 SHOW_SCALE=0.5 で、縦横を半分にして作る（CI用。合わせる処理は絵を小さくして見るので、結果は変わらない）。"""
import json, os, subprocess, sys
from pathlib import Path
import cv2
import numpy as np
import world as w
import scene

ROOT = Path("work/media"); AUD = Path("work/audio")
ATEM = ROOT / w.SHOW; ORI = ROOT / "カメラ素材"
R = "60000/1001"
SCALE = float(os.environ.get("SHOW_SCALE", "1"))
size_of = lambda wh: tuple(round(x * SCALE / 2) * 2 for x in wh)


def pipe(path, size, rate, audio, vopts, aopts, tc):
    path.parent.mkdir(parents=True, exist_ok=True)
    cmd = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w.LOW_W}x{w.LOW_H}", "-r", rate, "-i", "-",
           *sum((["-i", str(a)] for a in audio), []),
           "-vf", f"scale={size[0]}:{size[1]}:flags={"fast_bilinear" if size[0] > 2000 else "bicubic"}:out_color_matrix=bt709:out_range=tv", *vopts,
           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", *aopts,
           *(["-timecode", tc] if tc else []), str(path)]
    return subprocess.Popen(cmd, stdin=subprocess.PIPE)


def close(p):
    p.stdin.close()
    if p.wait():
        raise SystemExit("書き出しに失敗")


H264 = ["-c:v", "libx264", "-preset", "veryfast", "-crf", "27", "-g", "60", "-bf", "0", "-pix_fmt", "yuv420p", "-threads", "1"]
VOPT = {"h264": H264, "h264b": [*H264[:7], "30", "-bf", "2", *H264[10:]],
        "hevc": ["-c:v", "libx265", "-preset", "ultrafast", "-crf", "27", "-pix_fmt", "yuv420p10le", "-tag:v", "hvc1",
                 "-x265-params", "log-level=error:keyint=30:pools=1:frame-threads=1"]}
VOPT["uhd"] = ["-c:v", "libx264", "-preset", "ultrafast", "-crf", "34", "-g", "30", "-bf", "0", "-pix_fmt", "yuv420p", "-threads", "2"]
AOPT = {"pcm4": ["-map", "0:v", "-map", "1:a", "-c:a", "pcm_s24le"],
        "aac2": ["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "192k"],
        "silent": ["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "128k"],
        "mono4": ["-filter_complex", "[1:a]asplit=4[a][b][c][d];" + ";".join(f"[{x}]pan=mono|c0=c{i}[m{i}]" for i, x in enumerate("abcd")),
                  "-map", "0:v", *sum((["-map", f"[m{i}]"] for i in range(4)), []), "-c:a", "pcm_s24le"]}


def part_of(k):
    return (1, 0, w.PART) if k < w.PART else (2, w.PART, w.N)


def cut_pgm():
    """本線の音をATEMの2分割に合わせて切る。"""
    for n, a, b in ((1, 0, w.PART), (2, w.PART, w.N)):
        s, e = round(a / w.F * w.FS), round(b / w.F * w.FS)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(AUD / "PGM.wav"), "-af", f"atrim=start_sample={s}:end_sample={e},asetpts=PTS-STARTPTS",
                        "-c:a", "pcm_s24le", str(AUD / f"PGM {n:02d}.wav")], check=True)


def iso_pipe(path, n, k0):
    return pipe(path, size_of((1920, 1080)), R, [AUD / f"PGM {n:02d}.wav"],
                [*H264[:5], "30", *H264[6:]], AOPT["aac2"], w.frame_to_tc(w.tc_to_frame(w.START_TC) + k0))


def camera(cam):
    c = w.CAMS[cam]; files = w.recorded(cam); half = c["half"]
    want = {}
    for k in range(w.N):
        want.setdefault(w.seen(cam, k), []).append(k)
    lo = min(files[0][1], min(want)); hi = max(files[-1][2], max(want) + 1)
    pipes, iso, cur = {}, {}, None
    for j in range(lo, hi, 2 if half else 1):
        rec = next((f for f in files if f[1] <= j < f[2]), None)
        if rec is None and j not in want:
            continue
        clean = scene.frame(cam, j)
        for k in want.get(j, []):
            n, a, _ = part_of(k)
            if n not in iso:
                for q in iso.values(): close(q)
                iso = {n: iso_pipe(ATEM / "Video ISO Files" / f"{w.SHOW} CAM {cam} {n:02d}.mp4", n, a)}
            iso[n].stdin.write(scene.stamp(scene.hdmi(clean, cam), 1, cam, k, f"ISO CAM{cam} {k:05d}", True).tobytes())
        if rec:
            if cur != rec[0]:
                for q in pipes.values(): close(q)
                cur = rec[0]; tc = c["tc"]
                pipes = {cur: pipe(ORI / c["folder"] / cur, size_of(c["size"]), "30000/1001" if half else R, [AUD / f"{Path(cur).stem}.wav"],
                                   VOPT[c["codec"]], AOPT[c["sound"]], tc)}
            pipes[cur].stdin.write(scene.stamp(clean, 0, cam, j, f"ORIGINAL CAM{cam} {j:05d}", False).tobytes())
    for q in [*pipes.values(), *iso.values()]: close(q)
    (ATEM / "Audio Source Files").mkdir(parents=True, exist_ok=True)
    for n in (1, 2):
        (ATEM / "Audio Source Files" / f"{w.SHOW} CAM {cam} {n:02d}.wav").write_bytes((AUD / f"ATEM CAM {cam} {n:02d}.wav").read_bytes())
    print("カメラ", cam, "完了", flush=True)


def program():
    plan = w.on_air(); p = None
    for k, (a, b, mix) in enumerate(plan):
        n, k0, _ = part_of(k)
        if k in (0, w.PART):
            if p: close(p)
            p = iso_pipe(ATEM / f"{w.SHOW} {n:02d}.mp4", n, k0)
        if a == w.SUPER:
            img = np.vstack([np.hstack([cv2.resize(scene.iso(c, k), (320, 180), interpolation=cv2.INTER_AREA) for c in r]) for r in ((1, 2), (3, 4))])
        else:
            img = scene.iso(a, k)
            if b: img = cv2.addWeighted(img, 1 - mix, scene.iso(b, k), mix, 0)
        p.stdin.write(scene.stamp(img, 1, 0, k, f"PROGRAM {k:05d}", True).tobytes())
    close(p); print("本線 完了", flush=True)


def drp():
    """Blackmagicのデモの .drp と同じ構成（1行1件のJSON）で書く。"""
    T0 = w.tc_to_frame(w.START_TC); tc = lambda k: w.frame_to_tc(T0 + k)
    src = [dict(name="Black", type="Color", color=dict(h=0.0, s=0.0, l=0.0), _index_=0)]
    for c in w.CAMS:
        src.append(dict(name=f"Camera {c}", type="Video", volume="Media", projectPath=w.SHOW,
                        file=f"Video ISO Files/{w.SHOW} CAM {c} 01.mp4", startTimecode=tc(0), _index_=c))
    src.append(dict(name="Super Source", type="SuperSource", _index_=w.SUPER))
    me = dict(onAir=True, source=1, transitionBackground=True, transitionActive=False, transitionPosition=1.0, transitionType="Mix",
              fadeToBlack="Inactive", ftbSource=0, upstreamKeys=[dict(keyType="DVE", onAir=False, isTied=False, fillSource=1, keySource=0, _index_=0)], _index_=0)
    rows = [(0, dict(version=1, masterTimecode=tc(0), videoMode="1080p59.94", sources=src, mixEffectBlocks=[me],
                     downstreamKeys=[dict(onAir=False, isTied=False, fillSource=0, keySource=0, _index_=0)], recordingId="a1b2c3d4"))]
    for ev in w.EVENTS[1:]:
        k = ev[0]
        if ev[1] == "mix":
            rows.append((k, dict(masterTimecode=tc(k), mixEffectBlocks=[dict(transitionActive=True, transitionPosition=0.0, _index_=0)])))
            k += ev[3]
            rows.append((k, dict(masterTimecode=tc(k), mixEffectBlocks=[dict(source=ev[2], transitionActive=False, transitionPosition=1.0, _index_=0)])))
        else:
            rows.append((k, dict(masterTimecode=tc(k), mixEffectBlocks=[dict(source=ev[2], _index_=0)])))
    rows.append((w.PART, dict(masterTimecode=tc(w.PART), sources=[dict(file=f"Video ISO Files/{w.SHOW} CAM {c} 02.mp4", startTimecode=tc(w.PART), _index_=c) for c in w.CAMS])))
    rows.append((w.N, dict(masterTimecode=tc(w.N), mixEffectBlocks=[dict(onAir=False, _index_=0)])))
    rows.sort(key=lambda r: r[0])
    ATEM.mkdir(parents=True, exist_ok=True)
    (ATEM / f"{w.SHOW}.drp").write_text("".join(json.dumps(r, separators=(",", ":")) + "\n" for _, r in rows), encoding="utf-8")
    print("切り替え記録", len(rows), "行")


if sys.argv[1] == "cam": camera(int(sys.argv[2]))
elif sys.argv[1] == "program": program()
elif sys.argv[1] == "pgm": cut_pgm()
else: drp()
