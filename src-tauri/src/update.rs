//! 新しいバージョンがあるかを見て、入れ替える。
use crate::desk::{Bring, Shared, Trouble};
#[cfg(target_os = "macos")]
use crate::desk::UpdateAdvice;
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
    if app.change(|d| {
        if d.update.installing {
            return true;
        }
        d.update.asked |= asked;
        std::mem::replace(&mut d.update.checking, true)
    }) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let automatic_test = std::env::var_os("MATCHBACK_UPDATE_NOW").is_some();
        // 試験用の配布先は、同期が終わるまで返事を待たせる。
        let builder = h.updater_builder().configure_client(move |client| {
            if automatic_test { client } else { client.connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(60)) }
        });
        let got = match builder.build() {
            Ok(u) => u.check().await,
            Err(e) => Err(e),
        };
        let found = app.change(|d| {
            d.update.checking = false;
            let asked = std::mem::take(&mut d.update.asked);
            match got {
                Ok(Some(new)) => {
                    d.update.version = Some(new.version.clone());
                    d.update.pending = Some(Arc::new(new));
                    return true;
                }
                Ok(None) => {
                    d.update = Default::default();
                    if asked {
                        d.trouble = Some(Trouble::Newest(h.package_info().version.to_string()));
                    }
                }
                Err(e) => {
                    crate::log::write(&format!("update check: {e}"));
                    if asked {
                        d.trouble = Some(Trouble::Update(e.to_string()));
                    }
                }
            }
            false
        });
        // 試験用。押されるのを待たずに入れ替える（tests/app/update.py）
        if found && automatic_test {
            install(h, app, data);
        }
    });
}

/// DMGから起動すると、同じボリュームにアプリを退避できない。
/// /Volumes 以下でも書き込める外付けディスクは使えるので、マウントの設定を調べる。
#[cfg(target_os = "macos")]
fn read_only_volume(path: &std::path::Path) -> std::io::Result<bool> {
    use nix::sys::statvfs::{FsFlags, statvfs};
    Ok(statvfs(path)?.flags().contains(FsFlags::ST_RDONLY))
}

/// コピー済みのアプリを古いdmgで上書きさせない。確認できないときも移動は勧めない。
#[cfg(target_os = "macos")]
fn update_advice() -> UpdateAdvice {
    let mut advice = UpdateAdvice::Copy;
    let home = std::env::home_dir().map(|p| p.join("Applications"));
    for dir in std::iter::once(PathBuf::from("/Applications")).chain(home) {
        let bundle = dir.join("matchback.app");
        if matches!(bundle.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { continue }
        let exe = bundle.join("Contents/MacOS/matchback");
        if exe.is_file() && matches!(read_only_volume(&exe), Ok(false)) {
            return UpdateAdvice::Open;
        }
        advice = UpdateAdvice::Manual;
    }
    advice
}

fn install_problem(e: tauri_plugin_updater::Error) -> Trouble {
    // 事前に調べられなかった場合や、ダウンロード中に読み取り専用になった場合も同じ案内にする。
    #[cfg(target_os = "macos")]
    if let tauri_plugin_updater::Error::Io(ref err) = e {
        if err.kind() == std::io::ErrorKind::ReadOnlyFilesystem {
            let advice = update_advice();
            crate::log::write(&format!("update: read-only app volume, advice={advice:?}"));
            return Trouble::UpdateReadOnly(advice);
        }
    }
    Trouble::Update(e.to_string())
}

/// ダウンロードして署名を確かめ、入れ替えて開き直す。入れてあった素材は、開き直したあとに戻す
pub fn install(h: AppHandle, app: Arc<Shared>, data: PathBuf) {
    // 再確認で通信が途切れたり、表示と違うバージョンに替わったりしないようにする
    let Some(u) = app.change(|d| {
        if d.update.installing || d.update.checking || d.opening || d.ask.is_some() {
            return None;
        }
        let u = d.update.pending.clone()?;
        d.update.installing = true;
        Some(u)
    }) else { return };
    tauri::async_runtime::spawn(async move {
        let (mut got, tell) = (0usize, app.clone());
        let done = async {
            #[cfg(target_os = "macos")]
            match std::env::current_exe().and_then(|p| read_only_volume(&p)) {
                Ok(true) => {
                    return Err(std::io::Error::from(std::io::ErrorKind::ReadOnlyFilesystem).into());
                }
                Ok(false) => {}
                Err(e) => crate::log::write(&format!("update volume check: {e}")),
            }
            let b = u
                .download(
                    move |n, all| {
                        got += n;
                        tell.change(|d| d.update.part = all.filter(|&a| a > 0).map(|a| (got as f32 / a as f32).min(0.99)));
                    },
                    || {},
                )
                .await?;
            // DaVinciに送っている途中なら、終わるまで待つ
            while app.look().sending.is_some() {
                std::thread::sleep(Duration::from_millis(200));
            }
            let all = {
                let d = app.look();
                match &d.project {
                    Some(p) => Bring { program: None, paths: vec![p.clone()] },
                    None => {
                        let root = d.show.as_ref().map(|s| s.recording().to_path_buf());
                        let files = d.files.iter().map(|f| f.path.clone());
                        if d.show.as_ref().is_some_and(|s| s.bare()) { Bring { program: root, paths: files.collect() } } else { Bring { program: None, paths: root.into_iter().chain(files).collect() } }
                    }
                }
            };
            let reopen = Reopen(data.join("reopen.json"));
            if all != Bring::default() {
                reopen.write(&all);
            }
            #[cfg(windows)]
            engine::tools::end_all();
            if let Err(e) = u.install(b) {
                // 入れ替わらなかったのに、次の起動で古い素材を開かない
                let _ = std::fs::remove_file(&reopen.0);
                return Err(e);
            }
            Ok::<(), tauri_plugin_updater::Error>(())
        }
        .await;
        match done {
            Ok(()) => h.restart(),
            Err(e) => {
                crate::log::write(&format!("update {}: {e}", u.version));
                let problem = install_problem(e);
                app.change(|d| {
                    d.update.installing = false;
                    d.update.part = None;
                    d.trouble = Some(problem);
                });
            }
        }
    });
}
