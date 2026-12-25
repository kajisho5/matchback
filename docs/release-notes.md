ISO収録が無くても、PGM収録のファイルだけで使えるようになりました。 *(English below)*

**新しくできること**

- **PGM収録だけで使えます。** 左にPGM収録のファイル、右に全カメラの元素材をドロップすると、カットの位置とカメラを映像から検出して、マルチカムのタイムラインを作ります。スイッチャーやレコーダーの機種は問いません。
- ディゾルブ、ワイプ、PinP、テロップの重なった所、元素材の無い所は、PGMの映像のまま残します。画面の下の「PGMのまま」を押すと、その区間へ順に移動できます。

ATEMのISO収録での使い方は、これまでと同じです。

**Mac**：`matchback_0.2.0_macos.dmg` を開いて、アプリケーションにドラッグしてください。
**Windows**：`matchback_0.2.0_x64-setup.exe` を開いてください。「WindowsによってPCが保護されました」と出たら、「詳細情報」から「実行」を選びます。
0.1.0をお使いなら、画面の上に出るボタンでも更新できます。

**まだ確かめていないこと**

- 本物のスイッチャーの収録と、実際のカメラの素材。いまは、自作した架空の本番で確かめています。
- MacからDaVinciへの送信（Windowsでは確かめました）。
- Premiere Proと、無料のDaVinci Resolveでの読み込み。

本番の素材で使う前に、短い試し撮りで一度試してください。元のファイルは読み取るだけで、書き換えません。

---

matchback now works without an ISO recording, from just a PGM file.

**New**

- **Use only a PGM recording.** Drop the PGM file on the left and the clips from every camera on the right. matchback finds each cut and its camera from the picture and builds the multicam timeline. Any switcher or recorder works.
- Dissolves, wipes, PinP, parts with titles on top and times with no original keep the PGM picture. Press “On PGM” at the bottom of the window to step through them.

Working from an ATEM ISO recording is the same as before.

**Mac**: open `matchback_0.2.0_macos.dmg` and drag matchback to Applications.
**Windows**: run `matchback_0.2.0_x64-setup.exe`. If you see “Windows protected your PC”, choose “More info”, then “Run anyway”.
If you have 0.1.0, you can also update with the button at the top of the window.

**Not tested yet**: recordings from a real switcher and clips from real cameras, sending to DaVinci from a Mac, and importing into Premiere Pro and the free DaVinci Resolve. Try it on a short test shoot before you rely on it. Your files are only read, never changed.
