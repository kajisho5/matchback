#!/usr/bin/env bash
# 正解の分かっている架空の本番を、work/media に作る。2コアで10分ほどかかる。
#
# 出てくる人も曲も団体も架空。司会の声は音声合成（pyopenjtalk）、曲はその場で打ち込んだ物。
# 要る物: gcc、ffmpeg、python3 と numpy scipy opencv-python-headless pyopenjtalk
set -euo pipefail
cd "$(dirname "$0")"
gcc -O3 -shared -fPIC -o libscene.so scene.c -lm
python3 make_audio.py
python3 make_video.py pgm
python3 make_video.py drp
(python3 make_video.py cam 1 && python3 make_video.py cam 4 && python3 make_video.py program) & a=$!
(python3 make_video.py cam 2 && python3 make_video.py cam 3) & b=$!
wait $a && wait $b
du -sh work/media/*
