**PGM動画がなくても、ISO収録の音声をカメラ別に書き出せます。** *(English below)*

収録の .drp と「Video ISO Files」「Audio Source Files」を元の並びのままにして、外側の収録フォルダを開きます。音声があれば、カメラ本体の元素材を追加せずに送信・書き出しもできます。

- **ISO収録のカメラ別WAV**　ISO動画と拡張子を除いて同じ名前のWAVを使います。音声はカメラ別のトラックに配置し、すべて有効にします。必要な音だけを残してください。
- **ISO動画内の音声**　動画に入っている音声を使います。複数台に同じ音が入ることがあるため、編集用タイムラインでは収録時間の最も長い1台だけを有効にします。別のカメラを使うときは音声クリップの有効・無効を切り替えてください。

DaVinciへの送信、FCPXML、Premiere用XMLに対応しています。DaVinci向けではマルチカム内にも選んだ音声を残します。映像を元素材に替えても収録音声の位置は変わりません。音声が欠けた区間は無音です。PGMがないと、合成などPGM映像が必要な区間は空白になります。matchbackのモニター再生はPGM音声のみです。

DaVinciへの直接送信では、素材確認の返事を受け取ると、確認済みの本数と割合を表示します。この割合は素材の確認工程だけを示します。

以前のタイムラインは変更しません。同じ収録を開き直して再送信してください。2時間の検証用収録で書き出し位置を検査しました。ResolveとPremiereの実機での読み込み・再生は未確認です。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.6_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.6_x64-setup.exe` を開いてください。

---

**Export camera audio from ISO recordings even when the PGM video is missing.**

Open the top recording folder. Keep the .drp, Video ISO Files and Audio Source Files in their original locations. If ISO audio is available, you can export without adding camera originals.

- **Separate camera WAV files** uses the WAVs whose names match the ISO videos, excluding extensions. Each camera has its own track, enabled by default. Keep only the audio you need.
- **Audio in ISO videos** uses embedded audio. Several cameras may carry the same mix, so only the longest camera recording is enabled on the edit timeline. Enable or disable clips to change the active audio.

Both options work with Send to DaVinci, FCPXML and Premiere XML. DaVinci exports also include the selected audio inside the multicam clip. Replacing video with camera originals preserves ISO audio timing. Missing audio stays silent. Without PGM, sections that require the PGM picture, such as composites, are blank. The matchback monitor still plays PGM audio only.

Direct sends show a count and percentage as media checks return from DaVinci. This percentage covers only the media check.

Reopen your recording and send again. Existing timelines remain unchanged. Export timing was tested with a two-hour recording. Import and playback in Resolve and Premiere have not been verified.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.6_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.6_x64-setup.exe`.
