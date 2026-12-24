# ホームページ

<https://kajisho5.github.io/matchback/>（英語は `/en/`）。Astroで作り、`main` に入ると `.github/workflows/site.yml` が点検して公開する。

```bash
npm ci
npm run dev      # 手元で見る
npm run build    # 作って、点検する（scripts/check.mjs）
```

- 文は `src/words/` の日本語と英語。直したら両方を書き、`scripts/fonts.sh` で書体を作り直す（使う文字だけを入れているため）。
- 画像は `src/images/`。本物のアプリとDaVinciの画面で、中身は架空の演奏会。英語のページには、日本語が写っていない物を使う。
- 黄色は、ダウンロードのボタンだけに使う。
- アクセス解析やCookieは入れない。
- 書体は Inter と Noto Sans JP（どちらも [SIL Open Font License 1.1](public/fonts/OFL.txt)）。
