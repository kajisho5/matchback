<p align="center"><img src="brand/app-icon.svg" width="128" alt="matchbackのアイコン"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/matchback-wordmark-white.svg">
    <img src="brand/logo/matchback-wordmark-black.svg" height="48" alt="matchback">
  </picture>
</p>

<p align="center"><b>スイッチングはそのまま、映像だけをカメラの元素材に差し替える</b><br>
スイッチャーの収録と元素材を読み込むと、フレーム単位で同期したマルチカムのタイムラインができて、DaVinci ResolveやPremiere Proに渡せます。MacとWindowsで使えて、無料です。</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/releases/latest"><b>ダウンロード</b></a> ·
  <a href="https://kajisho5.github.io/matchback/">ホームページ</a> ·
  <a href="#使い方">使い方</a> ·
  <a href="#困ったとき">困ったとき</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kajisho5/matchback/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kajisho5/matchback/releases/latest"><img alt="最新のバージョン" src="https://img.shields.io/github/v/release/kajisho5/matchback?label=%E3%83%90%E3%83%BC%E3%82%B8%E3%83%A7%E3%83%B3&color=111113"></a>
  <a href="LICENSE"><img alt="ライセンス" src="https://img.shields.io/badge/%E3%83%A9%E3%82%A4%E3%82%BB%E3%83%B3%E3%82%B9-MIT-111113"></a>
</p>

![全カメラの同期が終わった画面。モニターの左半分がPGM、右半分がカメラの元素材で、1枚の映像としてつながっている](docs/images/ready-ja.png)

## できること

スイッチャーでISO収録しても、いちばん高画質の映像はカメラの中に残っています。差し替えたくても、録画の頭はカメラごとにばらばらで、カットの位置も合いません。
matchbackは、収録フォルダと元素材を読み込むだけで、カットもアングルも収録どおりのまま、映像を元素材に差し替えたマルチカムのタイムラインを作ります。DaVinci Resolve Studioには、ボタン1つで送れます。

使えるスイッチャーの収録は、次のどちらかです。

- **ISO収録**：ATEM（ATEM Mini Extreme ISO G2 など、収録フォルダに `.drp` ができる機種）
- **PGM収録だけ**：機種は問いません。PGMの映像を元素材と見比べて、カットの位置とカメラを検出します

特長は次のとおりです。

- **TCがそろっていなくても同期できる。** 音声で大まかな位置を決め、映像で1フレームまで合わせます。
- **カメラは自動で判別する。** 全カメラの素材を、ファイル名もそのまま、まとめて読み込めます。
- **ISO収録が無くても使える。** PGM収録のファイル1本から、カットを検出します。ディゾルブ、PinP、テロップの重なった所は、PGMの映像のまま残します。
- **音声の無い素材、途中で止まった録画、分割されたファイルも扱える。** 元素材の無い区間は、ISO収録かPGM収録で埋めます。
- **確信が持てないときは「要確認」にする。** 間違った位置を「同期した」とは言いません。
- **元のファイルは読み取るだけ。** 変更や、外部への送信はしません。

画面は日本語と英語です。パソコンの言語に合わせて切り替わります。

## インストール

| | |
|---|---|
| Mac（macOS 13以降、AppleシリコンとIntel） | `matchback_…_macos.dmg` を開いて、アプリケーションにドラッグ |
| Windows（10、11） | `matchback_…_x64-setup.exe` を開く。「WindowsによってPCが保護されました」と出たら、「詳細情報」から「実行」 |

新しいバージョンが出ると、画面の上にボタンが出ます。1回押すと更新されます。

## 使い方

1. **スイッチャーの収録を、左にドロップする。** ATEMのISO収録なら、`.drp` が入っている、いちばん上の階層のフォルダです。ISO収録が無ければ、PGM収録のファイルです。
2. **カメラの元素材を、右にドロップする。** 全カメラ分のフォルダを、まとめて読み込めます。
3. **「DaVinciに送る」を押す。** 開いているプロジェクトに、新しいタイムラインが追加されます。DaVinciが起動していなければ、起動して新規プロジェクトを作ります。

ISO収録で音声が見つかれば、PGM動画やカメラの元素材がなくても書き出せます。「ISO収録のカメラ別WAV」は `Audio Source Files` にあるISO動画と同名のWAVを使います。「ISO動画内の音声」は `Video ISO Files` 内の動画の音声を使います。複数の動画に同じ音声がある場合に備え、編集用タイムラインでは収録時間の最も長い1台だけを有効にします。PGMがないと、合成などPGMでしか再現できない映像は空白になります。

