**DaVinci Resolveでマルチカムを開けないときに、同期済みのカメラを別トラックで渡せるようにしました。** *(English below)*

すでに開けないプロジェクトは削除せず、元の素材も残してください。既存のプロジェクトを修復する機能ではありません。

1. matchbackで同じ収録を開き、「ファイル」＞「DaVinci用に書き出し…」を選びます。
2. 音声を選び、「タイムラインの構成」を **カメラ別トラック（マルチカムなし）** にしてFCPXMLを別名で保存します。各カメラが同期位置に並びます。スイッチャーのカットは入りません。
3. Resolveで別名の空のプロジェクトを開き、「ファイル」＞「読み込み」＞「タイムライン…」から読み込みます。編集前に再生、保存、開き直しを確認してください。

**スイッチャーのカットも使うとき**　初期設定の「マルチカム（音声は別トラック）」を選びます。映像の切り替えを残し、音声を編集用タイムラインだけに配置します。従来の構成は「マルチカム（内部にも音声を追加）」で選べます。3種類とも直接送信とFCPXMLに対応します。

新規プロジェクトの名前に日時を付けます。送信先の準備中と素材確認中の応答停止を区別し、素材の確認結果が不足したら読み込みを中止します。新規プロジェクトの保存を確認できないときは、成功と表示しません。

2時間のテスト素材で出力構造と配置を検査しました。Resolve本体での強制終了は再現できておらず、実機での読み込みと保存は未確認です。

**Mac**　`matchback_0.2.7_macos.dmg` を開いてアプリケーションにコピーします。 **Windows**　`matchback_0.2.7_x64-setup.exe` を開きます。

---

**You can now export synced camera tracks without creating a multicam clip in DaVinci Resolve.**

Keep the original media and existing projects. This update cannot repair a project that already fails to open.

1. Open the recording in matchback and choose File > Export for DaVinci….
2. Choose your audio and select **One track per camera (no multicam)**. Save the FCPXML under a new name. This layout stacks synced cameras without switcher cuts.
3. In a new, empty Resolve project with a different name, choose File > Import > Timeline…. Check playback, save and reopen the project before editing.

To keep switcher cuts, use the new default, **Multicam with separate audio tracks**. Audio stays on the edit timeline. The previous layout is available as “Multicam with audio inside and on separate tracks”. All three layouts work with direct send and FCPXML export.

New project names include the date and time. If DaVinci stops responding, matchback distinguishes destination setup from media checks. Incomplete checks stop the import. A new project must report a successful save before matchback reports success.

We checked the structure and timing of exports from a two-hour test recording. We have not reproduced the crash in Resolve or verified import and saving in the editor itself.

**Mac** users can copy the app from `matchback_0.2.7_macos.dmg` into Applications. **Windows** users can run `matchback_0.2.7_x64-setup.exe`.
