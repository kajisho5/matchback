#!/usr/bin/env bash
# アプリに同梱する ffmpeg と ffprobe を作る。
#
#   tools/ffmpeg/build.sh <作る物> <出力フォルダ>
#
# 作る物: mac-arm64 / mac-x64（Macで動かす） win-x64（Ubuntuで動かす） linux（開発用）
#
# matchback は素材を読むだけなので、書き出しの部品はほとんど入れない。GPLの部品
# （x264など）も入れないので、できるプログラムは LGPL 2.1 以降で配れる。
# 使ったソースは <出力フォルダ>/sources に置き、リリースに付ける。
#
# 要る物: Cコンパイラ、make。IntelとWindows用は nasm。Windows用は mingw-w64 と libz-mingw-w64-dev。
set -euo pipefail

VERSION=9.1
SHA256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433   # 公式の署名（FCF986EA…D67658D8）で確かめた物
URL="https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz"

target="${1:?使い方: build.sh mac-arm64|mac-x64|win-x64|linux 出力フォルダ}"
out="${2:?使い方: build.sh mac-arm64|mac-x64|win-x64|linux 出力フォルダ}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cache="${FFMPEG_CACHE:-$root/target/ffmpeg}"
jobs="$(sysctl -n hw.ncpu 2>/dev/null || nproc)"
sum() { if command -v shasum >/dev/null; then shasum -a 256 "$1"; else sha256sum "$1"; fi | cut -d' ' -f1; }

common=(
  --disable-autodetect --enable-zlib
  --disable-network --disable-doc --disable-debug --disable-ffplay --disable-devices
  --disable-encoders --enable-encoder=mjpeg,png,rawvideo,pcm_f32le,pcm_s16le
  --disable-muxers --enable-muxer=rawvideo,pcm_f32le,pcm_s16le,mjpeg,mpjpeg,image2,image2pipe,null
  --enable-static --disable-shared
)
exe=""
case "$target" in
  mac-arm64|mac-x64)
    arch=arm64; [ "$target" = mac-arm64 ] || arch=x86_64
    export MACOSX_DEPLOYMENT_TARGET=13.0
    extra=(--cc="clang -arch $arch" --arch="$arch" --target-os=darwin --enable-videotoolbox)
    [ "$(uname -m)" = "$arch" ] || extra+=(--enable-cross-compile)
    strip=(strip) ;;
  win-x64)
    exe=.exe
    extra=(--arch=x86_64 --target-os=mingw32 --cross-prefix=x86_64-w64-mingw32- --enable-cross-compile
      --enable-d3d11va --enable-dxva2 --pkg-config=false --extra-ldflags=-static)
    strip=(x86_64-w64-mingw32-strip) ;;
  linux)
    extra=()
    strip=(strip) ;;
  *) echo "知らない作る物: $target" >&2; exit 2 ;;
esac

stamp="$(sum "$0" | cut -c1-16)-$target"
work="$cache/$stamp"
src="$cache/ffmpeg-$VERSION.tar.xz"
mkdir -p "$cache"
if [ ! -f "$src" ] || [ "$(sum "$src")" != "$SHA256" ]; then
  curl -fsSL --retry 3 -o "$src.part" "$URL" && mv "$src.part" "$src"
fi
[ "$(sum "$src")" = "$SHA256" ] || { echo "ソースの中身が違います" >&2; exit 1; }

if [ ! -x "$work/bin/ffprobe$exe" ]; then
  rm -rf "$work"; mkdir -p "$work/build" "$work/bin"
  tar -xJf "$src" -C "$work/build" --strip-components=1
  ( cd "$work/build"
    ./configure "${common[@]}" "${extra[@]}" || { tail -n 30 ffbuild/config.log >&2; exit 1; }
    grep -q '^#define CONFIG_GPL 0' config.h && grep -q '^#define CONFIG_NONFREE 0' config.h && grep -q '^#define CONFIG_VERSION3 0' config.h || { echo "LGPLで配れない設定です" >&2; exit 1; }
    make -j"$jobs" "ffmpeg$exe" "ffprobe$exe" )
  "${strip[@]}" "$work/build/ffmpeg$exe" "$work/build/ffprobe$exe"
  cp "$work/build/ffmpeg$exe" "$work/build/ffprobe$exe" "$work/bin/"
  cp "$work/build/COPYING.LGPLv2.1" "$work/build/LICENSE.md" "$work/bin/"
  rm -rf "$work/build"
fi

rm -rf "$out"; mkdir -p "$out/sources"
cp "$work/bin/"* "$out/"
cp "$src" "$out/sources/"
cat > "$out/README.txt" <<EOF
matchback に同梱している ffmpeg と ffprobe

FFmpeg ${VERSION}（https://ffmpeg.org）を、matchback の tools/ffmpeg/build.sh で作った物です。
GPL の部品は入れていないので、LGPL 2.1 以降で使えます（COPYING.LGPLv2.1）。
作ったときのソースは、matchback の各リリースに付けています。

設定（${target}）:
  ${common[*]} ${extra[*]-}
EOF
ls -la "$out"
