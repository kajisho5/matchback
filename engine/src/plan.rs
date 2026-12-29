//! タイムラインの設計図を作る係。編集ソフトごとの書き方は、ここでは一切考えない。
//!
//! カメラごとに「本番のどこからどこまで、どのファイルの何フレーム目から」を並べる。
//! - 録画が途切れている所は、スイッチャーが録ったカメラの映像（ISO）で埋める（黒い穴を作らない）。
//! - クロックのずれは、そのカメラが映っていない瞬間に1フレームだけ詰めて（または戻して）吸収する。
use crate::show::{Show, Source};
use crate::matching::{Found, Status};
use crate::media::Media;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// カメラの元素材
    Original,
    /// スイッチャーが録ったカメラの映像
    Iso,
    /// 収録のPGM
    Program,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// 本番のフレーム
    pub start: i64,
    pub end: i64,
    pub path: PathBuf,
    /// そのファイルの何フレーム目から
    pub src: i64,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cut {
    pub start: i64,
    pub end: i64,
    /// 使う角度。None は録画と録画の間（何も無い）
    pub angle: Option<u32>,
    /// 頭に付く場面転換の長さと、始まるフレーム
    pub mix: i64,
    pub mix_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angle {
    pub name: String,
    pub pieces: Vec<Piece>,
}

/// クロックのずれを1フレーム詰めた所
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slip {
    pub camera: u32,
    pub at: i64,
    /// PGMに出ている最中だったか
    pub seen: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub angles: BTreeMap<u32, Angle>,
    /// PGMの角度の番号
    pub program: u32,
    pub cuts: Vec<Cut>,
    pub slips: Vec<Slip>,
    /// 元素材が無くてISOで埋めた所 (カメラ, 始まり, 終わり)
    pub holes: Vec<(u32, i64, i64)>,
    /// 録画が重なっていて使わなかったぶん (ファイル, フレーム数)
    pub overlaps: Vec<(PathBuf, i64)>,
    /// 映像を元素材に替えた区間にも残す、収録時の音声候補。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wav_audio: BTreeMap<u32, Vec<Piece>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub iso_audio: BTreeMap<u32, Vec<Piece>>,
    /// 使うファイルの素性
    pub media: BTreeMap<PathBuf, Media>,
}

/// 1本の元素材を、ズレを吸収しながら区切る。
fn pieces_of(s: &Found, show: &Show, on: &[(i64, i64)]) -> (Vec<Piece>, Vec<Slip>) {
    let (big, fo) = (show.fps(), s.media.rate.fps());
    // 本番の k フレーム目に見えるべき、元素材の位置（小数）
    let pos = |k: i64| s.time(k as f64 / big) * fo + 1e-6;
    let part = |x: f64| x - x.floor();
    // 本番の1フレームが、元素材の何フレームぶんか
    let u = (fo / big).min(1.0);
    let mut k = ((-s.lag * big).ceil() as i64 - 2).max(0);
    // 元素材のフレームの切れ目に合わせて始める
    while pos(k) < 0.0 || part(pos(k)) >= u + 1e-9 {
        k += 1;
    }
    let mut end = show.total.min(k + ((s.media.frames as f64 - pos(k)) / fo * big) as i64 + 2);
    while end > k && pos(end - 1) >= s.media.frames as f64 {
        end -= 1;
    }
    let drift = s.slope * fo / big; // 1フレーム進むごとにずれる量
    let busy = |q: i64| on.iter().any(|&(a, b)| a <= q && q < b);
    let (mut out, mut slips) = (vec![], vec![]);
    let piece = |a: i64, b: i64| Piece { start: a, end: b, path: s.media.path.clone(), src: pos(a).floor() as i64, kind: Kind::Original };
    let ratio = big / fo;
    if fo < big * 0.99 && (ratio - ratio.round()).abs() > 0.01 {
        // 24fpsや25fpsの素材は、フレームの切れ目がいちばんそろう所から始める
        let near = (k..end.min(k + 90)).min_by(|&a, &b| part(pos(a) + 1e-4).total_cmp(&part(pos(b) + 1e-4)));
        if let Some(near) = near.filter(|n| *n > k) {
            out.push(piece(k, near));
            k = near;
        }
    }
    while k < end {
        let e0 = part(pos(k));
        let room = if drift > 0.0 { u - e0 } else { e0 };
        let mut next = if drift.abs() < 1e-9 { end } else { k + ((room / drift.abs()) as i64 + 1).max(1) };
        if next < end && busy(next) {
            // 映っている最中なら、映っていない所まで動かす（増えるズレは0.6フレームまで）
            let give = (0.6 * u / drift.abs()) as i64;
            let near = on.iter().flat_map(|&(a, b)| [a - 1, b]).filter(|&q| (q - next).abs() <= give && k < q && q < end && !busy(q)).min_by_key(|q| ((q - next).abs(), *q));
            next = near.unwrap_or(next);
        }
        next = next.min(end);
        while next < end && part(pos(next)) >= u + 1e-9 {
            next += 1;
        }
        out.push(piece(k, next));
        if next < end {
            slips.push(Slip { camera: s.camera.unwrap_or(0), at: next, seen: busy(next) });
        }
        k = next;
    }
    (out, slips)
}

pub fn build(show: &Show, found: &[&Found]) -> Plan {
    let mut plan = Plan { wav_audio: BTreeMap::new(), iso_audio: BTreeMap::new(), angles: BTreeMap::new(), program: show.cameras.keys().max().unwrap_or(&0) + 1, cuts: vec![], slips: vec![], holes: vec![], overlaps: vec![], media: BTreeMap::new() };
    for (&cam, c) in &show.cameras {
        // カメラの元素材のオフセットやクロック補正は、収録済みの音声には適用しない。
        // 録り直しや分割の境目を越えず、欠けた所は別の音で埋めない。
        for (i, iso) in c.iso.iter().enumerate() {
            let until = c.iso.get(i + 1).map_or(show.total, |q| q.start.min(show.total)).min(iso.end());
            let start = iso.start.max(0);
            let mut add = |part: &crate::show::Part, tracks: &mut BTreeMap<u32, Vec<Piece>>| {
                let end = until.min(part.end());
                if end <= start || part.media.channels() == 0 { return }
                let path = part.media.path.clone();
                plan.media.insert(path.clone(), part.media.clone());
                tracks.entry(cam).or_default().push(Piece { start, end, path, src: start - part.start, kind: Kind::Iso });
            };
            add(iso, &mut plan.iso_audio);
            if let Some(wav) = c.wav_parts.iter().find(|w| w.start == iso.start && w.media.path.file_stem() == iso.media.path.file_stem()) {
                add(wav, &mut plan.wav_audio);
            }
        }
        let on = show.shown(cam);
        let mut mine: Vec<&&Found> = found.iter().filter(|f| f.camera == Some(cam) && f.status == Status::Matched).collect();
        mine.sort_by(|a, b| b.lag.total_cmp(&a.lag));
        let mut own: Vec<Piece> = vec![];
        for s in mine {
            let (mut p, slips) = pieces_of(s, show, &on);
            if let Some(last) = own.last().map(|q| q.end) {
                // 前のファイルと重なるぶんは切る
                let lost: i64 = p.iter().map(|q| (q.end.min(last) - q.start).max(0)).sum();
                if lost > 2 {
                    plan.overlaps.push((s.media.path.clone(), lost));
                }
                p.retain(|q| q.end > last);
                if let Some(q) = p.first_mut().filter(|q| q.start < last) {
                    let (big, fo) = (show.fps(), s.media.rate.fps());
                    let step = ((big / fo).round() as i64).max(1);
                    let lap = last - q.start;
                    let cut = lap + (step - lap % step) % step;
                    q.start += cut;
                    q.src += (cut as f64 * fo / big).round() as i64;
                }
                p.retain(|q| q.end > q.start);
            }
            let first = p.first().map_or(i64::MAX, |q| q.start);
            if !p.is_empty() {
                plan.media.insert(s.media.path.clone(), s.media.clone());
            }
            own.extend(p);
            plan.slips.extend(slips.into_iter().filter(|x| x.at > first));
        }
        let mut full: Vec<Piece> = vec![];
        let mut at = 0;
        for p in own.into_iter().map(Some).chain([None]) {
            let stop = p.as_ref().map_or(show.total, |p| p.start);
            if stop > at {
                // 元素材が無い所はISOで埋める
                for q in &c.iso {
                    let (a, b) = (at.max(q.start), stop.min(q.end()));
                    if b > a {
                        full.push(Piece { start: a, end: b, path: q.media.path.clone(), src: a - q.start, kind: Kind::Iso });
                        plan.media.insert(q.media.path.clone(), q.media.clone());
                    }
                }
                plan.holes.push((cam, at, stop));
            }
            if let Some(p) = p {
                at = p.end;
                full.push(p);
            }
        }
        // ISO収録が無いと、素材の決まっていないカメラには映すものが無い
        if !full.is_empty() {
            plan.angles.insert(cam, Angle { name: c.name.clone(), pieces: full });
        }
    }
    let pieces = show.program.iter().filter(|p| p.start < show.total).map(|p| Piece { start: p.start, end: p.end().min(show.total), path: p.media.path.clone(), src: 0, kind: Kind::Program }).collect();
    plan.angles.insert(plan.program, Angle { name: "PGM".into(), pieces });
    plan.media.extend(show.program.iter().map(|p| (p.media.path.clone(), p.media.clone())));
    for (i, s) in show.shots.iter().enumerate() {
        let next = show.shots.get(i + 1);
        let cut = Cut {
            start: if i > 0 { s.start + s.mix / 2 } else { 0 },
            end: next.map_or(show.total, |n| n.start + n.mix / 2),
            angle: match s.source {
                Source::Camera(c) if plan.angles.contains_key(&c) => Some(c),
                Source::Camera(_) => Some(plan.program),
                Source::Program(_) => Some(plan.program),
                Source::Nothing => None,
            },
            mix: s.mix,
            mix_at: s.start,
        };
        plan.push_cut(cut);
    }
    plan
}

impl Plan {
    /// 選んだカメラの映像が欠ける区間だけPGMに切り替える。元のカットの境目は残す。
    fn push_cut(&mut self, mut cut: Cut) {
        let Some(cam) = cut.angle.filter(|&c| c != self.program) else {
            self.cuts.push(cut);
            return;
        };
        let pieces = &self.angles[&cam].pieces;
        let first = pieces.partition_point(|p| p.end <= cut.start);
        let mut at = cut.start;
        let mut gaps = Vec::new();
        for p in &pieces[first..] {
            if p.start >= cut.end { break }
            if at < p.start { gaps.push((at, p.start)) }
            at = at.max(p.end);
        }
        if at < cut.end { gaps.push((at, cut.end)) }
        for (a, b) in gaps {
            if cut.start < a {
                self.cuts.push(Cut { end: a, ..cut.clone() });
            }
            // 欠けた区間の境目で、存在しない映像とミックスしない。
            self.cuts.push(Cut { start: a, end: b, angle: Some(self.program), mix: 0, mix_at: a });
            (cut.start, cut.mix, cut.mix_at) = (b, 0, b);
        }
        if cut.start < cut.end {
            self.cuts.push(cut);
        }
    }


    /// 本番の k フレーム目に、その角度で映るもの
    pub fn at(&self, angle: u32, k: i64) -> Option<&Piece> {
        let p = &self.angles.get(&angle)?.pieces;
        let i = p.partition_point(|q| q.end <= k);
        p.get(i).filter(|q| q.start <= k)
    }
    /// その断片の、本番の k フレーム目に映る素材のフレーム
    pub fn frame(&self, p: &Piece, k: i64, fps: f64) -> i64 {
        let fo = self.media.get(&p.path).map_or(fps, |m| m.rate.fps());
        p.src + ((k - p.start) as f64 * fo / fps + 1e-6).floor() as i64
    }
    /// 実際に使うファイル
    pub fn used(&self) -> Vec<&Media> {
        let mut seen: Vec<&PathBuf> = self.angles.values().flat_map(|a| a.pieces.iter().map(|p| &p.path)).collect();
        seen.sort();
        seen.dedup();
        seen.into_iter().filter_map(|p| self.media.get(p)).collect()
    }
    /// PGMの1フレームごとに、元素材に替わったか。(始まり, 終わり, 種類) の並びで返す
    pub fn air(&self) -> Vec<(i64, i64, Kind)> {
        let mut out: Vec<(i64, i64, Kind)> = vec![];
        for c in &self.cuts {
            let Some(a) = c.angle.and_then(|a| self.angles.get(&a)) else { continue };
            for p in a.pieces.iter().filter(|p| p.end > c.start && p.start < c.end) {
                let (s, e) = (p.start.max(c.start), p.end.min(c.end));
                match out.last_mut() {
                    Some(l) if l.2 == p.kind && l.1 == s => l.1 = e,
                    _ => out.push((s, e, p.kind)),
                }
            }
        }
        out
    }
}
