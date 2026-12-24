#!/usr/bin/env bash
# ページで使う文字だけの書体を public/fonts に作る。文を変えたら動かす（check.mjs が足りない文字を見つける）。
# 使い方: scripts/fonts.sh <NotoSansCJK の .ttc があるフォルダ> <Inter の .otf があるフォルダ>
# 要る物: pip install fonttools brotli
set -euo pipefail
cd "$(dirname "$0")/.."
noto=$1 inter=$2 out=public/fonts
cat src/words/*.ts | python3 -c 'import sys; print("".join(sorted({c for c in sys.stdin.read() if ord(c) > 0x7e} | {chr(c) for c in range(0x20, 0x7f)})), end="")' > "$out/chars.txt"
for w in Medium:500 Bold:700; do
  pyftsubset "$noto/NotoSansCJK-${w%:*}.ttc" --font-number=0 --text-file="$out/chars.txt" --flavor=woff2 --layout-features='*' --output-file="$out/jp-${w#*:}.woff2"
  pyftsubset "$inter/Inter-${w%:*}.otf" --unicodes='U+0020-007E,U+2018-201D,U+2026' --flavor=woff2 --output-file="$out/inter-${w#*:}.woff2"
done
