#!/usr/bin/env python3
"""同梱する部品のライセンスを1つのファイルにまとめる。

使い方: tools/licenses.py 出力ファイル
Rustの部品（cargo metadata）と、画面の部品（package-lock.json の dependencies）を集める。
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAMES = ("license", "licence", "copying", "notice", "copyright")


def texts(folder: Path):
    if not folder.is_dir():
        return []
    files = sorted(p for p in folder.iterdir() if p.is_file() and p.name.lower().startswith(NAMES))
    return [t for p in files if (t := p.read_text(encoding="utf-8", errors="replace").strip())]


def rust():
    raw = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT, check=True, capture_output=True).stdout
    d = json.loads(raw)
    nodes = {n["id"]: n for n in d["resolve"]["nodes"]}
    pkgs = {p["id"]: p for p in d["packages"]}
    # 配る物に入る部品だけ。ビルドの道具と、テストだけで使う物は除く
    todo, seen = [p["id"] for p in d["packages"] if p["name"] == "matchback"], set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        todo += [x["pkg"] for x in nodes[i]["deps"] if any(k["kind"] is None for k in x["dep_kinds"])]
    for i in seen:
        p = pkgs[i]
        if p["source"]:
            yield p["name"], p["version"], p["license"] or "", texts(Path(p["manifest_path"]).parent)


def web():
    lock = json.loads((ROOT / "package-lock.json").read_text(encoding="utf-8"))["packages"]
    todo, seen = list(lock[""]["dependencies"]), set()
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        p = lock[f"node_modules/{n}"]
        todo += list(p.get("dependencies", {}))
        yield n, p["version"], p.get("license", ""), texts(ROOT / "node_modules" / n)


def main():
    out = ["matchback に入っている部品と、そのライセンス", "", (ROOT / "THIRD-PARTY-NOTICES.md").read_text(encoding="utf-8").strip(), ""]
    parts = sorted({(n, v): (lic, t) for n, v, lic, t in [*rust(), *web()]}.items())
    out += ["-" * 72, "部品の一覧", ""] + [f"{n} {v}  {lic}" for (n, v), (lic, _) in parts] + [""]
    same = {}
    for (n, v), (_, t) in parts:
        for x in t:
            same.setdefault(x, []).append(f"{n} {v}")
    for x, who in same.items():
        out += ["-" * 72, "、".join(who), "", x, ""]
    Path(sys.argv[1]).parent.mkdir(parents=True, exist_ok=True)
    Path(sys.argv[1]).write_text("\n".join(out), encoding="utf-8")
    print(f"部品{len(parts)}個、ライセンス文{len(same)}種類")


main()
