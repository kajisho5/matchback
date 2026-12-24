//! 絵で、1フレーム単位の位置を決める係。
//!
//! ISOの動画と元素材は、同じカメラの同じ絵。だから小さい白黒にして、1秒ほどの動きをまるごと比べれば、
//! 正しい位置だけがぴったり重なる。色味の違い（モニター用の色など）は、動きの比較なので影響しにくい。
use crate::media::PIX;
use serde::{Deserialize, Serialize};

/// 1か所を測った結果
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    /// 本番の時刻（秒）
    pub at: f64,
    /// 元素材の時刻 − 本番の時刻（秒）。同じ点数が続く範囲の真ん中
    pub lag: f64,
    /// 一致度（1で完全に一致）
    pub score: f64,
    /// 1フレーム以上離れた所での、次に良い一致度
    pub second: f64,
    /// 動きの量（白黒256段階で）
    pub motion: f64,
}

impl Hit {
    /// となりのフレームとの差がはっきりしていて、1か所だけでも当てになるか
    pub fn clear(&self) -> bool {
        self.margin() > 0.02
    }
    /// 次に良い所との差
    pub fn margin(&self) -> f64 {
        self.score - self.second
    }
}

/// 比べる相手。`first` は絵の1枚目が何フレーム目か、`fps` は1秒のフレーム数。
pub struct Strip<'a> {
    pub pic: &'a [u8],
    pub first: i64,
    pub fps: f64,
}

fn dot(a: &[f32], b: &[u8]) -> f32 {
    let mut sum = [0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for i in 0..16 {
            sum[i] += x[i] * y[i] as f32;
        }
    }
    sum.iter().sum()
}

/// 時間の平均を引いて「動き」だけにする。(絵, 動きの合計)
fn moving(pic: &[u8], w: usize) -> (Vec<f32>, f64) {
    let k = pic.len() / w;
    let mut mean = vec![0f32; w];
    for p in pic.chunks_exact(w) {
        for (m, v) in mean.iter_mut().zip(p) {
            *m += *v as f32;
        }
    }
    let x: Vec<f32> = pic.chunks_exact(w).flat_map(|p| p.iter().zip(&mean).map(|(v, m)| *v as f32 - m / k as f32)).collect();
    let e = x.iter().map(|v| (*v as f64) * (*v as f64)).sum();
    (x, e)
}

/// 本番の at 秒から始まるISOの絵を、元素材の「at + center ± reach」秒で探す。
pub fn compare(iso: &[u8], at: f64, show_fps: f64, o: Strip, center: f64, reach: f64) -> Option<Hit> {
    let k = iso.len() / PIX;
    let m = o.pic.len() / PIX;
    if k < 12 || m < 12 {
        return None;
    }
    let (i0, ei) = moving(iso, PIX);
    let motion = (ei / i0.len() as f64).sqrt();
    let c: Vec<f32> = (0..k).flat_map(|i| (0..m).map(move |j| (i, j))).map(|(i, j)| dot(&i0[i * PIX..][..PIX], &o.pic[j * PIX..][..PIX])).collect();
    let power: Vec<f64> = o.pic.chunks_exact(PIX).map(|p| p.iter().map(|v| (*v as f64) * (*v as f64)).sum()).collect();
    // 本番のフレームの1/4刻みで試す（29.97pや23.98pの位相も分かる）
    let step = 1.0 / (4.0 * show_fps);
    let (lo, hi) = (((center - reach) / step).floor() as i64, ((center + reach) / step).ceil() as i64);
    let mut best = vec![-1f64; (hi - lo + 1) as usize];
    let mut last: Option<(Vec<usize>, f64)> = None;
    for (n, b) in best.iter_mut().enumerate() {
        let g = (lo + n as i64) as f64 * step;
        let ix: Option<Vec<usize>> = (0..k)
            .map(|i| {
                let j = ((at + i as f64 / show_fps + g) * o.fps + 1e-6).floor() as i64 - o.first;
                (j >= 0 && j < m as i64).then_some(j as usize)
            })
            .collect();
        let Some(ix) = ix else { continue };
        if last.as_ref().is_none_or(|(p, _)| *p != ix) {
            let num: f64 = ix.iter().enumerate().map(|(i, &j)| c[i * m + j] as f64).sum();
            let mut sum = vec![0u32; PIX];
            for &j in &ix {
                for (s, v) in sum.iter_mut().zip(&o.pic[j * PIX..][..PIX]) {
                    *s += *v as u32;
                }
            }
            let eo = ix.iter().map(|&j| power[j]).sum::<f64>() - sum.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / k as f64;
            last = Some((ix, num / (eo.max(1e-6) * ei.max(1e-6)).sqrt()));
        }
        *b = last.as_ref().unwrap().1;
    }
    let i = (0..best.len()).max_by(|&a, &b| best[a].total_cmp(&best[b]).then(b.cmp(&a)))?;
    if best[i] <= -1.0 {
        return None;
    }
    let (mut a, mut b) = (i, i);
    while a > 0 && best[a - 1] >= best[i] - 1e-6 {
        a -= 1;
    }
    while b + 1 < best.len() && best[b + 1] >= best[i] - 1e-6 {
        b += 1;
    }
    let second = best.iter().enumerate().filter(|(n, _)| *n + 4 < a || *n > b + 4).map(|(_, v)| *v).fold(-1.0, f64::max);
    let edge = a <= 1 || b + 2 >= best.len();
    let lag = |n: usize| (lo + n as i64) as f64 * step;
    Some(Hit { at, lag: (lag(a) + lag(b)) / 2.0 + step / 2.0, score: if edge { 0.0 } else { best[i] }, second, motion })
}

