//! ISO収録も切り替えの記録も無いとき、PGM収録の映像からカットを見つける係。
//!
//! PGMのどのフレームも、同じ時刻のどれかの元素材と同じ絵のはず。それが替わった所がカット。
//! 1. PGMの全編をとても小さい絵にして、絵が急に変わる所で区切る（Air）
//! 2. 区切りごとに何か所かを全部の素材と見くらべ、どの素材かを決める
//! 3. 決めた素材だけを区切りの端から端まで見て、本当に同じ絵かを確かめる
//!
//! 同じと言い切れない所（ディゾルブ、PinP、文字の重なり、素材の無い時間、そっくりな画角）は決めない。そこはPGMの映像のまま残る。
use crate::matching::{Found, share};
use crate::media::{self, Media, PIC, PIX};
use crate::picture::halve;
use crate::show::Show;
use crate::tools::Stop;
use crate::trouble::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// 見くらべる絵の大きさ（32×16）
const N: usize = PIX / 4;
const W: usize = PIC.0 / 2;
/// 絵を分けて見るときの、升目の1辺
const B: usize = 4;
const CELLS: usize = N / (B * B);
/// 区切りがこれより長ければ、手分けできるように分ける（フレーム）
const LONG: i64 = 1200;
/// どの素材でもない
const NONE: u16 = u16::MAX;

/// 音と映像を合わせるときに使う大きさ（64×32）でも持っておく上限。これを超える長い本番では、要る所だけ読み直す
const WHOLE: usize = 256 << 20;

/// PGM収録の全編
pub struct Air {
    pic: Vec<u8>,
    /// もう少し大きい絵（長い本番では持たない）
    whole: Option<Vec<u8>>,
    motion: Vec<f32>,
    /// フレームごと・升目ごとの、前後2フレームの間の変わり方。速く動いている升目は、1フレームの半分ずれただけでも差が出る
    busy: Vec<[u8; CELLS]>,
    /// 絵が急に変わる所で区切った区間
    parts: Vec<(i64, i64)>,
}

fn apart(a: &[u8], b: &[u8]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u32).sum::<u32>() as f32 / N as f32
}

impl Air {
    pub fn watch(show: &Show, stop: &Stop) -> Result<Air> {
        let mut pic = vec![0u8; show.total as usize * N];
        let mut whole = (show.total as usize * PIX <= WHOLE).then(|| vec![0u8; show.total as usize * PIX]);
        for p in &show.program {
            let mut at = p.start as usize * N;
            media::stream(&p.media, 1, stop, |b| {
                if let Some(w) = &mut whole {
                    let from = (at * 4).min(w.len());
                    let n = b.len().min(w.len() - from);
                    w[from..from + n].copy_from_slice(&b[..n]);
                }
                let s = halve(b, PIC.0);
                let n = s.len().min(pic.len() - at.min(pic.len()));
                pic[at..at + n].copy_from_slice(&s[..n]);
                at += n;
            })?;
        }
        Ok(Air { whole, ..Air::new(pic) })
    }

    fn new(pic: Vec<u8>) -> Air {
        let n = (pic.len() / N) as i64;
        let mut motion = vec![0f32; n as usize];
        for k in 1..n as usize {
            motion[k] = apart(&pic[(k - 1) * N..k * N], &pic[k * N..(k + 1) * N]);
        }
        // まわりの動きより飛び抜けて大きく変わり、絵柄も違う所を、区切りにする。照明が明滅しただけなら、絵柄は変わらない。
        // 似た画角どうしのカットを見落としても、端から端まで見くらべるときに気付く
        let mut edges = vec![0i64];
        for k in 1..n {
            let m = motion[k as usize];
            let mut near: Vec<f32> = (k - 8..=k + 8).filter(|q| *q != k && *q > 0 && *q < n).map(|q| motion[q as usize]).collect();
            near.sort_by(f32::total_cmp);
            let usual = near.get(near.len() * 3 / 4).copied().unwrap_or(0.0);
            let whole = |k: i64| &pic[k as usize * N..(k as usize + 1) * N];
            if m > 2.5 && m > usual * 3.0 && alike(whole(k - 1), whole(k)) < 0.9 {
                edges.push(k);
            }
        }
        edges.push(n);
        let mut parts = vec![];
        for w in edges.windows(2) {
            let pieces = ((w[1] - w[0]) as u64).div_ceil(LONG as u64).max(1) as i64;
            parts.extend((0..pieces).map(|i| (w[0] + (w[1] - w[0]) * i / pieces, w[0] + (w[1] - w[0]) * (i + 1) / pieces)).filter(|p| p.1 > p.0));
        }
        // カットの瞬間の大きな変化は「動き」に数えない
        for &k in &edges {
            if k < n {
                motion[k as usize] = 0.0;
            }
        }
        let mut busy = vec![[0u8; CELLS]; n as usize];
        for w in edges.windows(2) {
            for k in w[0]..w[1] {
                let (p, q) = ((k - 2).max(w[0]) as usize, (k + 2).min(w[1] - 1) as usize);
                let sum = cells(&pic[p * N..(p + 1) * N], &pic[q * N..(q + 1) * N], |a, b| a.abs_diff(b) as f32);
                busy[k as usize] = sum.map(|v| v.min(255.0) as u8);
            }
        }
        Air { pic, whole: None, motion, busy, parts }
    }

