//! 音で、だいたいの位置を当てる係。
//!
//! 音の大きさの波ではなく「帯域ごとの立ち上がり」を比べる。PA音源とエアーのように音色や響きが違っても、
//! 音が鳴り始めるタイミングは共通だから。距離による遅れ（10mで約1.8フレーム）は残るので、仕上げは絵で行う。
use crate::media::SR;
use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// 10ミリ秒ごとに1つ
pub const HOP: usize = 80;
const WIN: usize = 256;
const BANDS: usize = 24;

/// 帯域ごとの立ち上がり。[帯域][時刻]
pub struct Feature {
    band: Vec<Vec<f32>>,
    pub len: usize,
}

/// 音を少しずつ受け取って Feature を作る。長い収録でも、音そのものはためない。
pub struct Ear {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    edges: Vec<(usize, usize)>,
    rest: Vec<f32>,
    band: Vec<Vec<f32>>,
    power: f64,
    heard: usize,
}

impl Default for Ear {
    fn default() -> Ear {
        let window = (0..WIN).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (WIN - 1) as f32).cos()).collect();
        let (lo, hi) = (100f64, SR as f64 / 2.0 * 0.95);
        let e: Vec<f64> = (0..=BANDS).map(|i| lo * (hi / lo).powf(i as f64 / BANDS as f64) / (SR as f64 / WIN as f64)).collect();
        let edges = (0..BANDS).map(|b| (e[b] as usize, (e[b] as usize + 1).max(e[b + 1].ceil() as usize))).collect();
        Ear { fft: RealFftPlanner::new().plan_fft_forward(WIN), window, edges, rest: vec![], band: vec![vec![]; BANDS], power: 0.0, heard: 0 }
    }
}

impl Ear {
    pub fn push(&mut self, x: &[f32]) {
        self.heard += x.len();
        self.power += x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>();
        self.rest.extend_from_slice(x);
        let mut buf = vec![0f32; WIN];
        let mut out = self.fft.make_output_vec();
        let mut scratch = self.fft.make_scratch_vec();
        let mut at = 0;
        while at + WIN <= self.rest.len() {
            for i in 0..WIN {
                buf[i] = self.rest[at + i] * self.window[i];
            }
            self.fft.process_with_scratch(&mut buf, &mut out, &mut scratch).unwrap();
            for (b, &(lo, hi)) in self.edges.iter().enumerate() {
                self.band[b].push(out[lo..hi.min(out.len())].iter().map(|c| c.norm_sqr()).sum());
            }
            at += HOP;
        }
        self.rest.drain(..at);
    }

    /// 音の無い時間をはさんで、次の音が at サンプル目から始まるようにする
    pub fn silence_until(&mut self, at: usize) {
        const Z: [f32; 4096] = [0.0; 4096];
        while self.heard < at {
            let n = (at - self.heard).min(Z.len());
            self.push(&Z[..n]);
        }
    }

    pub fn heard(&self) -> usize {
        self.heard
    }

    /// 無音なら None
    pub fn finish(self) -> Option<Feature> {
        if self.heard < SR * 2 || (self.power / self.heard as f64).sqrt() < 2e-5 {
            return None;
        }
        let len = self.band[0].len();
        let band = self.band.into_iter().map(onset).collect();
        Some(Feature { band, len })
    }
}

/// 音が立ち上がった所だけを残し、前後1秒の平均でならす
fn onset(mut e: Vec<f32>) -> Vec<f32> {
    let n = e.len();
    let mut sorted = e.clone();
    let k = n / 10;
    let floor = *sorted.select_nth_unstable_by(k.min(n - 1), f32::total_cmp).1 + 1e-9;
    for v in &mut e {
        *v = (*v + floor * 3.0).ln();
    }
    let mut d = vec![0f32; n];
    for i in 2..n.saturating_sub(2) {
        d[i] = (e[i + 2] - e[i - 2]).max(0.0);
    }
    const K: usize = 201;
    let mean = smooth(&d, K);
    for i in 0..n {
        d[i] -= mean[i];
    }
    let sq: Vec<f32> = d.iter().map(|v| v * v).collect();
    let rms: Vec<f32> = smooth(&sq, K).into_iter().map(|v| v.max(0.0).sqrt()).collect();
    let mid = {
        let mut s = rms.clone();
        *s.select_nth_unstable_by(n / 2, f32::total_cmp).1
    };
    for i in 0..n {
        d[i] /= rms[i] + 0.15 * mid + 1e-6;
    }
    d
}

