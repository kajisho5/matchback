//! 本番1つぶんの収録。どのスイッチャーで録ったかには関わらない形にそろえる。
//!
//! 機種ごとの読み方は、それぞれのファイルに書く（atem.rs）。ISO収録が無く、PGM収録だけのときは pgm.rs。合わせる処理は、ここだけを見る。
use crate::cuts::Take;
use crate::media::{Field, Media};
use crate::timecode::Clock;
use crate::words::Text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    /// 選んだスイッチング情報。PGM収録だけなら None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drp: Option<PathBuf>,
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
    /// 書き出し用に長さとチャンネル数を確認できたWAV。設計図を作り直すたびに読み直さない。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wav_parts: Vec<Part>,
}

impl Show {
    /// 同じフォルダに複数の収録があっても、同じ記録を開き直す
    pub fn recording(&self) -> &Path {
        self.drp.as_deref().unwrap_or(&self.root)
    }

    /// 見つけたカットを入れる（PGM収録だけのとき）。素材の決まっていない所は、PGMの映像のままにする
    pub fn cut(&mut self, takes: &[Take], camera: impl Fn(&Path) -> Option<u32>) {
        self.shots.clear();
        for t in takes {
            let source = t.path.as_deref().and_then(&camera).map_or_else(|| Source::Program("PGM".into()), Source::Camera);
            match self.shots.last_mut() {
                // 同じカメラのファイルが替わっただけなら、カットではない
                Some(l) if l.source == source => l.end = t.end,
                _ => self.shots.push(Shot { start: t.start, end: t.end, source, mix: 0 }),
            }
        }
        let end = self.shots.last().map_or(0, |s| s.end);
        if end < self.total {
            self.shots.push(Shot { start: end, end: self.total, source: Source::Program("PGM".into()), mix: 0 });
        }
    }
    pub fn fps(&self) -> f64 {
        self.clock.rate.fps()
    }
    /// ISO収録が無い。PGM収録だけを手がかりにする
    pub fn bare(&self) -> bool {
        self.cameras.values().all(|c| c.iso.is_empty())
    }
    /// PGM収録の k フレーム目が入っているファイルと、その中での位置
    pub fn air_at(&self, k: i64) -> Option<(&Part, i64)> {
        self.program.iter().find(|p| p.start <= k && k < p.end()).map(|p| (p, k - p.start))
    }
    /// 映像の決まりごと（大きさなど）の手本にするファイル
    fn model(&self) -> Option<&Media> {
        self.cameras.values().flat_map(|c| &c.iso).chain(&self.program).next().map(|p| &p.media)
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
        self.model().and_then(|m| m.field)
    }
    pub fn size(&self) -> (u32, u32) {
        self.model().map_or((1920, 1080), |m| m.size)
    }
}