    fn at(&self, k: i64) -> &[u8] {
        &self.pic[k as usize * N..(k as usize + 1) * N]
    }

    /// PGMの k フレーム目から count フレームの、もう少し大きい絵。持っていなければ None
    pub fn strip(&self, k: i64, count: i64) -> Option<&[u8]> {
        self.whole.as_ref()?.get(k as usize * PIX..(k + count) as usize * PIX)
    }

    /// カットをまたがずに long フレームを見くらべられる所。区切りごとに、いちばん動いている所を選ぶ
    pub fn spots(&self, a: i64, b: i64, long: i64) -> Vec<i64> {
        let mut out = vec![];
        for &(x, y) in &self.parts {
            let (lo, hi) = (x.max(a) + 1, y.min(b) - 1);
            if hi - lo > long {
                let some = (2 * (hi - lo) / long - 1).clamp(1, 8) as usize;
                out.extend(crate::picture::lively(&self.motion[lo as usize..hi as usize], long as usize, some).into_iter().map(|k| lo + k as i64));
            }
        }
        out
    }

    /// その区間の動きの量
    pub fn lively(&self, k: i64, long: i64) -> f32 {
        self.motion[k as usize..(k + long) as usize].iter().sum()
    }

    /// k フレーム目のある、カットの間の区間
    pub fn part_of(&self, k: i64) -> (i64, i64) {
        self.parts[self.parts.partition_point(|p| p.1 <= k).min(self.parts.len() - 1)]
    }

    /// PGMの k フレーム目が、その絵と似ているか。明るさや濃さの違いは気にしない
    pub fn like(&self, k: i64, one: &[u8]) -> bool {
        one.len() == N && k >= 0 && (k as usize) < self.motion.len() && alike(self.at(k), one) > 0.8
    }
}

/// 升目ごとの、差の平均
fn cells(a: &[u8], b: &[u8], f: impl Fn(u8, u8) -> f32) -> [f32; CELLS] {
    let mut sum = [0f32; CELLS];
    for (y, (a, b)) in a.chunks_exact(W).zip(b.chunks_exact(W)).enumerate() {
        for (x, (a, b)) in a.chunks_exact(B).zip(b.chunks_exact(B)).enumerate() {
            sum[y / B * (W / B) + x] += a.iter().zip(b).map(|(a, b)| f(*a, *b)).sum::<f32>();
        }
    }
    sum.map(|v| v / (B * B) as f32)
}

/// 2枚の絵の相関。1で同じ
fn alike(a: &[u8], b: &[u8]) -> f32 {
    let mean = |v: &[u8]| v.iter().map(|x| *x as f32).sum::<f32>() / N as f32;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0f32, 1e-3f32, 1e-3f32);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (*x as f32 - ma, *y as f32 - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa * bb).sqrt()
}

/// その素材の明るさが、PGMではいくつになるか。モニター用の色（LUT）を通してスイッチャーに送っていても、比べられるようにする
#[derive(Clone)]
struct Tone {
    map: [f32; 256],
    /// 同じ絵のときの、ふだんの差。全体と、いちばん違う升目
    all: f32,
    part: f32,
}

