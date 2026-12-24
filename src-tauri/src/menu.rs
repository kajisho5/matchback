//! 窓と、Macの画面上端のメニュー。
//!
//! メニューの中身は画面（src/menu.ts）が決めて、変わるたびに送ってくる。Windowsでは、画面の中に出す。
use tauri::{App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const GROUND: tauri::window::Color = tauri::window::Color(8, 8, 9, 255);

pub fn window(a: &mut App) -> tauri::Result<()> {
    #[allow(unused_mut)]
    let mut w = WebviewWindowBuilder::new(a, "main", WebviewUrl::default()).title("matchback").inner_size(1440.0, 900.0).min_inner_size(1100.0, 680.0).background_color(GROUND).theme(Some(tauri::Theme::Dark));
    #[cfg(target_os = "macos")]
    {
        w = w.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
        // 押された項目の番号を、そのまま画面へ渡す
        a.on_menu_event(|h, e| drop(h.emit_to("main", "menu", e.id().as_ref())));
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

/// ヘルプの窓。読みながら操作できるように、別の窓にする
pub fn help(h: &AppHandle, title: &str, section: &str) -> tauri::Result<()> {
    let front = |w: &WebviewWindow| {
        let _ = w.unminimize();
        w.set_focus()
    };
    if let Some(w) = h.get_webview_window("help") {
        h.emit_to("help", "section", section)?;
        return front(&w);
    }
    let w = WebviewWindowBuilder::new(h, "help", WebviewUrl::App(format!("index.html#help/{section}").into())).title(title).inner_size(960.0, 720.0).min_inner_size(680.0, 440.0).background_color(GROUND).theme(Some(tauri::Theme::Dark)).build()?;
    front(&w)
}

#[cfg(not(target_os = "macos"))]
pub fn set(_: &AppHandle, _: serde_json::Value) {}

#[cfg(target_os = "macos")]
pub fn set(h: &AppHandle, menus: serde_json::Value) {
    if let Err(e) = mac::set(h, menus) {
        crate::log::write(&format!("menu: {e}"));
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use serde::Deserialize;
    use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    use tauri::{AppHandle, Wry};

    /// 画面から届く項目。形は src/menu.ts の Entry
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Item {
        Line(String),
        Sub { label: String, items: Vec<Item> },
        /// OSが自分でやる項目
        Role { role: String, label: String },
        Act { id: String, label: String, key: Option<String>, off: bool, on: Option<bool> },
    }

    pub fn set(h: &AppHandle, menus: serde_json::Value) -> tauri::Result<()> {
        let all: Vec<Item> = serde_json::from_value(menus)?;
        let menu = Menu::new(h)?;
        for i in &all {
            menu.append(&*make(h, i)?)?;
        }
        h.set_menu(menu)?;
        Ok(())
    }

    fn make(h: &AppHandle, i: &Item) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
        Ok(match i {
            Item::Line(s) => {
                debug_assert_eq!(s, "-");
                Box::new(P::separator(h)?)
            }
            Item::Sub { label, items } => {
                let s = Submenu::new(h, label, true)?;
                for i in items {
                    s.append(&*make(h, i)?)?;
                }
                Box::new(s)
            }
            Item::Role { role, label } => {
                let l = Some(label.as_str());
                Box::new(match role.as_str() {
                    "hide" => P::hide(h, l)?,
                    "hideothers" => P::hide_others(h, l)?,
                    "showall" => P::show_all(h, l)?,
                    "cut" => P::cut(h, l)?,
                    "copy" => P::copy(h, l)?,
                    "paste" => P::paste(h, l)?,
                    "selectall" => P::select_all(h, l)?,
                    "closewindow" => P::close_window(h, l)?,
                    "minimize" => P::minimize(h, l)?,
                    "maximize" => P::maximize(h, l)?,
                    "fullscreen" => P::fullscreen(h, l)?,
                    _ => P::separator(h)?,
                })
            }
            Item::Act { id, label, key, off, on } => {
                let key = key.as_ref().map(|k| k.replace("Mod", "CmdOrCtrl"));
                match on {
                    Some(on) => Box::new(CheckMenuItem::with_id(h, id, label, !off, *on, key)?),
                    None => Box::new(MenuItem::with_id(h, id, label, !off, key)?),
                }
            }
        })
    }
}
