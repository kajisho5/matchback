**DaVinci向けのマルチカム内にも、同期したカメラの音声を書き出せるようになりました。** *(English below)*

同じ収録をmatchbackで開き、「DaVinciに送る」か「DaVinci用に書き出し…」を選んでください。既存のタイムラインと収録元の .drp は変更しません。Resolveで加えた編集は新しいタイムラインに引き継がれません。

- **PGM＋カメラの元素材**　両方に音声があるときの新しい初期設定です。マルチカム内に両方の音声を残します。編集用タイムラインではPGMだけが有効で、映像を切り替えても音声は続きます。カメラの音声は、必要なクリップを有効にしてください。
- **カメラの元素材のみ**　同期した各カメラの音声をマルチカム内に残し、編集用タイムラインでもすべて有効にします。複数の音声が重なるので、必要な音だけを残してください。
- **PGMのみ**　マルチカム内も編集用タイムラインもPGMの音声だけになります。

元素材がない区間や「要確認」の素材にカメラ音声は入りません。直接送信では、編集用タイムラインに音声クリップのあるトラックが少ない場合や、数を確認できない場合にお知らせします。Premiere用XMLの設定は従来どおりです。

2時間の検証用収録で同期と書き出し位置を確認しました。Resolve実機での読み込み・再生は未確認です。新しいタイムラインとマルチカム内で、音声の有無、ミュート、冒頭・中間・終盤の同期をご確認ください。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.5_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.5_x64-setup.exe` を開いてください。

---

**DaVinci exports now include synced camera audio inside the multicam clip.**

Reopen the recording in matchback and choose Send to DaVinci or Export for DaVinci. The original .drp and existing timelines stay intact. Edits made in Resolve do not transfer to the new timeline.

- **PGM + camera originals** is the new default when both have audio. Both are included inside the multicam clip. Only PGM audio is enabled on the edit timeline, so it continues across video switches. Enable the camera audio clips you need.
- **Camera originals only** includes synced camera audio inside the multicam clip and enables all camera audio on the edit timeline. Mute any overlapping audio you do not need.
- **PGM only** includes only PGM audio in both locations.

Missing originals and clips marked for review contribute no camera audio. Direct sends now warn if fewer edit timeline tracks contain audio clips than expected or if the count is unavailable. Premiere XML settings are unchanged.

Sync and export timing were checked with a two-hour test recording. Import and playback in Resolve have not been verified. Check the audio, mute settings and sync at the beginning, middle and end on the new timeline and inside the multicam clip.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.5_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.5_x64-setup.exe`.