/// 見くらべた差。全体の平均と、いちばん違う升目の平均
#[derive(Clone, Copy, Debug)]
struct Gap {
    all: f32,
    part: f32,
}

impl Tone {
    fn plain() -> Tone {
        Tone { map: std::array::from_fn(|i| i as f32), all: 1.5, part: 6.0 }
    }

    /// 同じ絵だと分かっている組（PGMのフレーム, 素材の絵）から求める。文字の重なった所が少し混ざっていてもよい
    fn learn(air: &Air, pairs: &[(i64, &[u8])]) -> Tone {
        if pairs.is_empty() {
            return Tone::plain();
        }
        // 全体の傾きを直線で求め、明るさを16に分けて、直線からのずれ（真ん中の値）を足す
        let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0f64, 0f64, 0f64, 0f64, 0f64);
        let all = || pairs.iter().flat_map(|(k, one)| air.at(*k).iter().zip(*one).map(|(y, x)| (*x as f64, *y as f64)));
        for (x, y) in all() {
            (n, sx, sy, sxx, sxy) = (n + 1.0, sx + x, sy + y, sxx + x * x, sxy + x * y);
        }
        let var = sxx - sx * sx / n;
        let slope = if var / n > 20.0 { ((sxy - sx * sy / n) / var).clamp(0.3, 3.0) } else { 1.0 };
        let off = (sy - slope * sx) / n;
        let line = |x: f64| slope * x + off;
        let mut bins: Vec<Vec<(f64, f64)>> = vec![vec![]; 16];
        for (x, y) in all() {
            bins[x as usize / 16].push((x, y - line(x)));
        }
        let knots: Vec<(f64, f64)> = bins
            .iter_mut()
            .filter(|b| !b.is_empty())
            .map(|b| {
                let (m, mid) = (b.len() as f64, b.len() / 2);
                let x = b.iter().map(|v| v.0).sum::<f64>() / m;
                let extra = b.select_nth_unstable_by(mid, |p, q| p.1.total_cmp(&q.1)).1.1;
                // 数の少ない明るさは、直線に寄せる
                (x, extra * m / (m + 8.0))
            })
            .collect();
        let map = std::array::from_fn(|i| {
            let x = i as f64;
            let j = knots.partition_point(|k| k.0 < x);
            let extra = match (j.checked_sub(1).map(|j| knots[j]), knots.get(j)) {
                (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(1e-6),
                (Some(a), None) => a.1,
                (None, Some(b)) => b.1,
                (None, None) => 0.0,
            };
            (line(x) + extra) as f32
        });
        let mut t = Tone { map, ..Tone::plain() };
        let gaps: Vec<Gap> = pairs.iter().map(|(k, x)| t.gap(air, *k, x)).collect();
        let usual = |mut v: Vec<f32>| {
            v.sort_by(f32::total_cmp);
            v[v.len() / 2]
        };
        t.all = usual(gaps.iter().map(|g| g.all).collect()).max(0.4);
        t.part = usual(gaps.iter().map(|g| g.part).collect()).max(1.5);
        t
    }

    fn gap(&self, air: &Air, k: i64, one: &[u8]) -> Gap {
        let e = cells(air.at(k), one, |p, o| (p as f32 - self.map[o as usize]).abs());
        let part = e.iter().zip(&air.busy[k as usize]).map(|(e, b)| e - *b as f32).fold(0.0, f32::max);
        Gap { all: e.iter().sum::<f32>() / CELLS as f32, part }
    }

    /// 同じ絵と言ってよいか
    fn same(&self, g: Gap) -> bool {
        g.all <= self.all * 2.0 + 1.0 && g.part <= self.part * 2.0 + 6.0
    }

    /// 絵柄は同じで、全体の明るさだけが少し違うか。強い光のあとは、PGMの圧縮で、しばらく光の跡が残る。
    /// 文字やPinPは升目の差に出るので、そちらの上限はゆるめない
    fn glow(&self, g: Gap) -> bool {
        self.same(Gap { all: g.all / 1.5, ..g })
    }
}

/// カットの1区間。素材が決められない所は path が None
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    pub start: i64,
    pub end: i64,
    pub path: Option<PathBuf>,
}

