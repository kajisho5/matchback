//! 元素材1本ずつについて「どのカメラの、本番の何秒目からか」を決める。
//!
//! 流れ: 音で当たり → 絵でカメラを見分ける → 絵で1フレーム単位 → 何か所も測ってクロックのずれまで求める。
//! 自信が持てないものは「決められない」のまま返す。黙って決めない。
use crate::show::Show;
use crate::media::{self, Album, Media, PIC, PIX, SR};
use crate::mp4;
use crate::picture::{Hit, Strip, compare, halve, lively, seek};
use crate::sound::{Ear, Feature, Wave, search};
use crate::tools::Stop;
use crate::text;
use crate::trouble::Result;
use crate::words::Text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// 1か所を見くらべる長さ（フレーム）
const LOOK: i64 = 60;
/// 動きがゆっくりで、どこを測っても決め手に欠けるとき、これだけの場所がそろって初めて決める
const CROWD: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// 音で当たりを付けて、絵で決めた
    Sound,
    /// 音が使えず、絵だけで決めた
    Picture,
    /// 人が決めた
    Hand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// 合った
    Matched,
    /// 決められない
    Undecided,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Found {
    pub media: Media,
    pub camera: Option<u32>,
    /// 元素材の時刻 = 本番の時刻 + lag + slope × 本番の時刻
    pub lag: f64,
    pub slope: f64,
    pub how: How,
    pub status: Status,
    pub hits: Vec<Hit>,
    /// 測った所での、いちばん大きい外れ（フレーム）
    pub worst: Option<f64>,
    /// 決められない理由
    pub note: Text,
}

impl Found {
    pub fn new(media: Media) -> Found {
        Found { media, camera: None, lag: 0.0, slope: 0.0, how: How::Sound, status: Status::Undecided, hits: vec![], worst: None, note: Text::default() }
    }
    /// 本番の t 秒に映っているのは、元素材の何秒目か
    pub fn time(&self, t: f64) -> f64 {
        t + self.lag + self.slope * t
    }
    /// 本番の頭から数えて、元素材が始まるフレーム（小数）
    pub fn begins(&self, fps: f64) -> f64 {
        -self.lag / (1.0 + self.slope) * fps
    }
}

/// 何人かで手分けして片付ける
pub fn share<T: Sync, R: Send>(jobs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2)).clamp(2, 6).min(jobs.len().max(1));
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..hands)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = vec![];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(j) = jobs.get(i) else { return mine };
                        mine.push((i, f(j)));
                    }
                })
            })
            .collect();
        all.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

pub struct Matcher<'a> {
    show: &'a Show,
    fps: f64,
    stop: Stop,
    pub album: Album,
    program: Option<Feature>,
    /// PGMの音声の波（画面に描く）
    pub wave: Wave,
    /// カメラごとの入力の音。PGMの音声で当たりが付かないときだけ読む
    inputs: OnceLock<Vec<Feature>>,
    /// カメラごと・フレームごとの動きの量
    motion: BTreeMap<u32, Vec<f32>>,
    /// どのカメラもよく動いている所。見分けるときに使い回す
    marks: Vec<i64>,
}

/// 分かれた収録の音を、本番の時刻に並べて聞く
fn hear(parts: &[(Media, i64)], fps: f64, stop: &Stop, wave: &mut Wave, tell: &dyn Fn(f32)) -> Result<Option<Feature>> {
    let mut ear = Ear::default();
    let total: f64 = parts.iter().map(|(m, _)| m.seconds).sum::<f64>().max(1.0);
    for (m, start) in parts {
        let from = (*start as f64 / fps * SR as f64).round() as usize;
        ear.silence_until(from);
        wave.push(&vec![0.0; from.saturating_sub(wave.heard())]);
        let ch = m.channels();
        let mut mono = Vec::new();
        media::listen(m, stop, |x| {
            mono.clear();
            mono.extend(x.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32));
            ear.push(&mono);
            wave.push(&mono);
            tell((ear.heard() as f64 / SR as f64 / total).min(1.0) as f32);
            Ok(())
        })?;
    }
    Ok(ear.finish())
}

