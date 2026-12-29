**DaVinci Resolveのマルチカムと、Macでの更新案内を改善しました。** *(English below)*

- **DaVinci Resolve**　カメラ別WAVをマルチカム内部にも配置すると、Resolveでマルチカムを右クリックしたときに異常終了する場合がありました。直接送信とFCPXMLの両方で、カメラ別WAVは編集用タイムラインだけに置きます。映像のアングルとスイッチャーのカットは残ります。
- **すでに作成したタイムライン**　以前のデータは自動で変わりません。問題が起きた場合は元のプロジェクトを残し、同じ収録を「マルチカム（音声は別トラック）」で書き出し、新しいプロジェクトに読み込んでください。
- **Mac**　読み取り専用の場所から起動している場合、更新ファイルをダウンロードする前に「アプリケーション」への移動や、コピー済みのアプリの開き方を案内します。

**旧バージョンで更新できない場合**　作業を保存して終了してください。Macでは `matchback_0.2.8_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグします。ディスクイメージを取り出し、「アプリケーション」から開いてください。Windowsでは `matchback_0.2.8_x64-setup.exe` を実行してください。

---

**Improved multicam export for DaVinci Resolve and update guidance on Mac.**

- **DaVinci Resolve** could quit unexpectedly when right-clicking a multicam clip containing separate camera WAV files. Direct send and FCPXML export now keep these WAVs on the edit timeline only. Multicam video angles and switcher cuts are preserved.
- **Existing timelines** remain unchanged. If you encountered this issue, keep your original project, export the recording again with separate audio tracks, and import it into a new project.
- **Mac** now checks for a read-only volume before downloading an update and explains when to move matchback to Applications or open a copy already installed there.

**If an older version cannot update**, save your work and quit matchback. On Mac, open `matchback_0.2.8_macos.dmg`, drag matchback to Applications, eject the disk image, and open matchback from Applications. On Windows, run `matchback_0.2.8_x64-setup.exe`.