/// 小さくした絵の控え。素材をずらしたり足したりしても、前に読んだ所は読み直さない
#[derive(Default)]
pub struct Shelf(Mutex<(HashMap<(PathBuf, Option<media::Stamp>, i64, i64), Arc<Vec<u8>>>, usize)>, Mutex<HashMap<(PathBuf, Option<media::Stamp>), Arc<Option<Keys>>>>);

/// 素材1本の、キーフレームだけを抜き出した物
pub struct Keys {
    pub at: Vec<i64>,
    pic: Vec<u8>,
}

impl Keys {
    pub fn pic(&self, i: usize) -> &[u8] {
        &self.pic[i * N..(i + 1) * N]
    }
}

impl Shelf {
    /// 素材のキーフレーム。1本につき1回だけ読む
    pub fn keys(&self, m: &Media, stop: &Stop) -> Result<Arc<Option<Keys>>> {
        if let Some(k) = self.1.lock().unwrap().get(&(m.path.clone(), m.stamp)) {
            return Ok(k.clone());
        }
        let k = Arc::new(media::keys(m, stop)?.map(|(at, pic)| Keys { at, pic: halve(&pic, PIC.0) }));
        self.1.lock().unwrap().insert((m.path.clone(), m.stamp), k.clone());
        Ok(k)
    }

    fn read(&self, m: &Media, first: i64, count: i64, stop: &Stop) -> Result<Arc<Vec<u8>>> {
        let key = (m.path.clone(), m.stamp, first, count);
        if let Some(p) = self.0.lock().unwrap().0.get(&key) {
            return Ok(p.clone());
        }
        let p = Arc::new(halve(&media::run_of(m, first, count, stop)?, PIC.0));
        let mut s = self.0.lock().unwrap();
        if s.1 > 128 << 20 {
            *s = Default::default();
        }
        s.1 += p.len();
        s.0.insert(key, p.clone());
        Ok(p)
    }
}

struct Finder<'a> {
    air: &'a Air,
    fps: f64,
    files: &'a [Found],
    tones: Vec<Tone>,
    shelf: &'a Shelf,
    /// 素材ごとの、キーフレームと、それが出るはずのPGMのフレーム
    keys: Vec<(Arc<Option<Keys>>, Vec<i64>)>,
    stop: &'a Stop,
}

