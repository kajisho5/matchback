//! 合わせた結果の控え。アプリの保存場所に置き、素材のフォルダには何も書かない。
//!
//! 同じ本番に同じ素材を入れたら、合わせ直さずに前の答えを使う。
use crate::desk::{Bring, Cuts, File, State};
use engine::show::Show;
use engine::media::Stamp;
use engine::matching::Found;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 合わせ方を変えたら増やす。古い控えは使わない
const LOGIC: u32 = 4;

/// 分割された収録は先頭ファイルだけでは続きの追加や差し替えが分からない
pub fn program(show: &Show) -> Option<Vec<Stamp>> {
    show.program.iter().map(|p| p.media.stamp).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    found: Found,
    shift: i64,
    used: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Book {
    logic: u32,
    show: Option<Vec<Stamp>>,
    files: BTreeMap<PathBuf, Entry>,
    /// PGM収録だけのときに、映像から見つけたカット
    #[serde(default)]
    cuts: Vec<Cuts>,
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

/// 途中で電源が落ちても前の中身が壊れないように、別の名前で書いてから置き換える
pub fn write(to: &Path, v: &impl Serialize) -> bool {
    use std::io::Write;
    let save = || -> std::io::Result<()> {
        let dir = to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        // 同じフォルダに新規作成した一時ファイルだけを置き換えに使う
        let mut part = tempfile::NamedTempFile::new_in(dir)?;
        part.write_all(&serde_json::to_vec(v)?)?;
        part.as_file().sync_all()?;
        part.persist(to)?;
        Ok(())
    };
    save().is_ok()
}

pub fn read<T: for<'a> Deserialize<'a>>(from: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(from).ok()?).ok()
}

impl Keep {
    pub fn open(dir: &Path, show: &Show) -> Keep {
        // 切り替えの記録か、PGM収録のファイル。替わっていたら、前の答えは使わない
        let record = if show.bare() { show.root.clone() } else { show.root.join(format!("{}.drp", show.name)) };
        let file = dir.join("results").join(tag(&record) + ".json");
        let now = if show.bare() { program(show) } else { Stamp::read(&record).map(|s| vec![s]) };
        let book = read::<Book>(&file).filter(|b| b.logic == LOGIC && now.is_some() && b.show == now).unwrap_or_default();
        Keep { file: Some(file), book: Book { logic: LOGIC, show: now, ..book } }
    }

    /// 前に合わせた素材なら、その答えを入れる。いま見つからない素材も、つなぎ直したら使えるように覚えておく
    pub fn recall(&self, f: &mut File) -> bool {
        let Some(e) = self.book.files.get(&f.path) else { return false };
        let state = match Stamp::read(&f.path) {
            Some(s) if Some(s) == e.found.media.stamp => State::Done,
            Some(_) => return false,
            None => State::Gone,
        };
        (f.media, f.found, f.shift, f.used, f.state) = (Some(e.found.media.clone()), Some(e.found.clone()), e.shift, e.used, state);
        true
    }

    pub fn cuts(&self) -> Vec<Cuts> {
        self.book.cuts.clone()
    }

    pub fn save(&mut self, files: &[File], cuts: &[Cuts]) {
        let Some(file) = &self.file else { return };
        let mut new = self.book.cuts != cuts;
        if new {
            self.book.cuts = cuts.to_vec();
        }
        for f in files.iter().filter(|f| f.state == State::Done) {
            let Some(found) = &f.found else { continue };
            let e = Entry { found: found.clone(), shift: f.shift, used: f.used };
            let same = self.book.files.get(&f.path).is_some_and(|o| serde_json::to_string(o).ok() == serde_json::to_string(&e).ok());
            if !same {
                self.book.files.insert(f.path.clone(), e);
                new = true;
            }
        }
        if new {
            write(file, &self.book);
        }
    }
}

/// アップデートで開き直したあと、同じ素材をもう一度入れるための控え
pub struct Reopen(pub PathBuf);

impl Reopen {
    pub fn write(&self, all: &Bring) {
        write(&self.0, all);
    }
    pub fn take(&self) -> Bring {
        // 0.1.0 は、場所だけを並べて書いていた
        let v = read(&self.0).or_else(|| Some(Bring { program: None, paths: read(&self.0)? })).unwrap_or_default();
        let _ = std::fs::remove_file(&self.0);
        v
    }
}

/// 最近使った収録1つ
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub root: PathBuf,
    pub name: String,
    /// 保存したプロジェクトファイル
    pub project: Option<PathBuf>,
    pub files: Vec<PathBuf>,
    /// 最後に使った時刻（1970年からの秒）
    pub at: u64,
}

pub struct Recents(pub PathBuf);

impl Recents {
    pub fn all(&self) -> Vec<Recent> {
        read(&self.0).unwrap_or_default()
    }
    /// いま使っている物を、いちばん上に置く
    pub fn note(&self, r: Recent) {
        let mut all = self.all();
        if all.first().is_some_and(|f| Recent { at: r.at, ..f.clone() } == r && r.at < f.at + 60) {
            return;
        }
        all.retain(|x| x.root != r.root || x.name != r.name);
        all.insert(0, r);
        all.truncate(10);
        write(&self.0, &all);
    }
    pub fn clear(&self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 保存と上書きで同名の別ファイルに触れない() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("demo.part");
        let to = dir.path().join("demo.matchback");
        std::fs::write(&other, b"original").unwrap();
        assert!(write(&to, &1) && write(&to, &2));
        assert_eq!(read::<u32>(&to), Some(2));
        assert_eq!(std::fs::read(other).unwrap(), b"original");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn 同じ長さで更新日時も同じ素材の差し替えを見分ける() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.mov");
        std::fs::write(&path, b"red").unwrap();
        let time = path.metadata().unwrap().modified().unwrap();
        let before = Stamp::read(&path).unwrap();
        std::fs::write(&path, b"new").unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        let after = Stamp::read(&path).unwrap();
        assert_ne!(before.sample, after.sample);
    }
}
