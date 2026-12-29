収録の読み込み、音声、プロジェクトの復元、書き出しなど、15件を修正しました。 *(English below)*

**更新前に**　手動で調整した作業は、プロジェクトファイルに保存してください。以前の自動同期の控えは作り直します。

- 収録フォルダに別の動画があっても、収録名、タイムコード、長さを手がかりにPGMを選びます。候補を絞れない場合はお知らせします。
- 同じ名前で録り直した後の映像も読み込み、全カメラのISO収録のフレームレートを確認します。元素材とISOの両方が欠けた区間は、PGMがあればその映像を使います。
- 同じフォルダに複数のスイッチング情報があっても、保存した収録を開き直します。オフラインで保存しても、同じ素材が戻れば手動調整を復元します。
- 素材の差し替え後に取り消しても古い同期結果を復活させません。再リンクの重複を防ぎ、最近使った項目にも再リンクと取り消しを反映します。
- XMLは保存に成功してから置き換えます。Macで名前にバックスラッシュがある素材も正しい場所を参照します。
- 開始TCの欠番と、整数以外のオフセットを受け付けないようにしました。
- 更新中は編集を止めます。DaVinci Resolveへの送信中に編集した内容は、もう一度送れるようにします。

**以前のプロジェクトを開くとき**　素材を確認するため、同期やカットの検出をやり直す場合があります。以前の手動調整が「要確認」と表示されたら、位置を確認してから確定してください。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.3_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.3_x64-setup.exe` を開いてください。

MacからDaVinciへの送信、Premiere Proと無料のDaVinci Resolveでの読み込みは実機で未確認です。本番前に短い収録で映像と音声を確認してください。

---

This update addresses 15 issues with recordings, audio, project recovery and export.

**Before updating**, save your manual adjustments to a project file. The automatic sync cache will be rebuilt.

- Recording names, timecodes and durations help distinguish PGM footage from other videos. Ambiguous recordings prompt a warning.
- Retakes with reused filenames are included. Frame rates are checked across all ISO files. When both the original and ISO are missing, available PGM video fills the gap.
- Projects reopen the selected switching data even when several recordings share a folder. Manual adjustments survive offline saves and return when the same clip is verified.
- Undo keeps replaced footage from inheriting old sync results. Relinking prevents duplicate clips. Recent items reflect relinks and undo.
- XML files are replaced only after a successful write. Mac paths containing backslashes are preserved.
- Skipped drop-frame numbers and non-integer offsets are rejected.
- Editing is locked during updates. Changes made during a Resolve transfer remain available to send again.

**Opening older projects** may trigger a new sync or cut detection. Review any manual positions flagged for confirmation before proceeding.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.3_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.3_x64-setup.exe`.

Sending to DaVinci from a Mac and importing into Premiere Pro or the free version of DaVinci Resolve have not been tested on those systems. Check picture and sound on a short recording before using this release in production.