impl Finder<'_> {
    /// PGMの k フレーム目に映っているはずの、素材のフレーム
    fn frame(&self, f: usize, k: i64) -> i64 {
        let x = &self.files[f];
        (x.time(k as f64 / self.fps) * x.media.rate.fps() + 1e-6).floor() as i64
    }
    fn covers(&self, f: usize, k: i64) -> bool {
        (0..self.files[f].media.frames).contains(&self.frame(f, k))
    }

    /// a〜b の全フレームを、素材 f と見くらべる。素材の無いフレームは None
    fn compare(&self, f: usize, a: i64, b: i64) -> Result<Vec<Option<Gap>>> {
        let m = &self.files[f].media;
        let (lo, hi) = ((self.frame(f, a) - 1).max(0), (self.frame(f, b - 1) + 2).min(m.frames));
        let pic = if hi > lo { self.shelf.read(m, lo, hi - lo, self.stop)? } else { Arc::default() };
        Ok((a..b)
            .map(|k| {
                let j = self.frame(f, k);
                if !(0..m.frames).contains(&j) {
                    return None;
                }
                // 位置は1フレーム以内で合っている。動きの速い所で損をしないように、前後の1フレームも見る
                [j, j - 1, j + 1]
                    .into_iter()
                    .filter_map(|j| pic.get(((j - lo).max(0) as usize) * N..).filter(|p| j >= lo && p.len() >= N).map(|p| self.tones[f].gap(self.air, k, &p[..N])))
                    .min_by(|x, y| x.all.total_cmp(&y.all))
            })
            .collect())
    }

    /// 2つの素材の中身が、k のあたりで同じか（2枚のカードへの同時記録など）
    fn twins(&self, f: usize, g: usize, k: i64) -> Result<bool> {
        let read = |f: usize| self.shelf.read(&self.files[f].media, (self.frame(f, k) - 1).max(0), 3, self.stop);
        let (x, y) = (read(f)?, read(g)?);
        Ok(x.chunks_exact(N).any(|x| y.chunks_exact(N).any(|y| apart(x, y) < 0.5)))
    }

    /// 区切り a〜b の中の何か所かを、素材 f と見くらべる。キーフレームがあればそこで、無ければ頭出しして読む
    fn sample(&self, f: usize, a: i64, b: i64) -> Result<Vec<(i64, Gap)>> {
        let (keys, at) = &self.keys[f];
        if let Some(keys) = &**keys {
            let (i, j) = (at.partition_point(|k| *k < a), at.partition_point(|k| *k < b));
            if j > i {
                return Ok((i..j).map(|i| (at[i], self.tones[f].gap(self.air, at[i], keys.pic(i)))).collect());
            }
        }
        let n = b - a;
        let spots = if n < 40 { vec![a + n / 2] } else { vec![a + n / 4, a + n * 3 / 4] };
        let mut out = vec![];
        for k in spots.into_iter().filter(|&k| self.covers(f, k)) {
            out.extend(self.compare(f, k, k + 1)?[0].map(|g| (k, g)));
        }
        Ok(out)
    }

    /// 見くらべた所の間も同じ素材と言えるか。間が短く、端ではPGMの絵がほとんど変わっていなければ、読まずに済ませる
    fn sure(&self, f: usize, a: i64, b: i64, seen: &[i64]) -> Result<bool> {
        let long = (self.fps * 1.2) as i64;
        let all = |a: i64, b: i64| -> Result<bool> { Ok(self.compare(f, a, b)?.iter().all(|g| g.is_some_and(|g| self.tones[f].same(g)))) };
        if self.keys[f].0.is_none() || seen.windows(2).any(|w| w[1] - w[0] > long) || seen[0] - a > long || b - seen[seen.len() - 1] > long {
            return all(a, b);
        }
        let still = |k: i64, to: i64| apart(self.air.at(k), self.air.at(to)) < 1.0;
        let (first, last) = (seen[0], seen[seen.len() - 1]);
        Ok(self.covers(f, a) && self.covers(f, b - 1) && ((a..first).all(|k| still(k, first)) || all(a, first)?) && ((last + 1..b).all(|k| still(k, last)) || all(last + 1, b)?))
    }

    /// 区切り1つを調べて、フレームごとの素材を返す
    fn part(&self, a: i64, b: i64) -> Result<Vec<u16>> {
        let n = (b - a) as usize;
        // (素材, 見くらべた所, 同じだった割合, 差の平均)
        let mut some: Vec<(usize, Vec<i64>, bool, f32)> = vec![];
        for f in (0..self.files.len()).filter(|&f| self.covers(f, a) || self.covers(f, b - 1) || (self.frame(f, a) < 0 && self.frame(f, b) > 0)) {
            let seen = self.sample(f, a, b)?;
            let good: Vec<f32> = seen.iter().filter(|(_, g)| self.tones[f].same(*g)).map(|(_, g)| g.all).collect();
            if !good.is_empty() {
                some.push((f, seen.iter().map(|s| s.0).collect(), good.len() == seen.len(), good.iter().sum::<f32>() / good.len() as f32));
            }
        }
        some.sort_by(|x, y| (!x.2, x.3).partial_cmp(&(!y.2, y.3)).unwrap());
        // そっくりな画角が2つあるとき。差がはっきりしているか、中身が同じなら、近いほうに決める。そうでなければ決めない
        if some.len() > 1 && some[0].2 && some[1].2 {
            if some[0].3 >= some[1].3 * 0.6 && !self.twins(some[0].0, some[1].0, some[0].1[0])? {
                return Ok(vec![NONE; n]);
            }
            some.truncate(1);
        }
        match some.as_slice() {
            [] => return Ok(vec![NONE; n]),
            [(f, seen, true, _)] if self.sure(*f, a, b, seen)? => return Ok(vec![*f as u16; n]),
            _ => {}
        }
        // 途中で変わっている。見えた素材だけを端から端まで見くらべ、フレームごとにいちばん近いものを選ぶ
        let all: Vec<(usize, Vec<Option<Gap>>)> = some.into_iter().map(|(f, ..)| Ok((f, self.compare(f, a, b)?))).collect::<Result<_>>()?;
        let mut who: Vec<u16> = (0..n).map(|i| all.iter().filter_map(|(f, g)| g[i].filter(|g| self.tones[*f].same(*g)).map(|g| (g.all, *f as u16))).min_by(|x, y| x.0.total_cmp(&y.0)).map_or(NONE, |x| x.1)).collect();
        mend(&mut who, |i, f| all.iter().any(|(g, gaps)| *g == f as usize && gaps[i].is_some_and(|x| self.tones[*g].glow(x))));
        Ok(who)
    }

    /// ゆっくり混ざり始める所は、混ざり始めのフレームが「同じ」に見える。はっきり同じになる所まで、境目を下げる
    fn soften(&self, who: &mut [u16]) -> Result<()> {
        const NEAR: i64 = 45;
        let runs = runs(who);
        let total = who.len() as i64;
        let mut jobs = vec![];
        for (i, &(a, b, f)) in runs.iter().enumerate() {
            if f != NONE || b - a < 3 {
                continue;
            }
            // 絵が急に変わった所なら、そこがはっきりした境目
            let sharp = |k: i64| self.air.parts.iter().any(|p| (p.0 - k).abs() <= 1 && p.0 > 0 && self.air.motion[p.0 as usize] == 0.0);
            if i > 0 && !sharp(a) {
                jobs.push((runs[i - 1].2 as usize, (a - NEAR).max(runs[i - 1].0), a, false, b - a));
            }
            if i + 1 < runs.len() && !sharp(b) {
                jobs.push((runs[i + 1].2 as usize, b, (b + NEAR).min(runs[i + 1].1).min(total), true, b - a));
            }
        }
        let all = share(&jobs, |&(f, a, b, ..)| self.compare(f, a, b));
        for ((_, a, b, after, len), gaps) in jobs.iter().zip(all) {
            // 境目から遠い側の半分を、ふだんの差とみなす
            let mut v: Vec<f32> = gaps?.into_iter().map(|g| g.map_or(f32::MAX, |g| g.all)).collect();
            if *after {
                v.reverse();
            }
            let mut far = v[..v.len().div_ceil(2)].to_vec();
            far.sort_by(f32::total_cmp);
            let usual = far[far.len() / 2] * 1.25 + 0.15;
            let seen = v.iter().rev().take_while(|x| **x > usual).count() as i64;
            // 混ざり始めの数フレームは、差が小さすぎて測れない。長い転換ほど余分に下げる
            let cut = (seen + 2 + (len / 8).min(8)).min(v.len() as i64);
            let (x, y) = if *after { (*a, a + cut) } else { (b - cut, *b) };
            who[x as usize..y as usize].fill(NONE);
        }
        Ok(())
    }
}

