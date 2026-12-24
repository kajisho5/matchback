最初のバージョンです。 *(English below)*

スイッチャーのISO収録とカメラの元素材を読み込むと、スイッチングを残したまま、映像を元素材に差し替えたマルチカムのタイムラインを作ります。対応しているのは、ATEMのISO収録（ATEM Mini Extreme ISO G2 など、収録フォルダに `.drp` ができる機種）です。

- TCがそろっていなくても、音声と映像でフレーム単位まで同期します。
- どのカメラの素材かは、自動で判別します。
- DaVinci Resolve Studioには、ボタン1つで送れます。無料のDaVinci ResolveとPremiere Proには、ファイルで渡せます。
- 画面は日本語と英語です。

**Mac**：`matchback_0.1.0_macos.dmg` を開いて、アプリケーションにドラッグしてください。
**Windows**：`matchback_0.1.0_x64-setup.exe` を開いてください。「WindowsによってPCが保護されました」と出たら、「詳細情報」から「実行」を選びます。

**まだ確かめていないこと**

- 本物のスイッチャーの収録と、実際のカメラの素材。いまは、自作した架空の本番で確かめています。
- MacからDaVinciへの送信（Windowsでは確かめました）。
- Premiere Proと、無料のDaVinci Resolveでの読み込み。

本番の素材で使う前に、短い試し撮りで一度試してください。元のファイルは読み取るだけで、書き換えません。

---

The first version. Add a switcher's ISO recording and the originals from your cameras, and get a multicam timeline with the live switching intact, using the originals. Works with ATEM models that save a `.drp` file with their ISO recordings.

- Syncs to the frame by audio and picture. No matching timecode needed.
- Identifies the camera each clip came from.
- One click sends the timeline to DaVinci Resolve Studio. The free DaVinci Resolve and Premiere Pro take a file.
- In English and Japanese.

**Mac**: open `matchback_0.1.0_macos.dmg` and drag matchback to Applications.
**Windows**: run `matchback_0.1.0_x64-setup.exe`. If you see “Windows protected your PC”, choose “More info”, then “Run anyway”.

**Not tested yet**: recordings from a real switcher and clips from real cameras, sending to DaVinci from a Mac, and importing into Premiere Pro and the free DaVinci Resolve. Try it on a short test shoot before you rely on it. Your files are only read, never changed.