/// 端は0とみなした移動平均
fn smooth(x: &[f32], k: usize) -> Vec<f32> {
    let h = k / 2;
    let mut sum = 0f64;
    let mut out = vec![0f32; x.len()];
    for i in 0..x.len() + h {
        if i < x.len() {
            sum += x[i] as f64;
        }
        if i >= k {
            sum -= x[i - k] as f64;
        }
        if i >= h {
            out[i - h] = (sum / k as f64) as f32;
        }
    }
    out
}

/// 2・3・5・7 だけで割り切れる、n 以上の長さ
fn good_len(n: usize) -> usize {
    (n..)
        .find(|&m| {
            let mut m = m;
            for p in [2, 3, 5, 7] {
                while m % p == 0 {
                    m /= p;
                }
            }
            m == 1
        })
        .unwrap()
}

/// a の頭が b の何秒目にあたるか、の候補を良い順に返す。(秒, 点数)。
///
/// 点数は「まぐれの山の何倍目立つか」。重なりの長さの影響を消した値にしてある。
pub fn search(a: &Feature, b: &Feature, keep: usize) -> Vec<(f64, f64)> {
    let (na, nb) = (a.len, b.len);
    let n = good_len(na + nb) / 2 * 2;
    let n = if n < na + nb { good_len(na + nb + 1).next_multiple_of(2) } else { n };
    let mut plan = RealFftPlanner::<f32>::new();
    let (go, back) = (plan.plan_fft_forward(n), plan.plan_fft_inverse(n));
    let mut sum = vec![Complex32::default(); n / 2 + 1];
    let (mut x, mut fa, mut fb) = (vec![0f32; n], go.make_output_vec(), go.make_output_vec());
    let mut scratch = go.make_scratch_vec();
    for i in 0..BANDS {
        x.fill(0.0);
        x[..na].copy_from_slice(&a.band[i]);
        go.process_with_scratch(&mut x, &mut fa, &mut scratch).unwrap();
        x.fill(0.0);
        x[..nb].copy_from_slice(&b.band[i]);
        go.process_with_scratch(&mut x, &mut fb, &mut scratch).unwrap();
        for ((s, p), q) in sum.iter_mut().zip(&fa).zip(&fb) {
            *s += p.conj() * q;
        }
    }
    sum[0].im = 0.0;
    sum[n / 2].im = 0.0;
    let mut r = vec![0f32; n];
    back.process(&mut sum, &mut r).unwrap();

    let least = 8.0 * (SR / HOP) as f64; // 8秒は重なっていること
    let first = -(na as i64 - 1);
    let mut z: Vec<f32> = (first..nb as i64)
        .map(|lag| {
            let over = (nb as i64).min(lag + na as i64) - lag.max(0);
            if (over as f64) < least { f32::NEG_INFINITY } else { r[lag.rem_euclid(n as i64) as usize] / n as f32 / ((over as f32) * BANDS as f32).sqrt() }
        })
        .collect();
    let mut ok: Vec<f32> = z.iter().copied().filter(|v| v.is_finite()).collect();
    if ok.is_empty() {
        return vec![];
    }
    let m = ok.len() / 2;
    let mid = *ok.select_nth_unstable_by(m, f32::total_cmp).1;
    for v in &mut ok {
        *v = (*v - mid).abs();
    }
    let spread = 1.4826 * *ok.select_nth_unstable_by(m, f32::total_cmp).1 + 1e-6;
    let whole = z.clone();
    let mut out = vec![];
    for _ in 0..keep {
        let (i, top) = z.iter().copied().enumerate().max_by(|p, q| p.1.total_cmp(&q.1)).unwrap();
        if !top.is_finite() {
            break;
        }
        let mut frac = 0.0;
        if i > 0 && i + 1 < whole.len() && whole[i - 1].is_finite() && whole[i + 1].is_finite() {
            let (l, c, r) = (whole[i - 1], whole[i], whole[i + 1]);
            if l - 2.0 * c + r < 0.0 {
                frac = 0.5 * (l - r) / (l - 2.0 * c + r);
            }
        }
        out.push(((first as f64 + i as f64 + frac as f64) * HOP as f64 / SR as f64, (top / spread) as f64));
        let (lo, hi) = (i.saturating_sub(30), (i + 31).min(z.len()));
        z[lo..hi].fill(f32::NEG_INFINITY); // 0.3秒以内は同じ山とみなす
    }
    out
}

