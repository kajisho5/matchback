プロジェクトの保存、分割収録の書き出し、音声の再生など、8件の不具合を修正しました。 *(English below)*

- プロジェクトを保存しても、同じフォルダにある同名の `.part` ファイルを上書きしません。
- 分割されたPGM収録の続きを追加して開き直すと、カットを見つけ直します。未判定の末尾にはPGM映像を残します。
- ドライブの再接続や素材のつなぎ直し、プロジェクトの読み込み時に、別の映像に以前の同期結果を適用する問題を修正しました。
- 左右のモノラル音声の長さが違っても、長い側の音を最後まで再生します。
- 素材を差し替えた後に、以前の静止画やサムネイルが残る問題を修正しました。
- 読み込み中の素材をリストから外して取り消しても、同期が止まらなくなりました。
- 再生開始時に音声の準備を待ち、音の冒頭が欠けるのを防ぎます。待ち時間は最長2秒です。
- DaVinci Resolveへの送信中にmatchbackへ戻っても、その後の状態確認が続きます。

**以前のプロジェクトを開くとき**　素材を確認するため、同期やカットの検出をやり直す場合があります。以前の手動調整が「要確認」と表示されたら、位置を確認してから確定してください。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.2_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.2_x64-setup.exe` を開いてください。

MacからDaVinciへの送信、Premiere Proと無料のDaVinci Resolveでの読み込みは実機で未確認です。本番前に短い収録で映像と音声を確認してください。

---

This update fixes eight issues with project files, split recordings, playback and DaVinci Resolve.

- Saving a project leaves existing `.part` files untouched.
- Reopening a project after adding another PGM segment triggers cut detection again. Unidentified footage at the end keeps the PGM picture.
- Reconnecting a drive, relinking or reopening a project checks for changed footage before reusing sync results.
- When two mono tracks have different lengths, the monitor plays the longer one through to the end.
- Replacing footage refreshes stills and thumbnails.
- Undoing removal of a clip while it loads no longer leaves sync stuck.
- Playback waits up to two seconds for audio to avoid skipping the beginning.
- Resolve status checks continue after returning to matchback during a transfer.

**Opening older projects** may trigger a new sync or cut detection. Review any manual positions flagged for confirmation before proceeding.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.2_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.2_x64-setup.exe`.

Sending to DaVinci from a Mac and importing into Premiere Pro or the free version of DaVinci Resolve have not been tested on those systems. Check picture and sound on a short recording before using this release in production.
