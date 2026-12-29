//! ATEMの収録フォルダを読む係。
//!
//! スイッチング情報（.drp）は1行1件のJSONで、前の行から変わった所だけが書いてある。
//! 読み方は iso-assemble（MIT, Copyright (c) 2026 ISO Assemble contributors）を参考にした。
use crate::media::{Media, probe};
use crate::show::{Camera, Part, Shot, Show, Source};
use crate::timecode::{Clock, Rate};
use crate::text;
use crate::trouble::{Result, Trouble};
use crate::words::Text;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// 変わった所だけの記録を、前の状態に重ねる。`_index_` の付いた一覧は、番号どうしで重ねる。
fn merge(old: &mut Value, new: &Value) {
    match new {
        Value::Object(n) => {
            if !old.is_object() {
                *old = Value::Object(Map::new());
            }
            let o = old.as_object_mut().unwrap();
            for (k, v) in n {
                merge(o.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        Value::Array(n) if !n.is_empty() && n.iter().all(|v| v.get("_index_").is_some()) => {
            if !old.is_array() {
                *old = Value::Array(vec![]);
            }
            let o = old.as_array_mut().unwrap();
            for v in n {
                match o.iter_mut().find(|x| x["_index_"] == v["_index_"]) {
                    Some(x) => merge(x, v),
                    None => o.push(v.clone()),
                }
            }
        }
        _ => *old = new.clone(),
    }
}

/// 入れられた物から、収録フォルダを探す。中や外のフォルダを入れられても見つける。
pub fn find(given: &Path) -> Result<PathBuf> {
    let drp = |d: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("drp")) && !hidden(p))
            .collect();
        v.sort();
        v
    };
    // 指定された記録が消えても、同じ場所の別の記録を代わりに開かない。
    if !given.is_dir() && given.extension().is_some_and(|x| x.eq_ignore_ascii_case("drp")) {
        return Ok(given.to_path_buf());
    }
    let dir = if given.is_file() { given.parent().unwrap_or(given) } else { given };
    let mut near = vec![dir.to_path_buf()];
    near.extend(dir.ancestors().skip(1).take(2).map(Path::to_path_buf));
    if let Some(p) = near.iter().find_map(|d| drp(d).into_iter().next()) {
        return Ok(p);
    }
    let mut inside: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).flat_map(|d| drp(&d)).collect();
    inside.sort();
    match inside.len() {
        0 => Err(Trouble::Say(text!("ISO収録が見つかりません。スイッチャーが作ったフォルダを、いちばん上の階層から入れてください。対応しているのは、ATEMのISO収録（.drpの入ったフォルダ）です。", "No ISO recording was found. Drop the top folder that the switcher made. matchback reads ATEM ISO recordings (a folder with a .drp file inside)."))),
        1 => Ok(inside.remove(0)),
        n => Err(Trouble::Say(text!("この中には収録が{n}本あります。1本分のフォルダを入れてください。", "There are {n} recordings in here. Drop the folder of just one."))),
    }
}

