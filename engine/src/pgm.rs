//! ISO収録が無いとき。PGM収録のファイルだけから、本番1つぶんの形（show::Show）を作る。
//!
//! カットの位置とカメラは、ファイルのどこにも書かれていない。元素材を同期したあとで、cuts.rs が映像から見つける。
use crate::folder::is_video;
use crate::matching::Found;
use crate::media::{Media, probe};
use crate::show::{Part, Shot, Show, Source};
use crate::text;
use crate::timecode::Clock;
use crate::trouble::{Result, Trouble};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// ファイル名のうち、後ろに付いた番号より前。続きの録画は、ここが同じになる
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().trim_end_matches(|c: char| c.is_ascii_digit()).to_string()).unwrap_or_default()
}

fn alike(a: &Media, b: &Media) -> bool {
    a.rate == b.rate && a.size == b.size && a.codec == b.codec && a.audio == b.audio && a.field == b.field
}

/// b のタイムコードが、a の終わりにぴったり続いているか。レコーダーが1本の録画を自動で分けると、こうなる
fn follows(a: &Media, b: &Media) -> bool {
    let (Some(x), Some(_)) = (&a.tc, &b.tc) else { return false };
    let day = Clock::new(a.rate, x.contains(';')).day();
    let gap = (b.start() - a.start() - a.frames).rem_euclid(day);
    alike(a, b) && a.drop() == b.drop() && (gap <= 1 || gap == day - 1)
}

/// PGM収録を読む。レコーダーが自動で分けた続きのファイルは、同じフォルダから見つけてつなぐ。
pub fn load(given: &Path) -> Result<Show> {
    let first = probe(given)?;
    let near: Vec<PathBuf> = given.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p != given && is_video(p) && !crate::atem::hidden(p) && p.extension() == given.extension() && stem(p) == stem(given)).collect();
    let mut rest: Vec<Media> = if first.tc.is_some() { near.iter().filter_map(|p| probe(p).ok()).collect() } else { vec![] };
    let mut all = vec![first];
    while let Some(i) = rest.iter().position(|m| follows(m, &all[0])) {
        all.insert(0, rest.swap_remove(i));
    }
    while let Some(i) = rest.iter().position(|m| follows(all.last().unwrap(), m)) {
        all.push(rest.swap_remove(i));
    }
    let head = &all[0];
    let name = head.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // タイムコードの無いファイルは、編集ソフトの新しいタイムラインと同じ 01:00:00 から数える
    let clock = Clock::new(head.rate, head.tc.as_ref().map_or(head.rate.ntsc() && head.rate.base() % 30 == 0, |t| t.contains(';')));
    let origin = head.tc.as_ref().and_then(|t| clock.frame(t)).unwrap_or_else(|| clock.frame("01:00:00:00").unwrap_or(0));
    let root = head.path.clone();
    let mut notes = vec![];
    if all.iter().any(|m| m.uneven) {
        notes.push(text!("PGM収録が可変フレームレート（VFR）です。カットの位置がずれることがあります。", "The PGM recording has a variable frame rate (VFR). Cuts may be off by a few frames."));
    }
    if all.iter().all(|m| m.channels() == 0) {
        notes.push(text!("PGM収録に音声がありません。映像だけで同期します。", "The PGM recording has no audio. Clips are synced by picture only."));
    }
    let (mut program, mut total) = (vec![], 0);
    for media in all {
        let start = total;
        total += media.frames;
        program.push(Part { media, start });
    }
    let shots = vec![Shot { start: 0, end: total, source: Source::Nothing, mix: 0 }];
    Ok(Show { drp: None, root, name, clock, origin, total, cameras: BTreeMap::new(), program, shots, notes })
}

/// 左の枠に落とされた物から、PGM収録を1つ選ぶ。フォルダなら中を見る。続きのファイルどうしなら、どれでもよい。
pub fn pick(given: &[PathBuf]) -> Result<PathBuf> {
    let all = crate::folder::all(given);
    let Some(first) = all.first() else {
        return Err(Trouble::Say(text!("動画ファイルが見つかりませんでした。", "No video files were found.")));
    };
    if all.len() > 1 {
        let one: Vec<PathBuf> = load(first)?.program.into_iter().map(|p| p.media.path).collect();
        if all.iter().any(|p| !one.contains(p)) {
            let n = all.len();
            return Err(Trouble::Say(text!("動画が{n}本あり、どれがPGM収録か判断できません。PGM収録のファイルだけを、左にドロップしてください。", "There are {n} videos, and the PGM recording can't be told apart. Drop only the PGM recording on the left.")));
        }
    }
    Ok(first.clone())
}