/// 素材の j フレーム目が、初めて映るPGMのフレーム
pub fn first_seen(f: &Found, j: i64, fps: f64) -> i64 {
    let k = ((j as f64 / f.media.rate.fps() - f.lag) / (1.0 + f.slope) * fps).ceil() as i64;
    // 計算の端数で1つずれていないか
    [k - 1, k, k + 1].into_iter().find(|k| (f.time(*k as f64 / fps) * f.media.rate.fps() + 1e-6).floor() as i64 == j).unwrap_or(k)
}

/// 同じ値が続く所を (始まり, 終わり, 値) にまとめる
fn runs(who: &[u16]) -> Vec<(i64, i64, u16)> {
    let mut out: Vec<(i64, i64, u16)> = vec![];
    for (k, &f) in who.iter().enumerate() {
        match out.last_mut() {
            Some(l) if l.2 == f => l.1 += 1,
            _ => out.push((k as i64, k as i64 + 1, f)),
        }
    }
    out
}

/// 同じ素材にはさまれた短い「決められない」のうち、`glow` が全フレームで成り立つ所をつなぐ
fn mend(who: &mut [u16], glow: impl Fn(usize, u16) -> bool) {
    const FLASH: i64 = 20;
    for w in runs(who).windows(3) {
        let (a, b, f) = w[1];
        if f == NONE && w[0].2 == w[2].2 && b - a <= FLASH && (a..b).all(|k| glow(k as usize, w[0].2)) {
            who[a as usize..b as usize].fill(w[0].2);
        }
    }
}

