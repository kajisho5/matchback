//! 窓と、Macの画面上端のメニュー。
#[cfg(target_os = "macos")]
use crate::Ctx;
#[cfg(target_os = "macos")]
use tauri::{Emitter, Wry, menu::MenuItem};
use tauri::{App, AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn window(a: &mut App) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    mac(a)?;
    #[allow(unused_mut)]
    let mut w = WebviewWindowBuilder::new(a, "main", WebviewUrl::default()).title("matchback").inner_size(1440.0, 900.0).min_inner_size(1100.0, 680.0).background_color(tauri::window::Color(8, 8, 9, 255)).theme(Some(tauri::Theme::Dark));
    #[cfg(target_os = "macos")]
    {
        w = w.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    }
    let first = !a.path().app_config_dir()?.join(".window-state.json").exists();
    let w = w.build()?;
    // 小さい画面で初めて開いたときは、画面いっぱいにする。2回目からは、前の大きさのまま
    if let Some(m) = w.current_monitor()?.filter(|_| first) {
        let s = m.size().to_logical::<f64>(m.scale_factor());
        if s.width < 1480.0 || s.height < 960.0 {
            w.maximize()?;
        }
    }
    Ok(())
}

/// 書き出しの項目
#[cfg(target_os = "macos")]
struct Write([MenuItem<Wry>; 2]);

/// 書き出せないときは、書き出しの項目を灰色にする
#[allow(unused_variables)]
pub fn writable(h: &AppHandle, on: bool) {
    #[cfg(target_os = "macos")]
    for i in &h.state::<Write>().0 {
        let _ = i.set_enabled(on);
    }
}

#[cfg(target_os = "macos")]
fn mac(a: &mut App) -> tauri::Result<()> {
    use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem as P, Submenu};
    let h = a.handle();
    let item = |id: &str, text: &str, key: Option<&str>| MenuItem::with_id(h, id, text, !matches!(id, "premiere" | "fcpxml"), key);
    let write = [item("premiere", "Premiere用に書き出す…", None)?, item("fcpxml", "DaVinci用に書き出す…", None)?];
    let about = AboutMetadata { copyright: Some("© 2026 Shogo Kajiyama".into()), credits: Some("FFmpeg（LGPL 2.1）を同梱しています。\n素材は読むだけで、外へは送りません。".into()), ..Default::default() };
    let menu = Menu::with_items(
        h,
        &[
            &Submenu::with_items(
                h,
                "matchback",
                true,
                &[&P::about(h, Some("matchbackについて"), Some(about))?, &item("update", "新しいバージョンを確かめる…", None)?, &P::separator(h)?, &P::hide(h, Some("matchbackを隠す"))?, &P::hide_others(h, Some("ほかを隠す"))?, &P::separator(h)?, &P::quit(h, Some("matchbackを終了"))?],
            )?,
            &Submenu::with_items(h, "ファイル", true, &[&item("folder", "フォルダを選ぶ…", Some("CmdOrCtrl+O"))?, &P::separator(h)?, &write[0], &write[1]])?,
            &Submenu::with_items(h, "編集", true, &[&P::cut(h, Some("カット"))?, &P::copy(h, Some("コピー"))?, &P::paste(h, Some("ペースト"))?, &P::select_all(h, Some("すべてを選択"))?])?,
            &Submenu::with_items(h, "ウインドウ", true, &[&P::minimize(h, Some("しまう"))?, &P::fullscreen(h, Some("フルスクリーンにする"))?])?,
            &Submenu::with_items(h, "ヘルプ", true, &[&item("help", "使い方", None)?])?,
        ],
    )?;
    a.set_menu(menu)?;
    a.manage(Write(write));
    a.on_menu_event(|h, e| match e.id().as_ref() {
        "update" => {
            let c = h.state::<Ctx>();
            crate::update::check(h.clone(), c.app.clone(), c.data.clone(), true);
        }
        "help" => drop(tauri_plugin_opener::open_url("https://github.com/kajisho5/matchback#readme", None::<&str>)),
        id => drop(h.emit("menu", id)),
    });
    Ok(())
}
