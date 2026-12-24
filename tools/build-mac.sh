#!/usr/bin/env bash
# Mac用のアプリを作る（Appleシリコンと Intel の両方入り）。署名と公証は kajisho5/runway が行う。
#
#   tools/build-mac.sh [ffmpeg-mac-arm64 と ffmpeg-mac-x64 が並んだフォルダ]
#
# フォルダを渡さなければ、FFmpegも作るところから始める。
set -euo pipefail
cd "$(dirname "$0")/.."
ff="${1:-}"
if [ -z "$ff" ]; then
  ff=target/ffmpeg/mac
  command -v nasm >/dev/null || brew install nasm
  tools/ffmpeg/build.sh mac-arm64 "$ff/ffmpeg-mac-arm64"
  tools/ffmpeg/build.sh mac-x64 "$ff/ffmpeg-mac-x64"
fi
rustup toolchain install stable --profile minimal
rustup default stable
rustup target add aarch64-apple-darwin x86_64-apple-darwin
tools/sidecars.sh universal-apple-darwin "$ff"
npm ci
python3 tools/licenses.py src-tauri/resources/licenses.txt
npx tauri build --target universal-apple-darwin --bundles app
