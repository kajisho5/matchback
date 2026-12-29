**カメラの元素材の音声を、同期した位置に書き出せるようになりました。** *(English below)*

DaVinciへの送信、FCPXML、Premiere用XMLで「書き出す音声」を選べます。

- **PGMのみ**　これまでと同じ音声です。最初はこれが選ばれます。
- **カメラの元素材のみ**　同期したカメラの音声を別々のトラックに配置し、すべて有効にします。
- **PGM＋カメラの元素材**　PGMを有効にし、カメラの音声クリップをミュートします。必要なクリップを編集ソフトで有効にしてください。

カメラの音声は、オンエアされていない区間も映像と同じ位置に配置します。元素材が途切れた区間や「要確認」の素材には、そのカメラの音声は入りません。すでに編集ソフトに渡したタイムラインはそのままです。音声を追加するには、matchbackからもう一度送信・書き出しをしてください。

片方にしか音声がないときはその音声を使います。両方にないときは、映像のみになることを事前にお知らせします。matchbackのモニターでは引き続きPGMの音声を再生します。

**Macで更新できないとき**

プロジェクトを保存してmatchbackを終了します。`matchback_0.2.4_macos.dmg` を開き、matchbackを「アプリケーション」にドラッグして以前のアプリを置き換えます。ディスクイメージを取り出し、「アプリケーション」から起動してください。AppleシリコンとIntel Macに対応しています。

**Windows**　`matchback_0.2.4_x64-setup.exe` を開いてください。

新しい音声設定は、DaVinci ResolveとPremiere Proの実機では未確認です。短い収録で、読み込み後の同期と音声クリップの有効・無効を確認してください。

---

**You can now export synced audio from the camera originals.**

Choose the audio when sending to DaVinci or exporting FCPXML or Premiere XML.

- **PGM only** keeps the existing behavior and is selected by default.
- **Camera originals only** places synced camera audio on separate tracks, all enabled.
- **PGM + camera originals** keeps PGM audio on and adds muted camera audio clips. Enable the clips you need in your editor.

Camera audio follows the synced picture even when that camera is off air. Missing originals and clips still marked for review contribute no camera audio. Existing timelines in your editor stay unchanged. Send or export again to include the new audio tracks.

When only one source has audio, matchback uses it. If neither has audio, you will see a warning before exporting video only. The monitor in matchback still plays PGM audio.

**If you cannot update on Mac**

Save your project and quit matchback. Open `matchback_0.2.4_macos.dmg` and drag matchback into Applications, replacing the previous app. Eject the disk image and launch matchback from Applications. The same download works on Apple silicon and Intel Macs.

**Windows** users can run `matchback_0.2.4_x64-setup.exe`.

The new audio options have not been tested inside DaVinci Resolve or Premiere Pro. Check sync and the enabled state of the imported audio clips with a short recording first.
