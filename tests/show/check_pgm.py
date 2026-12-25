#!/usr/bin/env python3
"""PGM収録だけで作った答え（matchback-cli --json）を、正解（world.py）と突き合わせる。

使い方: check_pgm.py 答え.json

1フレームごとに、使った素材が正解のカメラの、正解のフレームかを見る。違うカメラが1フレームでもあれば失敗。
PGMの映像のままでよいのは、混ざっている間とその前後、カメラ以外の画面、録画の無い時間だけ。
"""
import json
import re
import sys

import world as w

name = lambda p: re.split(r"[\\/]", p)[-1].rsplit(".", 1)[0]
# 混ざり始めの前は、数フレーム広めにPGMのままにしてよい
NEAR = 14
# 混ざり終わったあとは、PGMの圧縮で前の絵の跡が残り、次のキーフレームで消える。そこまではPGMのままでよい
TRACE = 45


def main():
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    plan, bad = d["plan"], 0
    truth = {name(f[0]): c for c, v in w.CAMS.items() for f in v["files"]}
    recorded = {name(f): (c, a, b) for c in w.CAMS for f, a, b in w.recorded(c)}
    groups = {}
    for f in d["found"]:
        n = name(f["media"]["path"])
        if f["status"] != "matched":
            bad += 1
            print(f"× {n}: 同期できていない")
        groups.setdefault(f["camera"], set()).add(truth[n])
    if len(d["found"]) != len(truth) or len(groups) != len(w.CAMS) or any(len(g) != 1 for g in groups.values()):
        bad += 1
        print(f"× カメラの分け方が違う {groups}")
    air = w.on_air()
    soft = set()
    for k, (_, b, _) in enumerate(air):
        if b is not None:
            soft.update(range(k - NEAR, k + TRACE + 1))
    wrong, off, kept, spare = 0, 0, 0, 0
    pieces = {int(c): a["pieces"] for c, a in plan["angles"].items()}
    for cut in plan["cuts"]:
        for k in range(cut["start"], cut["end"]):
            cam, mix, _ = air[k]
            have = cam != w.SUPER and any(c == cam and a <= w.seen(cam, k) < b for c, a, b in recorded.values())
            if cut["angle"] == plan["program"]:
                kept += 1
                spare += have and k not in soft
                continue
            p = next((p for p in pieces[cut["angle"]] if p["start"] <= k < p["end"]), None)
            if p is None or recorded[name(p["path"])][0] not in ({cam} if mix is None else {cam, mix}):
                wrong += 1
                continue
            c, first, _ = recorded[name(p["path"])]
            half = 2 if w.CAMS[c]["half"] else 1
            i = p["src"] + int((k - p["start"]) * w.F / half / w.F + 1e-6)
            off += abs(i - (w.seen(c, k) - first) // half) > 1
    print(f"違うカメラ {wrong}フレーム、2フレーム以上のずれ {off}フレーム、PGMのまま {kept}フレーム（うち余分 {spare}）")
    # はっきりしたカットは、1フレームも違わないこと
    hard = [e[0] for e in w.EVENTS if e[1] == "cut"]
    starts = {c["start"] for c in plan["cuts"]}
    lost = [k for k in hard if k not in starts]
    print(f"カット {len(hard)}か所のうち {len(hard) - len(lost)}か所が一致 {lost or ''}")
    bad += wrong + off + spare + len(lost)
    print("合格" if bad == 0 else "不合格")
    sys.exit(bad != 0)


main()