/// 動きの大きい区間を、散らばらせて選ぶ。返すのは motion の中の位置。
pub fn lively(motion: &[f32], count: usize, wanted: usize) -> Vec<usize> {
    if motion.len() <= count || wanted == 0 {
        return vec![];
    }
    let n = motion.len() - count;
    let mut c = vec![0f64; motion.len() + 1];
    for (i, v) in motion.iter().enumerate() {
        c[i + 1] = c[i] + *v as f64;
    }
    let s = |i: usize| c[i + count] - c[i];
    (0..wanted)
        .filter_map(|q| {
            let (a, b) = (q * (n + 1) / wanted, (q + 1) * (n + 1) / wanted);
            (a..b).max_by(|&x, &y| s(x).total_cmp(&s(y)).then(y.cmp(&x)))
        })
        .collect()
}

/// 縦横を半分にする（全編を探すときの下ごしらえ）
pub fn halve(pic: &[u8], w: usize) -> Vec<u8> {
    let h = PIX / w;
    let mut out = Vec::with_capacity(pic.len() / 4);
    for p in pic.chunks_exact(PIX) {
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let i = y * 2 * w + x * 2;
                out.push(((p[i] as u16 + p[i + 1] as u16 + p[i + w] as u16 + p[i + w + 1] as u16 + 2) / 4) as u8);
            }
        }
    }
    out
}

/// 短い手本 want が、長い all のどこにいちばん似ているかを探す。(何枚目, 一致度, 次点との差)
pub fn seek(want: &[u8], all: &[u8], w: usize) -> Option<(usize, f64, f64)> {
    let (k, n) = (want.len() / w, all.len() / w);
    if k < 8 || n < k {
        return None;
    }
    let (i0, ei) = moving(want, w);
    if (ei / i0.len() as f64).sqrt() < 0.5 {
        return None; // 動きの無い所は手本にならない
    }
    let power: Vec<f64> = all.chunks_exact(w).map(|p| p.iter().map(|v| (*v as f64) * (*v as f64)).sum()).collect();
    let mut sum = vec![0i64; w];
    let mut e = 0f64;
    for i in 0..k {
        e += power[i];
        for (s, v) in sum.iter_mut().zip(&all[i * w..][..w]) {
            *s += *v as i64;
        }
    }
    let r: Vec<f64> = (0..=n - k)
        .map(|j| {
            let num: f64 = (0..k).map(|i| dot(&i0[i * w..][..w], &all[(j + i) * w..][..w]) as f64).sum();
            let eo = e - sum.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / k as f64;
            if j + k < n {
                e += power[j + k] - power[j];
                for ((s, a), b) in sum.iter_mut().zip(&all[(j + k) * w..][..w]).zip(&all[j * w..][..w]) {
                    *s += *a as i64 - *b as i64;
                }
            }
            num / (eo.max(1.0) * ei).sqrt()
        })
        .collect();
    let i = (0..r.len()).max_by(|&a, &b| r[a].total_cmp(&r[b]))?;
    let far = r.iter().enumerate().filter(|(j, _)| j.abs_diff(i) > 3).map(|(_, v)| *v).fold(-1.0, f64::max);
    Some((i, r[i], r[i] - far))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 白い四角が動き回る絵
    fn film(n: usize, phase: f64) -> Vec<u8> {
        let mut v = vec![40u8; n * PIX];
        for i in 0..n {
            let t = i as f64 + phase;
            let (x, y) = (28.0 + 20.0 * (t * 0.11).sin() + 6.0 * (t * 0.37).cos(), 14.0 + 9.0 * (t * 0.07).cos());
            for dy in 0..6 {
                for dx in 0..8 {
                    v[i * PIX + (y as usize + dy) * 64 + x as usize + dx] = 220;
                }
            }
        }
        v
    }

    #[test]
    fn 一フレームの位置まで当てる() {
        let o = film(400, 0.0);
        let iso = &o[150 * PIX..210 * PIX];
        let h = compare(iso, 2.0, 60.0, Strip { pic: &o[100 * PIX..260 * PIX], first: 100, fps: 60.0 }, 0.6, 0.4).unwrap();
        // 本番の2.0秒 = 元素材の150フレーム目 = 2.5秒
        assert!((h.lag - 0.5).abs() < 0.5 / 60.0 + 1e-9, "{h:?}");
        assert!(h.score > 0.999 && h.score - h.second > 0.02, "{h:?}");
    }

    #[test]
    fn 違う動きには低い点を付ける() {
        let (a, b) = (film(200, 0.0), film(200, 5000.0));
        let h = compare(&a[60 * PIX..120 * PIX], 1.0, 60.0, Strip { pic: &b, first: 0, fps: 60.0 }, 0.0, 0.4).unwrap();
        assert!(h.score < 0.8, "{h:?}");
    }

    #[test]
    fn 全編の中から探す() {
        let o = halve(&film(600, 0.0), 64);
        let (i, r, gap) = seek(&o[333 * 512..393 * 512], &o, 512).unwrap();
        assert_eq!(i, 333);
        assert!(r > 0.999 && gap > 0.0);
    }

    #[test]
    fn 動きの大きい所を選ぶ() {
        let mut m = vec![1f32; 1000];
        m[300..330].fill(9.0);
        m[800..830].fill(5.0);
        let s = lively(&m, 30, 2);
        assert_eq!(s, [300, 800]);
        assert!(lively(&m[..20], 30, 2).is_empty());
    }
}
