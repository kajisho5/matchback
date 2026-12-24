//! プロジェクトファイル（.matchback）。どの収録に、どの素材を、どう合わせたかだけを書く。映像は入れない。
use crate::desk::{Desk, File, State};
use crate::keep::{self, Stamp};
use engine::matching::Found;
use engine::trouble::{Result, Trouble};
use engine::{atem, media, show::Show, text};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

pub const EXT: &str = "matchback";
/// 形式の番号。読めなくなる変更をしたら増やす
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Book {
    matchback: u32,
    /// 書いたアプリのバージョン
    version: String,
    name: String,
    recording: Place,
    clips: Vec<Clip>,
}

/// 場所。別のパソコンやディスクに移しても見つかるように、プロジェクトファイルから見た場所も書く
#[derive(Serialize, Deserialize)]
struct Place {
    path: PathBuf,
    near: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Clip {
    #[serde(flatten)]
    place: Place,
    size: Option<u64>,
    found: Option<Found>,
    shift: i64,
    used: bool,
}

pub fn is(p: &Path) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXT))
}

/// base から見た p の場所。別のディスクにあれば None
fn near(base: &Path, p: &Path) -> Option<String> {
    let (a, b): (Vec<Component>, Vec<Component>) = (base.components().collect(), p.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    // Windowsの C: と D: のように、頭から違う
    if same == 0 || (cfg!(windows) && same < 2) {
        return None;
    }
    let up = a[same..].iter().map(|_| "..".to_string());
    Some(up.chain(b[same..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned())).collect::<Vec<_>>().join("/"))
}

impl Place {
    fn new(base: &Path, p: &Path) -> Place {
        Place { path: p.to_path_buf(), near: near(base, p) }
    }
    /// いまの場所。書いた場所に無ければ、プロジェクトファイルから見た場所を探す
    fn now(&self, base: &Path) -> PathBuf {
        let there = || self.near.as_ref().map(|n| n.split('/').fold(base.to_path_buf(), |b, s| if s == ".." { b.parent().map(Path::to_path_buf).unwrap_or(b) } else { b.join(s) })).filter(|p| p.exists());
        if self.path.exists() { self.path.clone() } else { there().unwrap_or_else(|| self.path.clone()) }
    }
}

pub fn save(d: &Desk, to: &Path) -> Result<()> {
    let Some(show) = &d.show else { return Ok(()) };
    let base = to.parent().unwrap_or(to);
    let clips = d
        .files
        .iter()
        .map(|f| Clip { place: Place::new(base, &f.path), size: keep::stamp(&f.path).map(|s: Stamp| s.len), found: f.found.clone().filter(|_| f.state == State::Done), shift: f.shift, used: f.used })
        .collect();
    let b = Book { matchback: FORMAT, version: env!("CARGO_PKG_VERSION").into(), name: show.name.clone(), recording: Place::new(base, &show.root), clips };
    if keep::write(to, &b) { Ok(()) } else { Err(Trouble::Say(text!("この場所には保存できません。別の場所を選んでください。", "The project can't be saved here. Choose another location."))) }
}

/// 読んで、収録と、合わせた結果の付いた素材にする
pub fn load(from: &Path) -> Result<(Show, Vec<File>)> {
    let bad = || Trouble::Say(text!("プロジェクトファイルを読み込めません。", "The project file can't be read."));
    let raw = std::fs::read(from).map_err(|_| bad())?;
    let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|_| bad())?;
    if v["matchback"].as_u64().ok_or_else(bad)? > FORMAT as u64 {
        return Err(Trouble::Say(text!("新しいバージョンのmatchbackで保存されたプロジェクトです。matchbackを更新してください。", "This project was saved with a newer version of matchback. Update matchback to open it.")));
    }
    let b: Book = serde_json::from_value(v).map_err(|_| bad())?;
    let base = from.parent().unwrap_or(from);
    let root = b.recording.now(base);
    if !root.exists() {
        let p = b.recording.path.display();
        return Err(Trouble::Say(text!("ISO収録のフォルダが見つかりません：{p}", "The ISO recording folder can't be found: {p}")));
    }
    let show = atem::load(&root)?;
    let files = b
        .clips
        .into_iter()
        .map(|c| {
            let path = c.place.now(base);
            let mut f = File { shift: c.shift, used: c.used, ..File::new(0, path.clone()) };
            let same = keep::stamp(&path).map(|s| s.len) == c.size && c.size.is_some();
            match (path.is_file(), c.found) {
                (false, _) => f.state = State::Gone,
                (true, Some(mut x)) if same => {
                    x.media.path = path;
                    (f.media, f.found, f.state) = (Some(x.media.clone()), Some(x), State::Done);
                }
                // 中身が替わっているか、まだ合わせていない素材は、合わせるところから始める
                (true, _) => match media::probe(&path) {
                    Ok(m) => (f.media, f.state) = (Some(m), State::Waiting),
                    Err(e) => f.state = State::failed(e),
                },
            }
            f
        })
        .collect();
    Ok((show, files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 一緒に動かしたフォルダは_プロジェクトファイルから見て探す() {
        let base = Path::new("/a/案件/編集");
        assert_eq!(near(base, Path::new("/a/案件/収録/SHOW")).as_deref(), Some("../収録/SHOW"));
        let here = std::env::temp_dir().join(format!("matchback-test-{}", std::process::id()));
        std::fs::create_dir_all(here.join("編集")).unwrap();
        std::fs::create_dir_all(here.join("収録/SHOW")).unwrap();
        let p = Place { path: "/もう無い場所/SHOW".into(), near: Some("../収録/SHOW".into()) };
        assert_eq!(p.now(&here.join("編集")), here.join("収録/SHOW"));
        let _ = std::fs::remove_dir_all(here);
    }
}
