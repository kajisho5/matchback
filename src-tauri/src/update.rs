//! 新しいバージョンがあるかを見て、入れ替える。
use crate::desk::{Shared, Trouble};
use crate::keep::Reopen;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

/// 公開しているファイルを1つ読むだけ。パソコンや素材のことは何も送らない。
/// asked: 人が「確かめる」を押した。つながらなかったことも知らせる
pub fn check(h: AppHandle, app: Arc<Shared>, asked: bool) {
    // 作りかけのバージョンでは確かめない
    if cfg!(debug_assertions) && !asked {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let got = match h.updater() {
            Ok(u) => u.check().await,
            Err(e) => Err(e),
        };
        app.change(|d| match got {
            Ok(u) => d.update.version = u.map(|u| u.version),
            Err(e) if asked => d.trouble = Some(Trouble::Update(e.to_string())),
            Err(_) => {}
        });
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
            let paths: Vec<PathBuf> = {
                let d = app.look();
                d.show.iter().map(|s| s.root.clone()).chain(d.files.iter().map(|f| f.path.clone())).collect()
            };
            if !paths.is_empty() {
                Reopen(data.join("reopen.json")).write(&paths);
            }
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
