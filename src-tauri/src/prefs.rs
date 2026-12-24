//! 設定。アプリの保存場所の settings.json に置く。
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// auto（パソコンの言葉に合わせる）、ja、en
    pub lang: String,
    /// 起動したときに、新しいバージョンを確かめる
    pub check: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { lang: "auto".into(), check: true }
    }
}

impl Prefs {
    pub fn load(dir: &Path) -> Prefs {
        crate::keep::read(&dir.join("settings.json")).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) {
        crate::keep::write(&dir.join("settings.json"), self);
    }
}
