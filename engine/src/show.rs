//! 本番1つぶんの収録。どのスイッチャーで録ったかには関わらない形にそろえる。
//!
//! 機種ごとの読み方は、それぞれのファイルに書く（いまは atem.rs だけ）。合わせる処理は、ここだけを見る。
use crate::media::{Field, Media};
use crate::timecode::Clock;
use crate::words::Text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// 収録ファイル1つ。長い収録は、スイッチャーが自動でいくつかに分ける。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub media: Media,
    /// 本番の頭から数えたフレーム
    pub start: i64,
}

impl Part {
    pub fn end(&self) -> i64 {
        self.start + self.media.frames
    }
}

/// PGMに出ているもの
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Camera(u32),
    /// カメラ以外（文字を重ねた画面、静止画、黒へのフェードなど）。PGMの映像をそのまま使う
    Program(String),
    /// 録画と録画の間。何も無い
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    pub start: i64,
    pub end: i64,
    pub source: Source,
    /// このカットの頭に付く場面転換の長さ（フレーム）
    pub mix: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Show {
    pub root: PathBuf,
    pub name: String,
    pub clock: Clock,
    /// 本番の頭のタイムコード（フレーム）
    pub origin: i64,
    pub total: i64,
    pub cameras: BTreeMap<u32, Camera>,
    pub program: Vec<Part>,
    pub shots: Vec<Shot>,
    /// 画面で知らせること
    pub notes: Vec<Text>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Camera {
    pub name: String,
    pub iso: Vec<Part>,
    /// そのカメラの入力の音（映像とは別のファイル）。(ファイル, 始まりのフレーム)
    pub wav: Vec<(PathBuf, i64)>,
}

impl Show {
    pub fn fps(&self) -> f64 {
        self.clock.rate.fps()
    }
    pub fn tc(&self, k: i64) -> String {
        self.clock.tc(self.origin + k)
    }
    /// そのカメラが本番に映っている区間。場面転換の間も含む。
    pub fn shown(&self, cam: u32) -> Vec<(i64, i64)> {
        self.shots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.source == Source::Camera(cam))
            .map(|(i, s)| (s.start, s.end + self.shots.get(i + 1).map_or(0, |n| n.mix)))
            .collect()
    }
    pub fn iso_at(&self, cam: u32, k: i64) -> Option<(&Part, i64)> {
        self.cameras.get(&cam)?.iso.iter().find(|p| p.start <= k && k < p.end()).map(|p| (p, k - p.start))
    }
    pub fn field(&self) -> Option<Field> {
        self.cameras.values().flat_map(|c| &c.iso).next().and_then(|p| p.media.field)
    }
    pub fn size(&self) -> (u32, u32) {
        self.cameras.values().flat_map(|c| &c.iso).next().map_or((1920, 1080), |p| p.media.size)
    }
}