DaVinci向けの音声は、送信・書き出し時に選べます。「PGM＋カメラの元素材」を選ぶと、同期したカメラの音声もマルチカム内に残します。編集用タイムラインではPGMだけが有効です。カメラの音声を使うときは、必要な音声クリップを有効にしてください。 以前のタイムラインはそのまま残るので、同じ収録をもう一度送ってください。

モニターは、左がISO収録（無ければPGM収録）、右が元素材です。境目で映像がつながって見えれば、同期しています。

自動で同期できない素材は、オレンジの「要確認」になります。右の欄でカメラを選び、「オフセット」で映像をつなげてから、「この位置で確定」を押してください。0.3秒以内まで寄せれば、あとは自動で1フレームまで合わせます。

くわしい使い方は、アプリの「ヘルプ」にあります。

### Premiere Proと、無料のDaVinci Resolve

「ファイル」＞「Premiere用に書き出し…」または「DaVinci用に書き出し…」で保存したファイルを、編集ソフトで読み込みます。Premiere用のファイルには、マルチカムのシーケンスと、カメラ別にトラックを分けたシーケンスの2つが入っています。

### おもなショートカット

| キー | |
|---|---|
| スペース | 再生／停止 |
| ← →（Shiftで1秒） | 1フレーム戻る／進む |
| ↑ ↓ | 前／次のカット |
| Alt（Macは Option）＋← →（Shiftで1秒） | 選択した素材を1フレーム動かす |
| W | ワイプで比較 |
| Ctrl＋S（Macは ⌘S） | プロジェクトを保存 |

## 困ったとき

**DaVinciに送れない。** DaVinciの「環境設定」＞「システム」＞「一般」で、「外部スクリプトに使用」を「ローカル」にして保存してください。

**無料のDaVinciを使っている。** 無料のDaVinci Resolveは、外部からの操作に対応していません。「DaVinci用に書き出し…」で保存し、DaVinciの「ファイル」＞「読み込み」＞「タイムライン…」で開いてください。

**自動で同期できない素材がある。** 動きの少ない素材や、スイッチャーの収録に映っていない素材は「要確認」になります。上の手順で手動で合わせるか、「この素材を使わない」を押してください。その区間は、ISO収録かPGM収録のままになります。

**PGM収録だけで使うと、「PGMのまま」の区間が多い。** テロップやロゴが常に重なっている本番では、差し替えられる区間が少なくなります。

それでも直らないときは、アプリの「ヘルプ」＞「不具合を報告…」から知らせてください。

## 検証の状況

正解の分かっている架空の本番（カメラ4台、27カット、クロックのずれるカメラ、音声の無い素材、4K 29.97p、途中で止まった録画）を作って確かめています。

- 9,000フレームで、ずれは最大1フレーム。カットは全部一致。変更のたびに、自動で答え合わせをしています。
- 同じ本番を、XDCAMのMXF（1080i）、AVCHDのMTS（1080i）、HEVC 10bit 4:2:2 に替えても、全部の素材が同期して、同じ答え合わせに合格しました。
- DaVinci Resolve Studio 21.2（Windows）で書き出した動画の全フレームを調べて、間違いは0でした。
- PGM収録だけを使っても、はっきりしたカットは25か所全部がフレーム単位で一致し、違うカメラを当てはめたフレームは0でした。
- 1時間、261カットの収録でも、全フレームが1フレーム以内でした。

まだ確かめていないこと：

- 本物のスイッチャーの収録と、実際のカメラの素材
- MacからDaVinciへの送信
- Premiere Proと、無料のDaVinci Resolveでの読み込み

## 開発

中身はRust、画面はReact、土台はTauri 2です。作り方と決まりは [AGENTS.md](AGENTS.md)、設計は [docs/SPEC.md](docs/SPEC.md) にあります。

## ライセンス

[MIT](LICENSE)。同梱しているFFmpegは LGPL 2.1 以降です（[同梱ソフトウェアのライセンス](THIRD-PARTY-NOTICES.md)）。

ATEM、DaVinci Resolve は Blackmagic Design の、Premiere Pro は Adobe の製品です。matchback は、これらの会社とは関係のない個人の制作物です。
