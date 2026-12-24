//! 新しいバージョンがあるかを見て、入れ替える。
use crate::desk::{Shared, Trouble};
use crate::keep::Reopen;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

/// 公開しているファイルを1つ読むだけ。パソコンや素材のことは何も送らない。
/// asked: 人が「確かめる」を押した。つながらないことも、もう新しいことも知らせる。
/// 起動のときは、つながらなくても何も言わない。現場のパソコンはネットにつながっていないことが多い。
pub fn check(h: AppHandle, app: Arc<Shared>, data: PathBuf, asked: bool) {
    // 作りかけのバージョンでは確かめない
    if cfg!(debug_assertions) && !asked {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let got = match h.updater() {
            Ok(u) => u.check().await,
            Err(e) => Err(e),
        };
        let found = matches!(got, Ok(Some(_)));
        app.change(|d| match got {
            Ok(Some(new)) => d.update.version = Some(new.version),
            Ok(None) if asked => d.trouble = Some(Trouble::Newest(h.package_info().version.to_string())),
            Err(e) if asked => d.trouble = Some(Trouble::Update(e.to_string())),
            _ => {}
        });
        // 試験用。押されるのを待たずに入れ替える（tests/app/update.py）
        if found && std::env::var_os("MATCHBACK_UPDATE_NOW").is_some() {
            install(h, app, data);
        }
    });
}

/// ダウンロードして署名を確かめ、入れ替えて開き直す。入れてあった素材は、開き直したあとに戻す
pub fn install(h: AppHandle, app: Arc<Shared>, data: PathBuf) {
    if app.change(|d| d.update.part.replace(0.0).is_some()) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let (mut got, tell) = (0usize, app.clone());
        let done = async {
            let Some(u) = h.updater()?.check().await? else { return Ok(false) };
            let b = u
                .download(
                    move |n, all| {
                        got += n;
                        tell.change(|d| d.update.part = Some(all.map_or(0.0, |a| got as f32 / a.max(1) as f32)));
                    },
                    || {},
                )
                .await?;
            // DaVinciに送っている途中なら、終わるまで待つ
            while app.look().sending.is_some() {
                std::thread::sleep(Duration::from_millis(200));
            }
            let paths: Vec<PathBuf> = {
                let d = app.look();
                match &d.project {
                    Some(p) => vec![p.clone()],
                    None => d.show.iter().map(|s| s.root.clone()).chain(d.files.iter().map(|f| f.path.clone())).collect(),
                }
            };
            if !paths.is_empty() {
                Reopen(data.join("reopen.json")).write(&paths);
            }
            #[cfg(windows)]
            engine::tools::end_all();
            u.install(b)?;
            Ok::<bool, tauri_plugin_updater::Error>(true)
        }
        .await;
        match done {
            Ok(true) => h.restart(),
            Ok(false) => app.change(|d| (d.update.version, d.update.part) = (None, None)),
            Err(e) => app.change(|d| {
                d.update.part = None;
                d.trouble = Some(Trouble::Update(e.to_string()));
            }),
        }
    });
}