/// 音の波を描くための山と谷。1秒に RES 個。
#[derive(Default)]
pub struct Wave {
    pub peaks: Vec<u8>,
    now: f32,
    n: usize,
}

impl Wave {
    pub const RES: usize = 50;
    /// ここまでに受け取った音の長さ（サンプル）
    pub fn heard(&self) -> usize {
        self.peaks.len() * (SR / Wave::RES) + self.n
    }
    pub fn push(&mut self, x: &[f32]) {
        for v in x {
            self.now = self.now.max(v.abs());
            self.n += 1;
            if self.n == SR / Wave::RES {
                self.peaks.push((self.now.min(1.0) * 255.0) as u8);
                self.now = 0.0;
                self.n = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 種を決めた乱数（テストの結果が毎回同じになるように）
    pub fn noise(seed: u64) -> impl FnMut() -> f32 {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / (1u64 << 23) as f32 - 1.0
        }
    }

    /// でたらめな間隔で鳴る打楽器のような音
    fn show(seconds: usize) -> Vec<f32> {
        let mut r = noise(7);
        let mut x = vec![0f32; seconds * SR];
        let mut at = 0;
        while at < x.len() {
            let tone = 200.0 + 1500.0 * (r() + 1.0);
            for i in 0..SR / 4 {
                if at + i < x.len() {
                    x[at + i] += (i as f32 * tone * std::f32::consts::TAU / SR as f32).sin() * (-(i as f32) / 500.0).exp() * 0.3;
                }
            }
            at += (SR as f32 * (0.25 + 0.4 * (r() + 1.0))) as usize;
        }
        x
    }

    fn feature(x: &[f32]) -> Option<Feature> {
        let mut e = Ear::default();
        for c in x.chunks(3001) {
            e.push(c);
        }
        e.finish()
    }

    #[test]
    fn 音色が違っても位置が分かる() {
        let a = show(90);
        // 23.4秒ぶん先に録画を始めたカメラ。こもった音＋雑音
        let mut r = noise(99);
        let mut b: Vec<f32> = (0..(23.4 * SR as f32) as usize).map(|_| r() * 0.02).collect();
        let mut low = 0f32;
        for v in &a {
            low += (v - low) * 0.35;
            b.push(low * 0.5 + r() * 0.02);
        }
        let got = search(&feature(&a).unwrap(), &feature(&b).unwrap(), 6);
        assert!((got[0].0 - 23.4).abs() < 0.02, "{got:?}");
        assert!(got[0].1 > 12.0 && got[1].1 < got[0].1 * 0.6, "{got:?}");
    }

    #[test]
    fn 無音は何も返さない() {
        assert!(feature(&vec![0f32; SR * 10]).is_none());
        assert!(feature(&vec![0.1f32; SR]).is_none());
    }

    #[test]
    fn 間をあけても時刻がずれない() {
        let mut e = Ear::default();
        e.push(&vec![0.1; 5000]);
        e.silence_until(80000);
        assert_eq!(e.heard(), 80000);
        assert_eq!(e.band[0].len(), (80000 - WIN) / HOP + 1);
    }
}
