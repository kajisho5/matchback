//! 使う人の目に触れる言葉。日本語と英語の両方を持ち、どちらを出すかは画面が決める。
use serde::{Deserialize, Serialize};
use std::fmt;

/// 画面に出す文
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub ja: String,
    pub en: String,
}

impl Text {
    /// 名前や、ほかのプログラムが出した言葉。訳さずにそのまま出す
    pub fn same(s: impl Into<String>) -> Text {
        let ja = s.into();
        Text { en: ja.clone(), ja }
    }
    pub fn is_empty(&self) -> bool {
        self.ja.is_empty() && self.en.is_empty()
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.ja)
    }
}

/// `text!("{n}本あります", "There are {n}")` のように、2つの言葉で書く
#[macro_export]
macro_rules! text {
    ($ja:literal, $en:literal) => {
        $crate::words::Text { ja: format!($ja), en: format!($en) }
    };
}

/// 編集ソフトの中に残る名前
pub struct Names {
    pub timeline: String,
    pub multicam: String,
    pub tracks: String,
}

pub fn names(show: &str, en: bool) -> Names {
    if en {
        Names { timeline: format!("{show} originals"), multicam: format!("{show} multicam"), tracks: format!("{show} originals (one track per camera)") }
    } else {
        Names { timeline: format!("{show} 元素材"), multicam: format!("{show} マルチカム"), tracks: format!("{show} 元素材（カメラ別トラック）") }
    }
}