impl<'a> Matcher<'a> {
    pub fn new(show: &'a Show, stop: &Stop, tell: &dyn Fn(f32)) -> Result<Matcher<'a>> {
        let fps = show.fps();
        let mut wave = Wave::default();
        // PGMが無ければ、カメラの映像に入っている音（ATEMはPGMの音声を入れている）を使う
        let parts: Vec<(Media, i64)> = if show.program.is_empty() { &show.cameras.values().next().unwrap().iso } else { &show.program }.iter().map(|p| (p.media.clone(), p.start)).collect();
        let program = hear(&parts, fps, stop, &mut wave, tell)?;
        let motion: BTreeMap<u32, Vec<f32>> = show
            .cameras
            .iter()
            .map(|(&cam, c)| {
                let mut v = vec![0f32; show.total as usize];
                for p in &c.iso {
                    let m = mp4::index(&p.media.path).map(|i| i.motion()).filter(|m| m.len() as i64 >= p.media.frames - 1);
                    let mean = m.as_ref().map_or(1.0, |m| m.iter().sum::<f32>() / m.len() as f32).max(1.0);
                    for k in p.start.max(0)..p.end().min(show.total) {
                        // 目次が読めない形式なら、どこも同じ動きとみなす
                        v[k as usize] = m.as_ref().map_or(1.0, |m| m.get((k - p.start) as usize).copied().unwrap_or(0.0) / mean);
                    }
                }
                (cam, v)
            })
            .collect();
        let mut both = vec![0f32; show.total as usize];
        for v in motion.values() {
            for (b, x) in both.iter_mut().zip(v) {
                *b += x.min(4.0);
            }
        }
        let every = (show.total as f64 / fps / 10.0).ceil().max(1.0) as usize;
        let marks = lively(&both, LOOK as usize, every).into_iter().map(|k| k as i64).collect();
        Ok(Matcher { show, fps, stop: stop.clone(), album: Album::default(), program, wave, inputs: OnceLock::new(), motion, marks })
    }

    /// 音で当たりを付ける。候補を良い順に返す。
    fn listen(&self, m: &Media, tell: &dyn Fn(f32)) -> Result<Vec<(f64, f64)>> {
        let ch = m.channels();
        if ch == 0 {
            return Ok(vec![]);
        }
        // 1・2ch、3・4ch… と2つずつに分ける。PA音源とエアーを混ぜると、合わせ間違いの元になる
        let mut ears: Vec<Ear> = (0..ch.div_ceil(2)).map(|_| Ear::default()).collect();
        let mut mono = Vec::new();
        let whole = m.seconds.max(1.0) * SR as f64;
        media::listen(m, &self.stop, |x| {
            for (i, ear) in ears.iter_mut().enumerate() {
                let (a, b) = (i * 2, (i * 2 + 1).min(ch - 1));
                mono.clear();
                mono.extend(x.chunks_exact(ch).map(|c| (c[a] + c[b]) / 2.0));
                ear.push(&mono);
            }
            tell((ears[0].heard() as f64 / whole).min(1.0) as f32);
            Ok(())
        })?;
        let feats: Vec<Feature> = ears.into_iter().filter_map(Ear::finish).collect();
        let mut found: Vec<(f64, f64)> = match &self.program {
            Some(p) => feats.iter().flat_map(|f| search(p, f, 6)).collect(),
            None => vec![],
        };
        if !feats.is_empty() && found.iter().all(|f| f.1 < 14.0) {
            for r in self.inputs()? {
                for f in &feats {
                    self.stop.check()?;
                    found.extend(search(r, f, 6));
                }
            }
        }
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out: Vec<(f64, f64)> = vec![];
        for (lag, s) in found {
            if s >= 6.0 && out.iter().all(|o| (o.0 - lag).abs() > 0.15) {
                out.push((lag, s));
            }
        }
        out.truncate(5);
        Ok(out)
    }

    fn inputs(&self) -> Result<&[Feature]> {
        if self.inputs.get().is_none() {
            let mut v = vec![];
            for c in self.show.cameras.values() {
                let parts: Vec<(Media, i64)> = c.wav.iter().filter_map(|(p, at)| Some((sound_only(p)?, *at))).collect();
                if let Some(f) = hear(&parts, self.fps, &self.stop, &mut Wave::default(), &|_| {})? {
                    v.push(f);
                }
            }
            let _ = self.inputs.set(v);
        }
        Ok(self.inputs.get().unwrap())
    }

    /// 元素材が、本番のどのフレームからどのフレームまでを撮っているか
    pub fn covered(&self, m: &Media, lag: f64) -> (i64, i64) {
        let a = ((-lag * self.fps).ceil() as i64 + 1).max(0);
        let b = (((m.seconds - lag) * self.fps) as i64 - 1).min(self.show.total);
        (a, b)
    }

    /// そのカメラがよく動いている所を、a〜b の中から散らばらせて選ぶ
    fn spots(&self, cam: u32, a: i64, b: i64, wanted: usize) -> Vec<i64> {
        let mut out = vec![];
        for p in &self.show.cameras[&cam].iso {
            let (lo, hi) = (a.max(p.start), b.min(p.end()).min(self.show.total));
            if hi - lo > LOOK + 2 {
                let n = ((wanted as f64 * (hi - lo) as f64 / (b - a).max(1) as f64).round() as usize).max(1);
                out.extend(lively(&self.motion[&cam][lo as usize..hi as usize], LOOK as usize, n).into_iter().map(|k| lo + k as i64));
            }
        }
        out
    }

    /// 本番の k フレーム目から1秒ほどを、元素材の「lag ± reach」秒で探す
    fn look(&self, m: &Media, cam: u32, k: i64, lag: f64, reach: f64) -> Result<Option<Hit>> {
        let Some((p, i)) = self.show.iso_at(cam, k) else { return Ok(None) };
        if i + LOOK > p.media.frames {
            return Ok(None);
        }
        let iso = self.album.pictures(&p.media, i, LOOK, &self.stop)?;
        let (at, fo) = (k as f64 / self.fps, m.moments());
        let first = ((at + lag - reach) * fo).floor() as i64 - 1;
        let need = ((LOOK as f64 / self.fps + 2.0 * reach) * fo).ceil() as i64 + 3;
        let lo = first.max(0);
        let pic = self.album.moments(m, lo, need - (lo - first), &self.stop)?;
        Ok(compare(&iso, at, self.fps, Strip { pic: &pic, first: lo, fps: fo }, lag, reach))
    }

    /// どのカメラか。同じ区間を全カメラのISOと見くらべ、ひとつだけ飛び抜けて一致するものを選ぶ。
    /// 返すのは (一致度, 次点との差, カメラ, 音で当てた位置)
    fn identify(&self, m: &Media, lags: &[(f64, f64)]) -> Result<Option<(f64, f64, u32, f64)>> {
        let cams: Vec<u32> = self.show.cameras.keys().copied().collect();
        let mut best: Option<(f64, f64, u32, f64)> = None;
        for &(lag, _) in lags {
            let (a, b) = self.covered(m, lag);
            if b - a < LOOK + 10 {
                continue;
            }
            let near: Vec<i64> = self.marks.iter().copied().filter(|k| *k >= a && *k + LOOK <= b).collect();
            let common: Vec<i64> = (0..near.len().min(3)).map(|i| near[(2 * i + 1) * near.len() / (2 * near.len().min(3))]).collect();
            // 1回目はどのカメラもよく動く所で、はっきりしなければカメラごとに動く所で見る
            for own in [false, true] {
                if common.is_empty() && !own {
                    continue;
                }
                let jobs: Vec<(u32, i64)> = cams.iter().flat_map(|&c| if own { self.spots(c, a, b, 2) } else { common.clone() }.into_iter().map(move |k| (c, k))).collect();
                let hits = share(&jobs, |&(c, k)| self.look(m, c, k, lag, 0.45).map(|h| (c, h)));
                let mut per: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
                for h in hits {
                    if let (c, Some(h)) = h? {
                        if h.motion > 0.5 {
                            per.entry(c).or_default().push(h.score);
                        }
                    }
                }
                let mut order: Vec<(f64, u32)> = per.iter().map(|(c, s)| (s.iter().sum::<f64>() / s.len() as f64, *c)).collect();
                order.sort_by(|x, y| y.0.total_cmp(&x.0));
                let Some(&(top, cam)) = order.first() else { continue };
                let gap = top - order.get(1).map_or(0.0, |o| o.0);
                if best.is_none_or(|b| top > b.0) {
                    best = Some((top, gap, cam, lag));
                }
                if top > 0.8 && gap > 0.2 {
                    return Ok(best);
                }
            }
        }
        Ok(best)
    }

    /// 音が使えないとき。元素材の全編を小さい絵で読み、ISOの動きの大きい所を探す。
    fn scan(&self, m: &Media, tell: &dyn Fn(f32)) -> Result<Option<(usize, f64, u32, f64)>> {
        const K: usize = 60;
        let fo = m.rate.fps();
        let step = ((fo / 15.0).round() as i64).max(1);
        let all = self.album.skim(m, step, &self.stop, |f| tell(f * 0.8))?;
        let all = halve(&all, PIC.0);
        let w = PIX / 4;
        // 短い素材でも、手本が3つは入る間隔で選ぶ
        let n = (3.0 * self.show.total as f64 / self.fps / m.seconds.max(1.0)).ceil().clamp(6.0, 60.0) as usize;
        let span = (K as f64 * step as f64 / fo * self.fps).ceil() as i64 + 1;
        let jobs: Vec<(u32, i64)> = self
            .show
            .cameras
            .iter()
            .flat_map(|(&c, cam)| {
                let v = &self.motion[&c];
                let spots = cam.iso.iter().flat_map(|p| {
                    let (lo, hi) = (p.start.max(0), p.end().min(self.show.total));
                    let part = ((n as f64 * (hi - lo) as f64 / self.show.total as f64).round() as usize).max(1);
                    if hi - lo > span { lively(&v[lo as usize..hi as usize], span as usize, part).into_iter().map(|k| lo + k as i64).collect::<Vec<_>>() } else { vec![] }
                });
                spots.map(|k| (c, k)).collect::<Vec<_>>()
            })
            .collect();
        let done = AtomicUsize::new(0);
        let votes = share(&jobs, |&(c, k)| -> Result<Option<(u32, f64, f64, f64)>> {
            let Some((p, i)) = self.show.iso_at(c, k) else { return Ok(None) };
            let iso = self.album.pictures(&p.media, i, span, &self.stop)?;
            done.fetch_add(1, Ordering::Relaxed);
            // 元素材を読んだのと同じ間隔で、ISOからも抜き出す
            let want: Vec<u8> = (0..K).filter_map(|j| iso.chunks_exact(PIX).nth((j as f64 * step as f64 / fo * self.fps + 0.5) as usize)).flatten().copied().collect();
            let want = halve(&want, PIC.0);
            if want.len() < K * w {
                return Ok(None);
            }
            self.stop.check()?;
            Ok(seek(&want, &all, w).map(|(j, r, gap)| (c, r, gap, (j as i64 * step) as f64 / fo - k as f64 / self.fps)))
        });
        tell(1.0);
        let votes: Vec<_> = votes.into_iter().collect::<Result<Vec<_>>>()?.into_iter().flatten().filter(|v| v.1 > 0.5).collect();
        let near = 2.5 * step as f64 / fo;
        Ok(votes
            .iter()
            .filter_map(|v| {
                let mut same: Vec<_> = votes.iter().filter(|o| o.0 == v.0 && (o.3 - v.3).abs() < near).collect();
                same.sort_by(|a, b| a.3.total_cmp(&b.3));
                (same.len() >= 2).then(|| (same.len(), same.iter().map(|s| s.1).sum::<f64>() / same.len() as f64, v.0, same[same.len() / 2].3))
            })
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))))
    }

    /// 決めたカメラのISOと何か所も見くらべて、1フレーム単位の位置を集める
    fn measure(&self, m: &Media, cam: u32, lag: f64) -> Result<Vec<Hit>> {
        let (a, b) = self.covered(m, lag);
        let look = |wanted: usize| -> Result<Vec<Hit>> {
            let hits = share(&self.spots(cam, a, b, wanted), |&k| self.look(m, cam, k, lag, 0.3));
            Ok(hits.into_iter().collect::<Result<Vec<_>>>()?.into_iter().flatten().filter(|h| h.motion > 0.5 && h.score > 0.5).collect())
        };
        let some = ((b - a) / 180).clamp(3, 14) as usize;
        let hits = look(some)?;
        let clear: Vec<Hit> = hits.iter().filter(|h| h.clear()).copied().collect();
        if clear.len() >= 3 {
            return Ok(clear);
        }
        // ゆっくり動く絵は、となりのフレームともよく似ている。1か所では決め手にならないので、場所を増やして、そろい方で決める
        let more = ((b - a) / LOOK).clamp(3, 14) as usize;
        let hits = if more > some { look(more)? } else { hits };
        Ok(hits.into_iter().filter(|h| h.score > 0.85 && h.margin() > 0.002).collect())
    }

    /// 1本を合わせる。最後の仕上げは、同じカメラの素材をまとめて settle で行う。
    pub fn place(&self, m: &Media, tell: &dyn Fn(f32)) -> Result<Found> {
        let mut f = Found::new(m.clone());
        let lags = self.listen(m, &|x| tell(x * 0.5))?;
        if let Some(best) = lags.first() {
            f.lag = best.0; // 決められなかったときに、人が探し始める場所
        }
        let got = if lags.is_empty() { None } else { self.identify(m, &lags)? };
        tell(0.65);
        if let Some((_, _, cam, lag)) = got.filter(|g| g.0 > 0.55 && g.1 > 0.1) {
            (f.camera, f.lag) = (Some(cam), lag);
        } else if let Some((_, _, cam, lag)) = self.scan(m, &|x| tell(0.65 + x * 0.2))?.filter(|g| g.1 > 0.6) {
            (f.camera, f.lag, f.how) = (Some(cam), lag, How::Picture);
        }
        let Some(cam) = f.camera else {
            f.note = text!("どのカメラの素材か判別できませんでした。", "The camera couldn't be identified.");
            return Ok(f);
        };
        f.hits = self.measure(m, cam, f.lag)?;
        tell(1.0);
        Ok(f)
    }

    /// 人が決めた位置の近くを測り直して、1フレーム以内かを確かめる
    pub fn check(&self, m: &Media, cam: u32, lag: f64) -> Result<Vec<Hit>> {
        self.measure(m, cam, lag)
    }
}

