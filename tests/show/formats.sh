#!/usr/bin/env bash
# 架空の本番の元素材を、実際のカメラが作る形式に作り直す。絵と音の中身は build.sh の物と同じ。
#
#   tests/show/formats.sh   （work/media から work/formats を作る）
#
# カメラ1：業務用カメラの MXF（XDCAM HD422、インターレース、タイムコード入り）
# カメラ2：HEVC 10bit。Logで撮った色（スイッチャーには普通の色で送っている）
# カメラ3：HEVC 4:2:2 10bit の MOV
# カメラ4：家庭用カメラの MTS（AVCHD、インターレース）
set -euo pipefail
cd "$(dirname "$0")/work"
from="media/カメラ素材" to="formats/カメラ素材"
mkdir -p "$to"
f() { ffmpeg -hide_banner -nostdin -v error -y "$@"; }
find "$from" -type f | sort | while read -r x; do
  n=$(basename "${x%.*}")
  i="tinterlace=interleave_top,fieldorder=tff"
  case "$n" in
    A001_*) f -i "$x" -map 0:v:0 -map 0:a:0 -vf "$i,scale=1920:1080:interl=1" -r 30000/1001 -c:v mpeg2video -pix_fmt yuv422p -flags +ildct+ilme -b:v 50M -minrate 50M -maxrate 50M -bufsize 36408333 -g 15 -bf 2 -c:a pcm_s24le -ar 48000 -timecode "10:20:30;00" "$to/$n.MXF" ;;
    C000*) f -i "$x" -map 0:v:0 -map "0:a?" -vf "format=yuv420p10le,curves=all='0/0.09 0.25/0.34 0.5/0.46 0.75/0.55 1/0.61',eq=saturation=0.45,format=yuv420p10le" -c:v libx265 -preset ultrafast -crf 24 -tag:v hvc1 -x265-params log-level=none -c:a copy "$to/$n.MP4" ;;
    P1000*) f -i "$x" -map 0:v:0 -map "0:a?" -c:v libx265 -preset ultrafast -crf 24 -pix_fmt yuv422p10le -tag:v hvc1 -x265-params log-level=none -c:a copy "$to/$n.MOV" ;;
    DSC_*) f -i "$x" -map 0:v:0 -map "0:a?" -vf "$i" -r 30000/1001 -c:v libx264 -preset veryfast -crf 22 -g 15 -keyint_min 15 -sc_threshold 0 -bf 2 -flags +ildct+ilme -x264opts tff=1 -pix_fmt yuv420p -c:a ac3 -b:a 256k -f mpegts -mpegts_m2ts_mode 1 "$to/$n.MTS" ;;
  esac
  echo "$n"
done
