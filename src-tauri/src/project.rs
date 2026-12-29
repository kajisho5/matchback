//! プロジェクトファイル（.matchback）。どの収録に、どの素材を、どう合わせたかだけを書く。映像は入れない。
use crate::desk::{Cuts, Desk, File, State};
use crate::keep;
use engine::media::Stamp;
use engine::matching::Found;
use engine::trouble::{Result, Trouble};
use engine::cuts::{self, Take};
use engine::{atem, folder, media, pgm, show::Show, text};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

pub const EXT: &str = "matchback";
/// 形式の番号。読めなくなる変更をしたら増やす。2 は、PGM収録だけのプロジェクト。ISO収録のプロジェクトは、0.1.0でも開けるように 1 のまま書く
const FORMAT: u32 = 2;

#[derive(Serialize, Deserialize)]
struct Book {
    matchback: u32,
    /// 書いたアプリのバージョン
    version: String,
    name: String,
    recording: Place,
    #[serde(default)]
    program: Option<Vec<Stamp>>,
    clips: Vec<Clip>,
    /// 映像から見つけたカット。(始まり, 終わり, clips の何番目か)
    #[serde(default)]
    cuts: Vec<(i64, i64, Option<usize>)>,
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
        .map(|f| Clip { place: Place::new(base, &f.path), size: f.media.as_ref().and_then(|m| m.stamp).map(|s| s.len), found: f.found.clone().filter(|_| matches!(f.state, State::Done | State::Gone)), shift: f.shift, used: f.used })
        .collect();
    // 素材の置き方が変わっていて、まだ見つけ直していないカットは書かない
    let key = cuts::key(&d.sure());
    let of = |t: &Take| (t.start, t.end, t.path.as_ref().and_then(|p| d.files.iter().position(|f| &f.path == p)));
    let cuts = d.cuts.iter().find(|c| c.key == key).map(|c| c.takes.iter().map(of).collect()).unwrap_or_default();
    let b = Book { matchback: if show.bare() { 2 } else { 1 }, cuts, version: env!("CARGO_PKG_VERSION").into(), name: show.name.clone(), recording: Place::new(base, show.recording()), program: keep::program(show), clips };
    if keep::write(to, &b) { Ok(()) } else { Err(Trouble::Say(text!("この場所には保存できません。別の場所を選んでください。", "The project can't be saved here. Choose another location."))) }
}

/// 開いた後に、いまの素材の置き方で見つけたカットとして机に載せる
pub fn put(d: &mut Desk, takes: Vec<Take>) {
    if !takes.is_empty() {
        d.cuts.push(Cuts { key: cuts::key(&d.sure()), takes });
        d.rebuild();
    }
}

/// 読んで、収録と、合わせた結果の付いた素材にする
pub fn load(from: &Path) -> Result<(Show, Vec<File>, Vec<Take>)> {
    let bad = || Trouble::Say(text!("プロジェクトファイルを読み込めません。", "The project file can't be read."));
    let raw = std::fs::read(from).map_err(|_| bad())?;
    let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|_| bad())?;
    if v["matchback"].as_u64().ok_or_else(bad)? > FORMAT as u64 {
        return Err(Trouble::Say(text!("新しいバージョンのmatchbackで保存されたプロジェクトです。matchbackを更新してください。", "This project was saved with a newer version of matchback. Update matchback to open it.")));
    }
    let b: Book = serde_json::from_value(v).map_err(|_| bad())?;
    let base = from.parent().unwrap_or(from);
    let root = b.recording.now(base);
    // 以前は親フォルダだけを保存していた。収録名が同じ記録だけを開く。
    let root = if root.is_dir() {
        std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path())
            .find(|p| p.file_stem().is_some_and(|n| n == b.name.as_str()) && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("drp")))
            .ok_or_else(|| {
                let name = &b.name;
                Trouble::Say(text!("スイッチング情報（{name}.drp）が見つかりません。", "The switching data ({name}.drp) can't be found."))
            })?
    } else { root };
    if !root.is_file() {
        let p = b.recording.path.display();
        if folder::is_video(&b.recording.path) {
            return Err(Trouble::Say(text!("PGM収録が見つかりません：{p}", "The PGM recording can't be found: {p}")));
        }
        return Err(Trouble::Say(text!("ISO収録が見つかりません：{p}", "The ISO recording can't be found: {p}")));
    }
    let show = if folder::is_video(&root) { pgm::load(&root)? } else { atem::load(&root)? };
    let program = keep::program(&show);
    let same_program = program.is_some() && program == b.program;
    // 末尾への追加だけなら、既に合わせた素材の位置は変わらない
    let extended = program.as_ref().zip(b.program.as_ref()).is_some_and(|(now, old)| now.starts_with(old));
    let cuts = b.cuts;
    let files: Vec<File> = b
        .clips
        .into_iter()
        .map(|c| {
            let path = c.place.now(base);
            let mut f = File { shift: c.shift, used: c.used, ..File::new(0, path.clone()) };
            let stamp = Stamp::read(&path);
            let same = stamp.is_some() && stamp == c.found.as_ref().and_then(|x| x.media.stamp);
            match (path.is_file(), c.found) {
                (false, found) => {
                    f.state = State::Gone;
                    // 同じ素材が戻ったと確認できるまでは、保存だけして同期済みにはしない。
                    if let Some(mut x) = found.filter(|_| !show.bare() || extended) {
                        x.media.path = path;
                        (f.media, f.found) = (Some(x.media.clone()), Some(x));
                    }
                }
                (true, Some(mut x)) if same && (!show.bare() || extended) => {
                    x.media.path = path;
                    (f.media, f.found, f.state) = (Some(x.media.clone()), Some(x), State::Done);
                }
                // 旧形式では素材の同一性を確認できない。手動の位置は候補として残し、確定はしない
                (true, Some(mut x)) if x.media.stamp.is_none() && c.size.is_some() && c.size == stamp.map(|s| s.len)
                    && (x.how == engine::matching::How::Hand || c.shift != 0) => match media::probe(&path) {
                    Ok(m) => {
                        x.media = m.clone();
                        x.hits.clear();
                        x.status = engine::matching::Status::Undecided;
                        (f.media, f.found, f.state) = (Some(m), Some(x), State::Done);
                    }
                    Err(e) => f.state = State::failed(e),
                },
                // 中身が替わっているか、まだ合わせていない素材は、合わせるところから始める
                (true, _) => match media::probe(&path) {
                    Ok(m) => (f.media, f.state, f.shift) = (Some(m), State::Waiting, 0),
                    Err(e) => f.state = State::failed(e),
                },
            }
            f
        })
        .collect();
    // 1本でも合わせ直すなら、カットも見つけ直す
    let whole = same_program && files.iter().all(|f| f.state == State::Done)
        && cuts.first().is_some_and(|t| t.0 == 0) && cuts.last().is_some_and(|t| t.1 == show.total)
        && cuts.windows(2).all(|w| w[0].1 == w[1].0)
        && cuts.iter().all(|&(a, b, i)| a < b && i.is_none_or(|n| n < files.len()));
    let takes = cuts.into_iter().filter(|_| whole).map(|(start, end, i)| Take { start, end, path: i.and_then(|i| files.get(i)).map(|f| f.path.clone()) }).collect();
    Ok((show, files, takes))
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