/// 音だけのファイルを、同じ読み方で読めるようにする
fn sound_only(p: &std::path::Path) -> Option<Media> {
    let mut c = crate::tools::ffprobe();
    c.args(["-select_streams", "a:0", "-show_entries", "stream=channels,duration", "-of", "csv=p=0"]).arg(p);
    let s = String::from_utf8(crate::tools::read_all(c, &Stop::default()).ok()?).ok()?;
    let (ch, sec) = s.trim().split_once(',')?;
    Some(Media {
        path: p.to_path_buf(),
        seconds: sec.trim_end_matches(',').parse().unwrap_or(0.0),
        rate: crate::timecode::Rate { num: 1, den: 1 },
        frames: 0,
        counted: false,
        size: (0, 0),
        tc: None,
        audio: vec![ch.parse().ok()?],
        codec: String::new(),
        uneven: false,
        field: None,
        lead: 0.0,
        zero: 0.0,
        run_up: None,
    })
}

/// 連立方程式を解く（最小二乗の正規方程式）
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        let p = (i..n).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap();
        a.swap(i, p);
        b.swap(i, p);
        if a[i][i].abs() < 1e-12 {
            continue;
        }
        for r in 0..n {
            if r != i {
                let k = a[r][i] / a[i][i];
                for c in i..n {
                    a[r][c] -= k * a[i][c];
                }
                b[r] -= k * b[i];
            }
        }
    }
    (0..n).map(|i| if a[i][i].abs() < 1e-12 { 0.0 } else { b[i] / a[i][i] }).collect()
}