pub fn hidden(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

struct Row {
    at: i64,
    session: usize,
    v: Value,
}

/// 記録の行を、本番の頭から数えたフレームを付けて並べる。
fn rows(text: &str, notes: &mut Vec<Text>) -> Result<(Vec<Row>, Clock, i64)> {
    let mut lines: Vec<Value> = Vec::new();
    let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    for (i, l) in all.iter().enumerate() {
        match serde_json::from_str::<Value>(l) {
            Ok(v) => lines.push(v),
            // 電源が落ちた収録では最後の行が途中で切れる。読めた所まで使う。
            Err(_) if i + 1 == all.len() && i > 0 => notes.push(text!("スイッチング情報の最後が欠けています。読めた所まで使います。", "The end of the switching data is missing. Everything up to there is used.")),
            Err(_) => {
                let n = i + 1;
                return Err(Trouble::Say(text!("スイッチング情報（.drp）の{n}行目が読めません。", "Line {n} of the switching data (.drp) can't be read.")));
            },
        }
    }
    let head = lines.first().ok_or_else(|| Trouble::Say(text!("スイッチング情報（.drp）が空です。", "The switching data (.drp) is empty.")))?;
    let tc = head["masterTimecode"].as_str().ok_or_else(|| Trouble::Say(text!("スイッチング情報（.drp）にタイムコードがありません。", "The switching data (.drp) has no timecode.")))?;
    let mode = head["videoMode"].as_str().unwrap_or("");
    let rate = mode
        .rsplit_once(['p', 'i'])
        .and_then(|(_, r)| Rate::parse(r))
        .ok_or_else(|| Trouble::Say(text!("この映像フォーマット（{mode}）には対応していません。", "This video format ({mode}) isn't supported.")))?;
    let clock = Clock::new(rate, tc.contains(';'));
    let origin = clock.frame(tc).ok_or_else(|| Trouble::Say(text!("タイムコード（{tc}）が読めません。", "The timecode ({tc}) can't be read.")))?;

    let mut out: Vec<Row> = Vec::new();
    let (mut session, mut id, mut last, mut days) = (0usize, None::<String>, 0i64, 0i64);
    for v in lines {
        if let Some(r) = v["recordingId"].as_str() {
            if id.as_deref().is_some_and(|i| i != r) {
                session += 1; // 同じ名前で録り直すと、1つのファイルに続けて書かれる
            }
            id = Some(r.to_string());
        }
        let Some(t) = v["masterTimecode"].as_str().and_then(|t| clock.frame(t)) else { continue };
        let mut at = t - origin + days;
        // 分割のお知らせ（素材の名前だけの行）は、少し遅れて書かれることがある
        let only_files = v.as_object().is_some_and(|o| o.keys().all(|k| k == "masterTimecode" || k == "sources"));
        if at < last && !only_files {
            if last - at > clock.day() / 2 {
                days += clock.day(); // 日付をまたいでも続きとして数える
                at += clock.day();
            } else {
                at = last;
            }
        } else if at < last && last - at > clock.day() / 2 {
            at += clock.day();
        }
        if !only_files {
            last = at;
        }
        out.push(Row { at, session, v });
    }
    Ok((out, clock, origin))
}

struct Mark {
    at: i64,
    source: Source,
    mix: i64,
}

pub fn load(given: &Path) -> Result<Show> {
    let drp = find(given)?;
    let root = drp.parent().unwrap_or(Path::new(".")).to_path_buf();
    let raw = std::fs::read(&drp).map_err(|e| Trouble::Say(text!("スイッチング情報を読み込めません（{e}）。", "The switching data can't be read ({e}).")))?;
    if raw.starts_with(b"PK") {
        return Err(Trouble::Say(text!("これはDaVinci Resolveから書き出したプロジェクトです。スイッチャーが作った収録フォルダを入れてください。", "This project was exported from DaVinci Resolve. Drop the recording folder that the switcher made.")));
    }
    let text = String::from_utf8_lossy(&raw);
    let mut notes = Vec::new();
    let (rows, clock, origin) = rows(text.trim_start_matches('\u{feff}'), &mut notes)?;

    // 1. どのファイルが、いつ始まったか
    let mut files: Vec<(String, u32, i64, usize)> = Vec::new();
    let mut names: BTreeMap<u32, String> = BTreeMap::new();
    let mut state = Value::Null;
    let mut session = 0;
    let mut marks: Vec<Mark> = Vec::new();
    let mut spans: Vec<(i64, Option<i64>)> = Vec::new(); // 録画ごとの (始まり, 終わり)
    let mut mixing: Option<(i64, i64)> = None;
    for r in &rows {
        if spans.len() <= r.session {
            if r.session > session {
                state = Value::Null; // 録り直したら、状態も最初から
                mixing = None;
            }
            session = r.session;
            spans.push((r.at, None));
        }
        merge(&mut state, &r.v);
        for s in r.v["sources"].as_array().into_iter().flatten() {
            let (Some(f), Some(i)) = (s["file"].as_str(), s["_index_"].as_u64()) else { continue };
            let whole = state["sources"].as_array().into_iter().flatten().find(|x| x["_index_"].as_u64() == Some(i));
            if whole.is_none_or(|w| w["type"] != "Video") {
                continue;
            }
            let at = s["startTimecode"].as_str().and_then(|t| clock.frame(t)).map_or(r.at, |t| {
                // 時刻は行の時刻とほぼ同じ。日付をまたいだぶんだけ足す
                let d = r.at + origin - t;
                r.at - (d + clock.day() / 2).rem_euclid(clock.day()) + clock.day() / 2
            });
            if !files.iter().any(|(g, cam, _, n)| g == f && *cam == i as u32 && *n == r.session) {
                files.push((f.to_string(), i as u32, at, r.session));
            }
        }
        for s in state["sources"].as_array().into_iter().flatten() {
            if let (Some("Video"), Some(i), Some(n)) = (s["type"].as_str(), s["_index_"].as_u64(), s["name"].as_str()) {
                names.insert(i as u32, n.to_string());
            }
        }

        // 2. 何が映っていたか
        let Some(me) = state["mixEffectBlocks"].as_array().and_then(|a| a.iter().find(|m| m["_index_"].as_u64().unwrap_or(0) == 0)) else { continue };
        if me["onAir"].as_bool() == Some(false) {
            if spans[session].1.is_none() {
                spans[session].1 = Some(r.at);
            }
            continue;
        }
        let Some(src) = me["source"].as_i64() else { continue };
        // 背景（映像そのもの）の切り替えだけを場面転換として扱う。文字だけの出し入れは下で見る
        if me["transitionActive"].as_bool() == Some(true) && me["transitionBackground"].as_bool() != Some(false) {
            mixing = mixing.or(Some((r.at, src)));
            continue;
        }
        let kind = state["sources"].as_array().into_iter().flatten().find(|s| s["_index_"].as_i64() == Some(src));
        let on = |v: &Value| v.as_array().into_iter().flatten().any(|k| k["onAir"].as_bool() == Some(true));
        let source = if me["fadeToBlack"].as_str().is_some_and(|f| f != "Inactive") {
            Source::Program("Fade to black".into())
        } else if on(&me["upstreamKeys"]) || on(&state["downstreamKeys"]) {
            Source::Program("Key".into())
        } else if kind.is_some_and(|k| k["type"] == "Video") {
            Source::Camera(src as u32)
        } else {
            Source::Program(kind.and_then(|k| k["name"].as_str()).map_or_else(|| "Other source".into(), String::from))
        };
        let (at, mix) = match mixing.take() {
            Some((a, from)) if from != src && a < r.at => match me["transitionType"].as_str() {
                None | Some("Mix") => (a, r.at - a),
                // ワイプやスティンガーは作り直せないので、切り替わる間だけPGMの映像を使う
                Some(kind) => {
                    marks.push(Mark { at: a, source: Source::Program(kind.to_string()), mix: 0 });
                    (r.at, 0)
                }
            },
            _ => (r.at, 0),
        };
        if marks.last().is_some_and(|m| m.source == source && spans[session].0 <= m.at) {
            continue;
        }
        marks.push(Mark { at, source, mix });
    }

    // 3. 収録ファイル
    let mut cameras: BTreeMap<u32, Camera> = BTreeMap::new();
    let many = spans.len() > 1;
    let mut gone = Vec::new();
    let mut used = BTreeMap::new();
    for (f, cam, at, session) in &files {
        let Some(p) = real_file(&root, f, many.then_some(session + 1)) else {
            gone.push(Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            continue;
        };
        // 後続の録画が欠けているときに、前の録画を使い回さない。
        if used.insert(p.clone(), *session).is_some_and(|old| old != *session) {
            gone.push(f.clone());
            continue;
        }
        match probe(&p) {
            Ok(media) => cameras.entry(*cam).or_default().iso.push(Part { media, start: *at }),
            Err(_) => gone.push(p.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        }
    }
    if !gone.is_empty() {
        let list = gone.join(", ");
        notes.push(text!("ISO収録に、読み込めないファイルがあります：{list}", "Some files of the ISO recording can't be read: {list}"));
    }
    if cameras.is_empty() {
        return Err(Trouble::Say(text!("各カメラのISO収録（Video ISO Files）が見つかりません。ISO収録をオンにして録ったフォルダを入れてください。", "The camera ISO files (Video ISO Files) can't be found. Drop a folder recorded with ISO recording turned on.")));
    }
    // 分割されたファイルも含め、全カメラで同じフレーム数として扱えることを確かめる
    if let Some(rate) = cameras.values().flat_map(|c| &c.iso).map(|p| p.media.rate).find(|&r| r != clock.rate) {
        let (a, b) = (clock.rate.label(), rate.label());
        return Err(Trouble::Say(text!("スイッチング情報は{a}、映像は{b}で、フレームレートが一致しません。", "The frame rates don't match: {a} in the switching data, {b} in the video.")));
    }
    for (i, c) in cameras.iter_mut() {
        c.name = names.get(i).cloned().unwrap_or_else(|| format!("Camera {i}"));
        c.iso.sort_by_key(|p| p.start);
        c.wav = c.iso.iter().filter_map(|p| Some((sound_beside(&root, &p.media.path)?, p.start))).collect();
    }

    for camera in cameras.values_mut() {
        for (path, start) in &camera.wav {
            if let Some(media) = crate::media::probe_wave(path, clock) {
                camera.wav_parts.push(Part { media, start: *start });
            } else {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                notes.push(text!("読み込めないWAVを除きました：{name}", "Skipped an unreadable WAV file: {name}"));
            }
        }
    }

    let any = &cameras.values().max_by_key(|c| c.iso.len()).unwrap().iso;
    let program = program_files(&drp, any, &clock, origin, &used)?;
    if program.is_empty() {
        notes.push(text!("PGM収録が見つかりません。書き出し時に使える音声を確認してください。", "The PGM recording can't be found. Check the available audio when exporting."));
    }

    if !program.is_empty() && program.iter().any(|p| p.media.channels() == 0) {
        notes.push(text!("PGM収録に音声のないファイルがあります。", "Some files in the PGM recording have no audio."));
    }

    // 4. カットの一覧
    let mut shots: Vec<Shot> = Vec::new();
    let mut total = 0;
    for (n, (a, b)) in spans.iter().enumerate() {
        let last = cameras.values().flat_map(|c| &c.iso).chain(&program).filter(|p| p.start >= *a - 2 && spans.get(n + 1).is_none_or(|s| p.start < s.0)).map(Part::end).max().unwrap_or(*a);
        let end = b.filter(|b| *b > *a).map_or(last, |b| b.min(last));
        if end <= *a {
            continue;
        }
        if *a > total {
            shots.push(Shot { start: total, end: *a, source: Source::Nothing, mix: 0 });
        }
        let here: Vec<&Mark> = marks.iter().filter(|m| m.at >= *a && m.at < end).collect();
        for (i, m) in here.iter().enumerate() {
            let start = if i == 0 { *a } else { m.at };
            let stop = here.get(i + 1).map_or(end, |x| x.at);
            if stop > start {
                shots.push(Shot { start, end: stop, source: m.source.clone(), mix: if i == 0 { 0 } else { m.mix } });
            }
        }
        total = end;
    }
    if shots.is_empty() || total < 1 {
        return Err(Trouble::Say(text!("この収録には、使える映像がありません。", "There is no usable video in this recording.")));
    }
    // 映像の無いカメラに切り替えている所は、PGMで埋める
    for s in &mut shots {
        if let Source::Camera(c) = s.source {
            if !cameras.contains_key(&c) {
                s.source = Source::Program(names.get(&c).cloned().unwrap_or_else(|| format!("Camera {c}")));
            }
        }
    }
    let name = drp.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Show { drp: Some(drp), root, name, clock, origin, total, cameras, program, shots, notes })
}

/// 記録に書かれた名前から、本物のファイルを探す。録り直しがあると、1本目の名前の後ろに「 01」が付く。
fn real_file(root: &Path, name: &str, session: Option<usize>) -> Option<PathBuf> {
    let p = root.join(name.replace('\\', "/"));
    if !p.starts_with(root) || name.contains("..") {
        return None;
    }
    let (stem, ext) = (p.file_stem()?.to_string_lossy().into_owned(), p.extension()?.to_string_lossy().into_owned());
    let mut tries = vec![];
    if let Some(n) = session {
        tries.push(p.with_file_name(format!("{stem} {n:02}.{ext}")));
    }
    tries.push(p.clone());
    if session.is_none() {
        tries.push(p.with_file_name(format!("{stem} 01.{ext}")));
    }
    tries.push(p.with_extension("mov"));
    // フォルダごと移したときに、中の階層が変わっていても拾う
    tries.push(root.join(p.file_name()?));
    tries.into_iter().find(|t| t.is_file())
}

/// 「○○ CAM 2 01.mp4」と同じ名前の音声
fn sound_beside(root: &Path, video: &Path) -> Option<PathBuf> {
    let stem = video.file_stem()?.to_string_lossy().into_owned();
    ["wav", "WAV"].iter().map(|x| root.join("Audio Source Files").join(format!("{stem}.{x}"))).find(|p| p.is_file())
}

/// 収録名そのもの、または末尾に分割番号が付いたもの。番号は1から数える。
fn segment(name: &str, stem: &str) -> Option<usize> {
    let tail = stem.strip_prefix(name)?.trim_start_matches([' ', '_', '-']);
    if stem == name {
        Some(0)
    } else {
        tail.parse::<usize>().ok()?.checked_sub(1)
    }
}

/// PGMの映像。カメラごとの映像と同じ分かれ方をしている。
fn program_files(drp: &Path, like: &[Part], clock: &Clock, origin: i64, iso: &BTreeMap<PathBuf, usize>) -> Result<Vec<Part>> {
    let root = drp.parent().unwrap_or(Path::new("."));
    let name = drp.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let number = |m: &Media| segment(&name, &m.path.file_stem()?.to_string_lossy().to_lowercase());
    let by_tc = |m: &Media| {
        let at = (clock.frame(m.tc.as_deref()?)? - origin).rem_euclid(clock.day());
        like.iter().position(|p| (p.start - at).abs() <= 2)
    };
    let mut found: Vec<Media> = std::fs::read_dir(root)
        .into_iter().flatten().flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mp4") || x.eq_ignore_ascii_case("mov")) && !hidden(p))
        .filter(|p| !iso.contains_key(p))
        .filter_map(|p| probe(&p).ok())
        .filter(|m| m.rate == clock.rate)
        .collect();
    // 収録名の一致する組があれば、確認用の動画などは並び順の計算にも入れない。
    let named = found.iter().any(|m| number(m).is_some());
    if named {
        found.retain(|m| number(m).is_some());
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    let ambiguous = || Trouble::Say(text!("PGM収録を特定できません。収録フォルダの直下には、PGM収録とその分割ファイルだけを置いてください。", "The PGM recording is ambiguous. Keep only the PGM recording and its segments at the top of the recording folder."));
    let extra = found.len() > like.len();
    let mut groups = vec![Vec::new(); like.len()];
    // タイムコード、次に分割番号を使う。名前を変えた収録は、本数が合えば従来通り並び順も使う。
    for (j, media) in found.into_iter().enumerate() {
        let tc = by_tc(&media);
        let n = number(&media);
        let Some(i) = tc.or(n).or_else(|| (!extra).then_some(j)) else { continue };
        let Some(part) = like.get(i) else { continue };
        let rank = (tc.is_some(), n == Some(i), std::cmp::Reverse(media.frames.abs_diff(part.media.frames)));
        groups[i].push((rank, media));
    }
    let mut out = Vec::new();
    for (mut candidates, part) in groups.into_iter().zip(like) {
        candidates.sort_by_key(|(rank, _)| *rank);
        if let Some((rank, media)) = candidates.pop() {
            if candidates.last().is_some_and(|(other, _)| *other == rank) {
                return Err(ambiguous());
            }
            out.push(Part { media, start: part.start });
        } else if extra && !named {
            return Err(ambiguous());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(rows: &[Value]) -> String {
        rows.iter().map(|r| r.to_string() + "\n").collect()
    }

    #[test]
    fn 変わった所だけを重ねる() {
        let mut s = json!({"sources":[{"_index_":1,"name":"Camera 1","file":"a"},{"_index_":2,"name":"Camera 2"}]});
        merge(&mut s, &json!({"sources":[{"_index_":1,"file":"b"}]}));
        assert_eq!(s["sources"][0]["name"], "Camera 1");
        assert_eq!(s["sources"][0]["file"], "b");
        assert_eq!(s["sources"][1]["name"], "Camera 2");
    }

    #[test]
    fn 日付をまたいでも続きとして数える() {
        let t = text(&[
            json!({"videoMode":"1080p29.97","recordingId":"a","masterTimecode":"23:59:59;29","mixEffectBlocks":[{"_index_":0,"source":3,"onAir":true}]}),
            json!({"videoMode":"1080p29.97","recordingId":"a","masterTimecode":"00:00:00;00","mixEffectBlocks":[{"_index_":0,"source":4}]}),
            json!({"masterTimecode":"00:00:10;00","mixEffectBlocks":[{"_index_":0,"source":1}]}),
        ]);
        let (r, _, _) = rows(&t, &mut vec![]).unwrap();
        assert_eq!(r.iter().map(|r| r.at).collect::<Vec<_>>(), [0, 1, 301]);
        assert!(r.iter().all(|r| r.session == 0));
    }

    #[test]
    fn 最後が欠けた記録は読めた所まで使う() {
        let mut notes = vec![];
        let t = text(&[json!({"videoMode":"1080p60","masterTimecode":"10:00:00:00"}), json!({"masterTimecode":"10:00:01:00"})]) + "{\"masterTimec";
        assert_eq!(rows(&t, &mut notes).unwrap().0.len(), 2);
        assert_eq!(notes.len(), 1);
        assert!(rows("{\"masterTimec\n{}", &mut vec![]).is_err());
    }

    #[test]
    fn 録り直しは別の録画として分ける() {
        let t = text(&[
            json!({"videoMode":"1080p60","recordingId":"a","masterTimecode":"10:00:00:00"}),
            json!({"masterTimecode":"10:00:10:00","mixEffectBlocks":[{"_index_":0,"onAir":false}]}),
            json!({"videoMode":"1080p60","recordingId":"b","masterTimecode":"11:00:00:00"}),
        ]);
        let r = rows(&t, &mut vec![]).unwrap().0;
        assert_eq!(r.iter().map(|r| r.session).collect::<Vec<_>>(), [0, 0, 1]);
        assert_eq!(r[2].at, 3600 * 60);
    }
}