/// 数フレームだけの乱れを片付ける。短い「決められない」は前後につなぎ、短すぎる素材は残さない
fn tidy(who: &mut [u16]) {
    const BLIP: i64 = 3;
    let all = runs(who);
    for (i, &(a, b, f)) in all.iter().enumerate() {
        if b - a >= BLIP {
            continue;
        }
        let (prev, next) = (i.checked_sub(1).map(|j| all[j]), all.get(i + 1));
        let to = match (prev, next) {
            (Some(p), Some(n)) if f == NONE => if p.2 == n.2 || n.2 == NONE { p.2 } else { n.2 },
            // 前後が「決められない」なら、混ざっている途中でたまたま似ただけ
            (Some(p), Some(n)) if p.2 == NONE || n.2 == NONE => NONE,
            (None, Some(n)) if f == NONE => n.2,
            (Some(p), None) if f == NONE => p.2,
            _ => continue,
        };
        who[a as usize..b as usize].fill(to);
    }
}

/// 何を手がかりに見つけたカットか。素材の位置が変わったら、見つけ直す
pub fn key(files: &[Found]) -> String {
    let mut v: Vec<String> = files.iter().map(|f| format!("{}|{:?}|{:.4}|{:.7}", f.media.path.display(), f.media.stamp, f.lag, f.slope)).collect();
    v.sort();
    v.join("\n")
}