/// 測った所の重み。決め手に欠ける所ほど、軽く見る
fn trust(h: &Hit) -> f64 {
    if h.clear() { 1.0 } else { (h.margin() / 0.02).powi(2).max(0.01) }
}

/// 同じカメラの素材は、クロックのずれが共通。外れた測定を捨てながら、直線を当てはめる。
pub fn settle(group: &mut [&mut Found], fps: f64) {
    let mut group: Vec<&mut &mut Found> = group.iter_mut().filter(|f| f.how != How::Hand).collect();
    let mut hits: Vec<Vec<Hit>> = group.iter().map(|f| f.hits.clone()).collect();
    let rounds = 8 + hits.iter().map(Vec::len).sum::<usize>() / 4;
    for _ in 0..rounds {
        let live: Vec<usize> = (0..group.len()).filter(|&i| !hits[i].is_empty()).collect();
        if live.is_empty() {
            break;
        }
        let span = live.iter().map(|&i| hits[i].iter().map(|h| h.at).fold(f64::MIN, f64::max) - hits[i].iter().map(|h| h.at).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
        let drift = span >= 8.0; // 短すぎるとクロックのずれは分からない
        let n = live.len() + usize::from(drift);
        let (mut a, mut b) = (vec![vec![0f64; n]; n], vec![0f64; n]);
        for (r, &i) in live.iter().enumerate() {
            for h in &hits[i] {
                let w = trust(h);
                a[r][r] += w;
                b[r] += w * h.lag;
                if drift {
                    a[r][n - 1] += w * h.at;
                    a[n - 1][r] += w * h.at;
                    a[n - 1][n - 1] += w * h.at * h.at;
                    b[n - 1] += w * h.at * h.lag;
                }
            }
        }
        let x = solve(a, b);
        let slope = if drift { x[n - 1] } else { 0.0 };
        for (r, &i) in live.iter().enumerate() {
            (group[i].lag, group[i].slope) = (x[r], slope);
        }
        let (off, i, j) = live
            .iter()
            .flat_map(|&i| hits[i].iter().enumerate().map(move |(j, h)| (i, j, *h)))
            .map(|(i, j, h)| {
                let unit = (1.0 / fps).max(0.5 / group[i].media.rate.fps());
                // ゆっくり動く絵は、正しくても1フレームほど前後する
                let room = if h.clear() { 0.85 } else { 1.5 };
                ((h.lag - (group[i].lag + slope * h.at)).abs() / (room * unit), i, j)
            })
            .max_by(|p, q| p.0.total_cmp(&q.0))
            .unwrap();
        if off <= 1.0 || hits[i].len() <= 2 {
            break;
        }
        hits[i].remove(j);
    }
    for (f, h) in group.iter_mut().zip(hits) {
        if f.camera.is_none() {
            continue;
        }
        if h.is_empty() {
            (f.status, f.note, f.worst) = (Status::Undecided, text!("映像が一致する位置が見つかりませんでした。", "No position with matching picture was found."), None);
            continue;
        }
        let worst = h.iter().map(|v| (v.lag - f.lag - f.slope * v.at).abs()).fold(0.0, f64::max) * fps;
        let dropped = f.hits.len() - h.len();
        let sure = if h.iter().filter(|v| v.clear()).count() >= 3 { worst < 1.0 } else { h.len() >= CROWD && worst < 2.0 };
        let good = sure && dropped <= (h.len() / 4).max(1) && f.slope.abs() < 6e-4;
        f.worst = Some(worst);
        f.status = if good { Status::Matched } else { Status::Undecided };
        f.note = if good { Text::default() } else { text!("測定した位置がそろわず、確定できませんでした。", "The measured positions didn't agree.") };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timecode::Rate;

    fn found(hits: Vec<(f64, f64)>) -> Found {
        let media = Media { path: "a.mov".into(), seconds: 600.0, rate: Rate { num: 60000, den: 1001 }, frames: 36000, counted: true, size: (1920, 1080), tc: None, audio: vec![], codec: "h264".into(), uneven: false, field: None, lead: 0.0, zero: 0.0, run_up: None };
        let mut f = Found::new(media);
        f.camera = Some(1);
        f.hits = hits.into_iter().map(|(at, lag)| Hit { at, lag, score: 0.99, second: 0.5, motion: 5.0 }).collect();
        f
    }

    #[test]
    fn クロックのずれを求めて外れた測定を捨てる() {
        let line = |c: f64, r: std::ops::Range<i32>| r.map(|i| i as f64 * 20.0).map(|t| (t, c - 420e-6 * t)).collect::<Vec<_>>();
        let (mut a, mut b) = (found(line(3.0, 0..12)), found(line(-55.0, 15..24)));
        a.hits[4].lag += 0.2; // 1か所だけ間違えた
        settle(&mut [&mut a, &mut b], 59.94);
        assert_eq!((a.status, b.status), (Status::Matched, Status::Matched));
        assert!((a.slope + 420e-6).abs() < 1e-6 && (a.lag - 3.0).abs() < 1e-4 && (b.lag + 55.0).abs() < 1e-3, "{} {} {}", a.slope, a.lag, b.lag);
    }

    #[test]
    fn ばらばらな測定は合ったと言わない() {
        let mut a = found(vec![(0.0, 1.0), (30.0, 1.2), (60.0, 0.7), (90.0, 1.4), (120.0, 0.9)]);
        settle(&mut [&mut a], 59.94);
        assert_eq!(a.status, Status::Undecided);
        let mut b = found(vec![]);
        settle(&mut [&mut b], 59.94);
        assert_eq!(b.status, Status::Undecided);
    }

    /// ゆっくり動く絵の測定。となりのフレームとの差が小さい
    fn slow(lags: &[f64]) -> Found {
        let mut f = found(lags.iter().enumerate().map(|(i, l)| (i as f64 * 7.0, *l)).collect());
        f.hits.iter_mut().for_each(|h| h.second = h.score - 0.006);
        f
    }

    #[test]
    fn ゆっくり動く絵は多くの場所がそろえば決める() {
        let one = 1.0 / 29.97;
        // 14か所のうち4か所が、1フレーム手前を指している
        let mut a = slow(&[2.0, 2.0, 2.0 - one, 2.0, 2.0, 2.0 - one, 2.0, 2.0 - one, 2.0, 2.0, 2.0, 2.0 - one, 2.0, 2.0]);
        settle(&mut [&mut a], 29.97);
        assert_eq!(a.status, Status::Matched);
        assert!((a.time(45.0) - 47.0).abs() < 0.5 * one, "{} {}", a.lag, a.slope);
    }

    #[test]
    fn ゆっくり動く絵が少ないかばらばらなら決めない() {
        let mut few = slow(&[2.0; 7]);
        settle(&mut [&mut few], 29.97);
        assert_eq!(few.status, Status::Undecided);
        // ±0.3秒のどこかを、でたらめに指している
        let mut wild = slow(&[2.21, 1.84, 2.05, 1.72, 2.29, 1.95, 2.13, 1.78, 2.02, 2.26, 1.88, 2.17, 1.74, 2.09]);
        settle(&mut [&mut wild], 29.97);
        assert_eq!(wild.status, Status::Undecided);
    }

    #[test]
    fn 手分けしても順番は変わらない() {
        let v: Vec<u32> = (0..100).collect();
        assert_eq!(share(&v, |x| x * 2), v.iter().map(|x| x * 2).collect::<Vec<_>>());
    }
}
