#!/usr/bin/env bash
# ffmpeg と ffprobe を、Tauriが同梱する決まった名前で置く。
#
#   tools/sidecars.sh <Rustのターゲット> <ffmpeg-mac-arm64 などが並んだフォルダ>
set -euo pipefail
target="${1:?}" from="${2:?}"
to="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/binaries"
mkdir -p "$to"
for t in ffmpeg ffprobe; do
  case "$target" in
    universal-apple-darwin)
      cp "$from/ffmpeg-mac-arm64/$t" "$to/$t-aarch64-apple-darwin"
      cp "$from/ffmpeg-mac-x64/$t" "$to/$t-x86_64-apple-darwin"
      lipo -create -output "$to/$t-universal-apple-darwin" "$to/$t-aarch64-apple-darwin" "$to/$t-x86_64-apple-darwin"
      chmod +x "$to/$t"-*-apple-darwin ;;
    x86_64-pc-windows-msvc) cp "$from/ffmpeg-win-x64/$t.exe" "$to/$t-$target.exe" ;;
    x86_64-unknown-linux-gnu) cp "$from/$t" "$to/$t-$target" && chmod +x "$to/$t-$target" ;;
    *) echo "知らないターゲット: $target" >&2; exit 2 ;;
  esac
done
ls -la "$to"
