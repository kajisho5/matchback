<p align="center"><img src="brand/app-icon.svg" width="128" alt="matchbackのアイコン"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/matchback-wordmark-white.svg">
    <img src="brand/logo/matchback-wordmark-black.svg" height="48" alt="matchback">
  </picture>
</p>

<p align="center"><b>本番のスイッチングはそのまま、中身だけをカメラの元素材に差し替える</b><br>
ISO収録と元素材を入れると、1コマまで合わせたマルチカムのタイムラインができて、DaVinci Resolveに入ります。MacとWindowsで使えて、無料です。</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/releases/latest"><b>ダウンロード</b></a> ·
  <a href="#使う">使い方</a> ·
  <a href="#うまくいかないとき">うまくいかないとき</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kajisho5/matchback/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kajisho5/matchback/releases/latest"><img alt="最新のバージョン" src="https://img.shields.io/github/v/release/kajisho5/matchback?label=%E3%83%90%E3%83%BC%E3%82%B8%E3%83%A7%E3%83%B3&color=111113"></a>
  <a href="LICENSE"><img alt="ライセンス" src="https://img.shields.io/badge/%E3%83%A9%E3%82%A4%E3%82%BB%E3%83%B3%E3%82%B9-MIT-111113"></a>
</p>

![すべてのカメラが合ったときの画面。左半分がスイッチャーの収録、右半分がカメラの元素材で、1枚の絵としてつながっている](docs/images/ready.png)

## 何をするか

スイッチャーでISO収録しても、いちばんきれいな絵はカメラの中に残っています。差し替えたくても、録画の頭はカメラごとにばらばらで、切り替えの位置も合いません。
matchbackは、収録フォルダと元素材を入れるだけで、カットもアングルも収録どおりのまま、中身を元素材に差し替えたマルチカムのタイムラインを作ります。DaVinci Resolve Studio には、ボタン1つで送れます。

いま対応しているスイッチャーは、ATEMのISO収録（ATEM Mini Extreme ISO G2 など、収録フォルダに `.drp` ができる機種）です。

- **頭がそろっていなくても合う。** 音で当たりを付けて、最後は絵で1コマまで詰めます。TCをそろえておく必要はありません。
- **カメラは自動で見分ける。** 全カメラの素材を、名前もそのまま、まとめて入れられます。
- **音の無いカメラ、途中で切れた録画、分かれたファイルも扱う。** 録画が無い所は、スイッチャーの収録で埋めます。
- **決められないときは、そう言う。** 間違った位置を「合った」とは言いません。
- **元の素材は読むだけ。** 書き換えたり、外へ送ったりしません。

## 入れる

| | |
|---|---|
| Mac（macOS 13以降、AppleシリコンとIntel） | `matchback_…_macos.dmg` を開いて、アプリケーションに入れる |
| Windows（10、11） | `matchback_…_x64-setup.exe` を開く。「WindowsによってPCが保護されました」と出たら、「詳細情報」から「実行」 |

新しいバージョンが出ると、画面の上にボタンが出ます。1回押すと入れ替わります。

## 使う

1. **スイッチャーの収録フォルダをドロップする。** ATEMなら、`.drp` が入っている、いちばん外側のフォルダです。
2. **カメラの元素材をドロップする。** 全カメラぶんのフォルダを、まとめて入れられます。
3. **「DaVinciに送る」を押す。** 開いているプロジェクトに、新しいタイムラインが足されます。DaVinciが閉じていれば、開いて新しいプロジェクトを作ります。

モニターは、左半分がスイッチャーの収録、右半分が元素材の1枚の絵です。つながって見えれば合っています。

決められない素材があると、オレンジで出ます。右の欄でカメラを選び、「元素材をずらす」で絵をつなげてから「この位置で決める」を押してください。0.3秒以内まで寄せれば、あとは自動で1コマまで合わせます。

### Premiereで使う

「Premiere用に書き出す…」で書き出し、Premiereの「ファイル」＞「読み込み」で開きます。マルチカムのシーケンスと、カメラを段に分けたシーケンスの2つが入っています。

### キー

| キー | |
|---|---|
| スペース | 再生、止める |
| ← →（Shiftで1秒） | 1コマ動く |
| ↑ ↓ | 前と次のカット |
| Alt＋← →（Shiftで1秒） | 選んだ元素材をずらす |
| W | 左右で見くらべる |

## うまくいかないとき

**DaVinciに送れない。** DaVinciの「環境設定」＞「システム」＞「一般」で、「外部スクリプトに使用」を「ローカル」にして保存してください。

**無料のDaVinciを使っている。** 無料のDaVinciは、外からの指示を受け付けません。「ファイルに書き出す…」で書き出し、DaVinciの「ファイル」＞「読み込み」＞「タイムライン」で開いてください。

**素材が決められない。** 動きの少ない素材や、収録に映っていない素材は、自動では決めません。上の「使う」のとおりに手で合わせるか、「この素材は使わない」を押してください。そこは収録のままになります。

それでもうまくいかなかったときは、[Issues](https://github.com/kajisho5/matchback/issues) で教えてください。

## 確かめたことと、まだのこと

正解の分かっている架空の本番（カメラ4台、27カット、時計のずれるカメラ、音の無いカメラ、4K 29.97p、途中で切れた録画）を作って確かめています。

- 9,000コマで、ずれは最大1コマ。カットは全部一致。変更のたびに、自動で答え合わせをしています。
- DaVinci Resolve Studio 21.2（Windows）で書き出した動画の全コマを調べて、間違いは0でした。
- 1時間、261カットの長回しでも、全コマ1コマ以内でした。

まだ確かめていないこと：

- 本物のスイッチャーの収録と、実際のカメラの素材
- MacからDaVinciへ送る所
- Premiereと、無料のDaVinciでの読み込み

## 作る人へ

中身はRust、画面はReact、土台はTauri 2です。作り方と決まりは [AGENTS.md](AGENTS.md)、設計は [docs/SPEC.md](docs/SPEC.md) にあります。

## ライセンス

[MIT](LICENSE)。同梱しているFFmpegは LGPL 2.1 以降です（[使わせてもらっている物](THIRD-PARTY-NOTICES.md)）。

ATEM、DaVinci Resolve は Blackmagic Design の、Premiere は Adobe の製品です。matchback は、これらの会社とは関係のない個人の制作物です。
