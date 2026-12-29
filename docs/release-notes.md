タイムラインの書き出しに進捗率を追加し、PGM音声とアプリの更新処理を修正しました。 *(English below)*

- **書き出し**　DaVinci用のFCPXMLとPremiere用のXMLを書き出すときに、進み具合をパーセントで表示します。素材の同期中とカットの検出中にも、バーの横に進捗率が出ます。
- **音声**　Macで再生操作と同時に音声出力を開始するようにしました。PGMの左右が別々のモノラル音声に入っているとき、右の音がモニターから抜ける問題を修正しました。分割収録の音声をFCPXMLに配置する位置と、Premiere用XMLでのモノラル音声の参照先も修正しました。
- **更新**　更新ボタンを押した後の二重の問い合わせをなくしました。通信が止まったときは待ち続けず、更新に失敗した場合は配布ページを開けます。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.1_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.1_x64-setup.exe` を開いてください。

MacからDaVinciへの送信、Premiere Proと無料のDaVinci Resolveでの読み込みは実機で未確認です。本番前に短い収録で映像と音声を確認してください。

---

This update adds timeline export progress and fixes issues with PGM audio and app updates.

- **Export** shows a percentage when writing FCPXML for DaVinci or XML for Premiere. Sync and cut detection also show percentages alongside the progress bar.
- **Audio** now starts with the playback gesture on Mac. The monitor plays both sides when PGM left and right are recorded as separate mono streams. We also corrected audio placement for split recordings in FCPXML and mono channel references in Premiere XML.
- **Updates** no longer request release information a second time when you click Update. Stalled connections time out, and you can open the releases page if an update fails.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.1_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.1_x64-setup.exe`.

Sending to DaVinci from a Mac and importing into Premiere Pro or the free version of DaVinci Resolve have not been tested on those systems. Check picture and sound on a short recording before using this release in production.
