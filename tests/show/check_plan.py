#!/usr/bin/env python3
"""合わせる処理の答え（matchback-cli --json）を、正解（world.py）と突き合わせる。

使い方: check_plan.py 答え.json
1コマでも違ったら失敗。合わせる処理の側は、このファイルも正解も読まない。
"""
import json
import re
import sys
from collections import Counter

import world as w

# 形式だけを替えた素材（formats.sh）も、同じ正解で確かめられるように、拡張子を外して比べる
name = lambda p: re.split(r"[\\/]", p)[-1].rsplit(".", 1)[0]
# インターレースの形式は、1コマに2つの瞬間が入る
INTERLACED = re.compile(r"\.(MXF|MTS)$", re.I)


def verify(d, show=print):
    bad = 0
    truth = {name(f[0]): c for c, v in w.CAMS.items() for f in v["files"]}
    for f in d["found"]:
        n = name(f["media"]["path"])
        if f["camera"] != truth[n] or f["status"] != "matched":
            bad += 1
            show(f"× {n}: カメラ{f['camera']} {f['status']}（正解は{truth[n]}）")
    if len(d["found"]) != len(truth):
        bad += 1
        show(f"× 元素材が{len(d['found'])}本（正解は{len(truth)}本）")
    plan, pgm = d["plan"], d["plan"]["program"]
    want = [(e[0] + (e[3] // 2 if e[1] == "mix" else 0), pgm if e[2] == w.SUPER else e[2]) for e in w.EVENTS]
    got = [(c["start"], c["angle"]) for c in plan["cuts"]]
    show(f"切り替え {len(got)}か所: {'全部一致' if got == want else '不一致'}")
    bad += got != want
    first = {name(f[0]): f[1] for c in w.CAMS for f in w.recorded(c)}
    last = {name(f[0]): f[2] for c in w.CAMS for f in w.recorded(c)}
    air_plan = w.on_air()
    for cam, spec in w.CAMS.items():
        half = spec["half"] or any(INTERLACED.search(p["path"]) for p in plan["angles"][str(cam)]["pieces"] if p["kind"] == "original")
        fps = 30000 / 1001 if half else w.F
        on = {k for k, (a, b, _) in enumerate(air_plan) if cam in (a, b)}
        diff, air, hole, must, at = Counter(), Counter(), 0, 0, 0
        for p in plan["angles"][str(cam)]["pieces"]:
            if p["start"] != at or p["end"] <= p["start"]:
                bad += 1
                show(f"× カメラ{cam}: {at}コマ目で並びが途切れている {p}")
            at = p["end"]
            for k in range(p["start"], p["end"]):
                t = w.seen(cam, k)
                have = any(first[name(f[0])] <= t < last[name(f[0])] for f in w.recorded(cam))
                if p["kind"] == "iso":
                    hole += 1
                    must += not have
                    continue
                i = p["src"] + int((k - p["start"]) * fps / w.F + 1e-6)
                d_ = (first[name(p["path"])] + i * (2 if half else 1) - t) // (2 if half else 1)
                diff[d_] += 1
                if k in on:
                    air[d_] += 1
        if at != w.N:
            bad += 1
            show(f"× カメラ{cam}: 最後まで埋まっていない（{at} / {w.N}）")
        show(f"カメラ{cam}: 全コマの差 {dict(sorted(diff.items()))} 映っている所 {dict(sorted(air.items()))} ISOで埋めた {hole}（元素材が無いのは{must}）")
        bad += sum(v for d_, v in diff.items() if abs(d_) > 1) + max(0, hole - must - 12)
    seen = [s for s in plan["slips"] if s["seen"]]
    show(f"1コマ詰めた所 {len(plan['slips'])}（映っている最中 {len(seen)}）")
    return bad + len(seen)


if __name__ == "__main__":
    n = verify(json.load(open(sys.argv[1], encoding="utf-8")))
    print("合格" if n == 0 else f"不合格 {n}")
    sys.exit(n != 0)
