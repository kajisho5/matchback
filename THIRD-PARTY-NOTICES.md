# 同梱ソフトウェアのライセンス / Third-party notices

matchback 本体は MIT ライセンスです（[LICENSE](LICENSE)）。次の物を使っています。

## FFmpeg

素材から音と絵を取り出すために、[FFmpeg](https://ffmpeg.org) の `ffmpeg` と `ffprobe` を、別のプログラムとして同梱しています。
ライセンスは GNU LGPL 2.1 以降です。GPL の部品は入れていません。

- 作り方と設定：[tools/ffmpeg/build.sh](tools/ffmpeg/build.sh)
- ソース：各リリースに `ffmpeg-9.1.tar.xz` を付けています。中身は変えていません。
- 入れ替え：アプリの中の `ffmpeg` と `ffprobe` を、自分で作った物に置き換えて使えます。

## iso-assemble

ATEM のスイッチング情報（`.drp`）の読み方は、iso-assemble を参考にしました。

> MIT License
>
> Copyright (c) 2026 ISO Assemble contributors
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Outfit

ロゴの文字は、[Outfit](https://github.com/Outfitio/Outfit-Fonts)（SIL Open Font License 1.1）の SemiBold の線を使っています。書体のファイルは入れていません。

## Rust と画面の部品

Tauri、React など。すべての一覧とライセンス文は、アプリの中の `licenses.txt` に入っています（`tools/licenses.py` で作ります）。

---

ATEM、DaVinci Resolve は Blackmagic Design の、Premiere は Adobe の製品です。matchback は、これらの会社とは関係のない個人の制作物です。
