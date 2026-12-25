# matchback

スイッチャーのISO収録を、カメラの元素材に差し替えたマルチカムのタイムラインにするアプリ。MacとWindows。読めるのは、ATEMのISO収録と、PGM収録のファイル（ISO収録が無いとき）。
使うのは、AIを使わない映像編集の人。説明を読まずに1人で使えることを、いちばん大事にする。

## 先に読むもの

- `docs/SPEC.md` 何を作るか、守ること
- `docs/DESIGN.md` 画面の決まり。画面を直す前に必ず読む
- `docs/DECISIONS.md` 決めたことと、その理由。勝手に変えない
- `docs/DAVINCI.md` DaVinciの実機で確かめた動き。`engine/src/resolve/` を直す前に必ず読む

## 置き場所

- `engine/` 合わせる処理、書き出し、DaVinciへの送信。画面のことは知らない。検査用のコマンド `matchback-cli` 付き
- `src-tauri/` アプリの本体。状態（`desk.rs`）、裏の仕事（`worker.rs`）、モニターの絵と音（`picture.rs`、`player.rs`）
- `src/` 画面（React）。Rustから届いた状態を映して、押されたことを返すだけ。言葉は `src/words/`（日本語と英語）、メニューとキーは `src/menu.ts`
- `tests/show/` 正解の分かっている架空の本番を作るスクリプトと、答え合わせ（ISO収録は `check_plan.py`、PGM収録だけは `check_pgm.py`）
- `tests/ui/` 画面に見えている物を、全部押す試験。はみ出しも日本語と英語で見る
- `installer/` Windowsのインストールの画面の絵と、dmgの窓。絵は `brand/make.py` が書く
- `tests/app/` できたアプリを開いて、合わせさせる試験と、自動アップデートの試験
- `site/` ホームページ（Astro）。決まりは `site/README.md`
- `tools/` FFmpegづくり、ライセンスの一覧、配布

## 動かす

```bash
tools/ffmpeg/build.sh linux target/ffmpeg/out-linux && tools/sidecars.sh x86_64-unknown-linux-gnu target/ffmpeg/out-linux
npm ci && python3 tools/licenses.py src-tauri/resources/licenses.txt
npx tauri dev          # アプリ
cargo test && npm test # 計算と、「次は」の1行
npm run build && python3 tests/ui/press.py # 見えている物を全部押す
tests/show/build.sh    # 架空の本番を作る（10分ほど）
cargo run --release -- "tests/show/work/media/TESTSHOW 1224" "tests/show/work/media/カメラ素材" --json answer.json && python3 tests/show/check_plan.py answer.json
cargo run --release -- "tests/show/work/media/TESTSHOW 1224/TESTSHOW 1224 01.mp4" "tests/show/work/media/カメラ素材" --json pgm.json && python3 tests/show/check_pgm.py pgm.json
```

## 守ること

- 間違った位置を「同期した」と言わない。自信が無ければ「要確認」と出す。
- PGM収録だけのとき、違うカメラを当てはめない。言い切れない区間は、PGMの映像のまま残す（`engine/src/cuts.rs`）。
- 元の素材は読むだけ。素材のフォルダに何も書かない。外へ何も送らない（新しいバージョンの確認だけは、公開ファイルを1つ読む）。
- 合わせ方やカットの見つけ方を変えたら、`tests/show` の答え合わせを両方通し、`src-tauri/src/keep.rs` の `LOGIC` を1つ増やす。
- DaVinciの動きを推測で書かない。実機で確かめて `docs/DAVINCI.md` に足す。
- 黄色は「選んでいる物」と「次にやること1つ」だけに使う。
- 見えている物は、押せるようにする。押せないときは理由を出す（`docs/DESIGN.md` の「押せる物」）。
- 画面の言葉は、編集ソフトとスイッチャーの用語にそろえる（`docs/DESIGN.md` の「言葉」）。文を足したら、日本語と英語の両方を書く。Rustの文は `text!("日本語", "English")`。
- 画面に機種の名前を出さない（「ISO収録」と書く）。対応している機種は、最初の画面の1行とヘルプだけに出す。
- FFmpegにGPLの部品を入れない（`tools/ffmpeg/build.sh` が確かめる）。
- ドキュメント、コメント、コミットは日本語。「版」ではなく「バージョン」と書く。
- 試験の素材や例に、実在の人、会場、公演の名前を使わない。

## 配る

`Cargo.toml` のバージョンと `docs/release-notes.md` を書き換えて main に入れると、`release.yml` がMacとWindowsの分を作ってリリースする。
Macの署名と公証は kajisho5/runway の `mac-notarize.yml`。アップデート用の鍵も runway が管理する。
