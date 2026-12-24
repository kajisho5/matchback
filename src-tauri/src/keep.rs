//! 合わせた結果の控え。アプリの保存場所に置き、素材のフォルダには何も書かない。
//!
//! 同じ本番に同じ素材を入れたら、合わせ直さずに前の答えを使う。
use crate::desk::{File, State};
use engine::show::Show;
use engine::matching::Found;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 合わせ方を変えたら増やす。古い控えは使わない
const LOGIC: u32 = 2;

/// 中身が同じファイルかを、大きさと更新日時で見る
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    len: u64,
    at: u64,
}

fn stamp(p: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok()?;
    Some(Stamp { len: m.len(), at: m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64 })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    stamp: Stamp,
    found: Found,
    shift: i64,
    used: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Book {
    logic: u32,
    show: Option<Stamp>,
    files: BTreeMap<PathBuf, Entry>,
}

/// 控え帳1冊。本番1つにつき1冊
#[derive(Default)]
pub struct Keep {
    file: Option<PathBuf>,
    book: Book,
}

/// 場所の名前から、控えのファイル名を作る（FNV-1a）
pub fn tag(p: &Path) -> String {
    let h = p.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

impl Keep {
    pub fn open(dir: &Path, show: &Show) -> Keep {
        let record = show.root.join(format!("{}.drp", show.name));
        let file = dir.join("results").join(tag(&record) + ".json");
        let now = stamp(&record);
        let book = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Book>(&b).ok()).filter(|b| b.logic == LOGIC && b.show == now).unwrap_or_default();
        Keep { file: Some(file), book: Book { logic: LOGIC, show: now, ..book } }
    }

    /// 前に合わせた素材なら、その答えを入れる
    pub fn recall(&self, f: &mut File) -> bool {
        let Some(e) = self.book.files.get(&f.path).filter(|e| Some(e.stamp) == stamp(&f.path)) else { return false };
        (f.media, f.found, f.shift, f.used, f.state) = (Some(e.found.media.clone()), Some(e.found.clone()), e.shift, e.used, State::Done);
        true
    }

    pub fn save(&mut self, files: &[File]) {
        let Some(file) = &self.file else { return };
        let mut new = false;
        for f in files.iter().filter(|f| f.state == State::Done) {
            let (Some(found), Some(stamp)) = (&f.found, stamp(&f.path)) else { continue };
            let e = Entry { stamp, found: found.clone(), shift: f.shift, used: f.used };
            let same = self.book.files.get(&f.path).is_some_and(|o| serde_json::to_string(o).ok() == serde_json::to_string(&e).ok());
            if !same {
                self.book.files.insert(f.path.clone(), e);
                new = true;
            }
        }
        if new {
            // 途中で電源が落ちても、前の控えが壊れないようにする
            let part = file.with_extension("part");
            let _ = std::fs::create_dir_all(file.parent().unwrap_or(file));
            if serde_json::to_vec(&self.book).is_ok_and(|b| std::fs::write(&part, b).is_ok()) {
                let _ = std::fs::rename(&part, file);
            }
        }
    }
}

/// アップデートで開き直したあと、同じ素材をもう一度入れるための控え
pub struct Reopen(pub PathBuf);

impl Reopen {
    pub fn write(&self, paths: &[PathBuf]) {
        if let Ok(b) = serde_json::to_vec(paths) {
            let _ = std::fs::write(&self.0, b);
        }
    }
    pub fn take(&self) -> Vec<PathBuf> {
        let v = std::fs::read(&self.0).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let _ = std::fs::remove_file(&self.0);
        v
    }
}