/// カメラの番号を決める。同じフォルダの、同じ形式で名前の付き方も同じ、録画の時間が重ならないファイルを、1台のカメラとみなす。
/// すでに番号のある素材は動かさない。
pub fn number(found: &mut [&mut Found]) {
    let span = |f: &Found| (-f.lag, -f.lag + f.media.seconds);
    for i in 0..found.len() {
        if found[i].camera.is_some() {
            continue;
        }
        let me = &found[i];
        let (a, b) = span(me);
        let near = |f: &Found| f.media.path.parent() == me.media.path.parent() && alike(&f.media, &me.media) && stem(&f.media.path) == stem(&me.media.path);
        let of = |c: u32| found.iter().filter(move |f| f.camera == Some(c));
        let cams: Vec<u32> = (1..=found.len() as u32 + found.iter().filter_map(|f| f.camera).max().unwrap_or(0)).collect();
        let same = cams.iter().find(|&&c| of(c).any(|f| near(f)) && of(c).all(|f| { let (x, y) = span(f); y <= a + 0.5 || b <= x + 0.5 }));
        let c = same.or_else(|| cams.iter().find(|&&c| of(c).next().is_none())).copied();
        found[i].camera = c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timecode::Rate;

    fn media(path: &str, seconds: f64, tc: Option<&str>) -> Media {
        let rate = Rate { num: 30000, den: 1001 };
        Media { wave: None, stamp: None, path: path.into(), seconds, rate, frames: (seconds * rate.fps()).round() as i64, counted: true, size: (1920, 1080), tc: tc.map(Into::into), audio: vec![2], codec: "h264".into(), uneven: false, field: None, lead: 0.0, zero: 0.0, run_up: None }
    }
    fn found(path: &str, start: f64, seconds: f64) -> Found {
        Found { lag: -start, ..Found::new(media(path, seconds, None)) }
    }

    #[test]
    fn 自動で分かれた録画は_タイムコードで続きと分かる() {
        let a = media("/r/REC_001.mov", 60.06, Some("18:59:30;00"));
        let clock = Clock::new(a.rate, true);
        let next = clock.tc(a.start() + a.frames);
        assert!(follows(&a, &media("/r/REC_002.mov", 10.0, Some(&next))));
        assert!(!follows(&a, &media("/r/REC_002.mov", 10.0, Some("19:10:00;00"))));
        assert!(!follows(&a, &media("/r/REC_002.mov", 10.0, None)));
        // 日付をまたいで分かれた録画
        let late = media("/r/REC_003.mov", 60.06, Some("23:59:30;00"));
        assert!(follows(&late, &media("/r/REC_004.mov", 10.0, Some(&clock.tc((late.start() + late.frames) % clock.day())))));
    }

    #[test]
    fn 重ならない続きのファイルは同じカメラにする() {
        let mut all = [
            found("/c/1/A001.MOV", 0.0, 100.0),
            found("/c/2/C0001.MP4", 0.0, 40.0),
            found("/c/2/C0002.MP4", 45.0, 50.0),
            found("/c/3/C0001.MP4", 0.0, 100.0),
        ];
        number(&mut all.iter_mut().collect::<Vec<_>>());
        assert_eq!(all.iter().map(|f| f.camera.unwrap()).collect::<Vec<_>>(), [1, 2, 2, 3]);
        // 全カメラの素材を1つのフォルダに入れていても、名前の付き方と重なりで分ける
        let mut one = [found("/c/A001.MOV", 0.0, 30.0), found("/c/C0001.MOV", 50.0, 40.0), found("/c/C0002.MOV", 60.0, 50.0)];
        one[2].camera = Some(1); // 人が選んだ番号は動かさない
        number(&mut one.iter_mut().collect::<Vec<_>>());
        assert_eq!(one.iter().map(|f| f.camera.unwrap()).collect::<Vec<_>>(), [2, 3, 1]);
    }
}