/// カットを見つける。`tell` には、進み具合と、頭からそこまでに見つけた物が届く。false を返すと途中でやめる。
pub fn find(show: &Show, air: &Air, files: &[Found], shelf: &Shelf, stop: &Stop, tell: &mut dyn FnMut(f32, Vec<Take>) -> bool) -> Result<Option<Vec<Take>>> {
    let fps = show.fps();
    let keys = files
        .iter()
        .map(|f| {
            let k = shelf.keys(&f.media, stop)?;
            let at = k.as_ref().as_ref().map_or(vec![], |k| k.at.iter().map(|&j| first_seen(f, j, fps)).collect());
            Ok((k, at))
        })
        .collect::<Result<_>>()?;
    let mut me = Finder { air, fps, files, tones: vec![Tone::plain(); files.len()], shelf, keys, stop };
    let ids: Vec<usize> = (0..files.len()).collect();
    let tones = share(&ids, |&f| -> Result<Tone> {
        let m = &files[f].media;
        // 絵柄がほとんど同じ所を、手本にする。位置を測った所は、同じ絵だと分かっている
        if let (Some(keys), at) = (me.keys[f].0.as_ref(), &me.keys[f].1) {
            let near: Vec<usize> = (0..at.len()).filter(|&i| (0..show.total).contains(&at[i]) && alike(air.at(at[i]), keys.pic(i)) > 0.97).collect();
            if near.len() >= 6 {
                let step = near.len().div_ceil(60);
                return Ok(Tone::learn(air, &near.into_iter().step_by(step).map(|i| (at[i], keys.pic(i))).collect::<Vec<_>>()));
            }
        }
        let mut spots: Vec<(i64, bool)> = files[f].hits.iter().map(|h| ((h.at * fps) as i64 + 30, true)).collect();
        spots.extend(air.parts.iter().step_by(air.parts.len().div_ceil(24)).map(|p| ((p.0 + p.1) / 2, false)));
        let mut got = vec![];
        for (k, sure) in spots.into_iter().filter(|&(k, _)| k < show.total && me.covers(f, k)) {
            let j = me.frame(f, k);
            let first = (j - 1).max(0);
            let p = shelf.read(m, first, 3, stop)?;
            let at = (j - first) as usize;
            if p.len() >= (at + 1) * N && (sure || alike(air.at(k), &p[at * N..(at + 1) * N]) > 0.97) {
                got.push((k, p, at));
            }
        }
        Ok(Tone::learn(air, &got.iter().map(|(k, p, at)| (*k, &p[at * N..(at + 1) * N])).collect::<Vec<_>>()))
    });
    me.tones = tones.into_iter().collect::<Result<_>>()?;

    let takes = |who: &[u16]| runs(who).into_iter().map(|(start, end, f)| Take { start, end, path: (f != NONE).then(|| files[f as usize].media.path.clone()) }).collect::<Vec<_>>();
    let mut who: Vec<u16> = Vec::with_capacity(show.total as usize);
    for some in air.parts.chunks(12) {
        for got in share(some, |&(a, b)| me.part(a, b)) {
            who.extend(got?);
        }
        if !tell(who.len() as f32 / show.total as f32, takes(&who)) {
            return Ok(None);
        }
    }
    tidy(&mut who);
    me.soften(&mut who)?;
    tidy(&mut who);
    Ok(Some(takes(&who)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 絵柄の違う場面。明るさを light 倍にする
    fn scene(kind: u8, t: usize, light: f32) -> Vec<u8> {
        (0..N)
            .map(|i| {
                let (x, y) = ((i % W) as f32, (i / W) as f32);
                let v = match kind {
                    0 => 40.0 + 5.0 * x,
                    1 => 200.0 - 10.0 * y,
                    _ => 60.0 + 100.0 * f32::from(u8::from((x as i32 - 8 - (t / 6) as i32 % 12).abs() < 4)),
                };
                (v * light) as u8
            })
            .collect()
    }

    #[test]
    fn カットで区切り_照明の明滅では区切らない() {
        let mut pic = vec![];
        for t in 0..60 {
            pic.extend(scene(0, t, if t == 30 { 1.4 } else { 1.0 }));
        }
        for t in 60..100 {
            pic.extend(scene(1, t, 1.0));
        }
        let air = Air::new(pic);
        assert_eq!(air.parts, [(0, 60), (60, 100)]);
        assert_eq!(air.part_of(59), (0, 60));
        assert_eq!(air.part_of(60), (60, 100));
        assert_eq!(air.motion[60], 0.0);
    }

    #[test]
    fn 色の違うカメラでも同じ絵と分かり_文字や暗転は見逃さない() {
        // 元素材は、眠い色（ログ）で録ってある
        let log = |v: &[u8]| v.iter().map(|x| (60.0 + *x as f32 * 0.5) as u8).collect::<Vec<u8>>();
        let mut pic: Vec<u8> = (0..40).flat_map(|t| scene(2, t, 1.0)).collect();
        // 30フレーム目に文字を重ね、35フレーム目は暗くする
        for i in 0..N {
            if i / W >= 12 && i % W < 16 {
                pic[30 * N + i] = 235;
            }
            pic[35 * N + i] = (pic[35 * N + i] as f32 * 0.6) as u8;
        }
        let air = Air::new(pic);
        let own: Vec<Vec<u8>> = (0..40).map(|t| log(&scene(2, t, 1.0))).collect();
        let tone = Tone::learn(&air, &(0..28).map(|t| (t as i64, own[t].as_slice())).collect::<Vec<_>>());
        let same = |k: usize, one: &[u8]| tone.same(tone.gap(&air, k as i64, one));
        assert!((0..28).all(|k| same(k, &own[k])));
        assert!(!same(30, &own[30]) && !same(35, &own[35]));
        assert!(!same(10, &log(&scene(0, 10, 1.0))));
    }

    #[test]
    fn 光の跡はつなぎ_文字や長い所はつながない() {
        let tone = Tone::plain();
        // 実際に出た値：光の跡は全体が上限を少し超えるだけ。文字は升目の差が大きい
        let (flash, title) = (Gap { all: 4.3, part: 1.5 }, Gap { all: 4.3, part: 30.0 });
        assert!(!tone.same(flash) && tone.glow(flash) && !tone.glow(title));
        let v = [vec![1; 10], vec![NONE; 9], vec![1; 10], vec![NONE; 9], vec![2; 10], vec![NONE; 30], vec![2; 10]].concat();
        let mut all = v.clone();
        mend(&mut all, |_, _| true);
        assert_eq!(runs(&all), [(0, 29, 1), (29, 38, NONE), (38, 48, 2), (48, 78, NONE), (78, 88, 2)]);
        let mut none = v.clone();
        mend(&mut none, |k, _| k != 15);
        assert_eq!(none, v);
    }

    #[test]
    fn 数フレームの乱れはならす() {
        let mut v = [vec![1; 10], vec![NONE; 2], vec![1; 10], vec![NONE; 1], vec![2; 10], vec![NONE; 10], vec![2; 2], vec![NONE; 10]].concat();
        tidy(&mut v);
        assert_eq!(runs(&v), [(0, 22, 1), (22, 33, 2), (33, 55, NONE)]);
    }
}
