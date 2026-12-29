//! モニターの再生。左右の絵とPGMの音声を、順番に取り出して画面へ流す。
//!
//! 画面は音の時計に合わせて絵を選ぶ。ここは「いまの所より少し先まで」を切らさないようにするだけ。
use crate::desk::Shared;
use crate::picture::{Pair, Sel, Shot, fit, media_of, pair};
use engine::media::{self, Media};
use engine::tools::{Running, Stop, ffmpeg, fill};
use std::io::{BufRead, BufReader, Read};
use std::process::ChildStdout;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;
use tauri::ipc::{Channel, Response};

/// 音の細かさ
const SR: usize = 48000;
/// 何フレーム先まで送っておくか
const AHEAD: i64 = 90;

#[derive(Clone)]
pub struct Player {
    stop: Stop,
    /// 画面がいま出しているフレーム
    at: Arc<AtomicI64>,
}

impl Player {
    pub fn tick(&self, k: i64) {
        self.at.store(k, Ordering::Relaxed);
    }
    pub fn halt(&self) {
        self.stop.stop();
    }
}

/// 送る1かたまり。種類（0=左 1=右 2=音）、番号、長さ、中身。長さ0は「前と同じ絵」、-1は「絵なし」
fn pack(out: &mut Vec<u8>, side: u8, k: i64, body: Option<&[u8]>, same: bool) {
    out.push(side);
    out.extend_from_slice(&(k as i32).to_le_bytes());
    match body {
        Some(b) if !same => {
            out.extend_from_slice(&(b.len() as i32).to_le_bytes());
            out.extend_from_slice(b);
        }
        Some(_) => out.extend_from_slice(&0i32.to_le_bytes()),
        None => out.extend_from_slice(&(-1i32).to_le_bytes()),
    }
}

pub fn play(app: &Arc<Shared>, sel: Sel, from: i64, size: (u32, u32), out: Channel<Response>) -> Player {
    let me = Player { stop: Stop::default(), at: Arc::new(AtomicI64::new(from)) };
    for side in [0u8, 1] {
        let (app, me, out) = (app.clone(), me.clone(), out.clone());
        std::thread::spawn(move || side_of(&app, &me, sel, side, from, size, &out));
    }
    let (app, them, out) = (app.clone(), me.clone(), out);
    std::thread::spawn(move || sound(&app, &them, from, &out));
    me
}

/// 同じ素材が、同じ速さで続いている間だけ動かす取り出し口
struct Reel {
    key: String,
    /// 次に出てくるフレーム
    next: i64,
    now: Vec<u8>,
    pipe: BufReader<ChildStdout>,
    _run: Running,
}

impl Reel {
    fn open(m: &Media, key: &str, first: i64, (w, h): (u32, u32)) -> Option<Reel> {
        let mut c = ffmpeg();
        c.args(media::fast(m));
        let skip = media::open_at(&mut c, m, first);
        c.args(["-map", "0:v:0", "-fps_mode", "passthrough", "-vf", &format!("{skip}{}", fit(m, w, h)), "-c:v", "mjpeg", "-q:v", "5", "-f", "mpjpeg", "-flush_packets", "1", "-"]);
        let mut run = Running::start(c).ok()?;
        let pipe = BufReader::with_capacity(1 << 17, run.take_out());
        Some(Reel { key: key.into(), next: first, now: vec![], pipe, _run: run })
    }

    /// frame フレーム目まで進める。素材が終わっていれば、最後の絵のまま
    fn seek(&mut self, frame: i64) -> bool {
        while self.next <= frame {
            match self.one() {
                Some(b) => self.now = b,
                None => return !self.now.is_empty(),
            }
            self.next += 1;
        }
        true
    }

    fn one(&mut self) -> Option<Vec<u8>> {
        let (mut line, mut len) = (String::new(), None);
        loop {
            line.clear();
            if self.pipe.read_line(&mut line).ok()? == 0 {
                return None;
            }
            let l = line.trim();
            if let Some(n) = l.to_ascii_lowercase().strip_prefix("content-length:") {
                len = n.trim().parse::<usize>().ok();
            } else if l.is_empty() {
                if let Some(n) = len {
                    let mut b = vec![0; n];
                    self.pipe.read_exact(&mut b).ok()?;
                    return Some(b);
                }
            }
        }
    }
}

fn half(p: Pair, side: u8) -> Option<Shot> {
    if side == 0 { p.left } else { p.right }
}

fn side_of(app: &Arc<Shared>, me: &Player, sel: Sel, side: u8, from: i64, size: (u32, u32), out: &Channel<Response>) {
    let total = app.look().show.as_ref().map_or(0, |s| s.total);
    let mut reel: Option<Reel> = None;
    let mut spare: Option<(String, i64, Option<Reel>)> = None;
    let mut last: Option<(String, i64)> = None;
    let mut bag = Vec::new();
    for k in from..total {
        while k > me.at.load(Ordering::Relaxed) + AHEAD {
            if !flush(&mut bag, out) || me.stop.stopped() {
                return;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        if me.stop.stopped() {
            return;
        }
        let (now, media, soon) = {
            let d = app.look();
            let now = half(pair(&d, sel, k), side);
            let media = now.as_ref().and_then(|s| media_of(&d, &s.key));
            // 1秒先で素材が替わるなら、先に開いておく。替わり目で止まらないように
            let soon = half(pair(&d, sel, k + 60), side).filter(|s| now.as_ref().is_none_or(|n| n.key != s.key)).and_then(|s| Some((media_of(&d, &s.key)?, s)));
            (now, media, soon)
        };
        if let Some((m, s)) = soon.filter(|(_, s)| spare.as_ref().is_none_or(|x| x.0 != s.key)) {
            // 替わり目のフレームは、まだ分からない。60フレームぶん手前から読んでおけば必ず通る
            let first = (s.frame - 62).max(0);
            spare = Some((s.key.clone(), first, Reel::open(&m, &s.key, first, size)));
        }
        match (now, media) {
            (Some(s), Some(m)) => {
                // 少し飛ぶだけなら読み進め、大きく飛ぶか戻るなら開き直す
                let fits = |r: &Reel| r.key == s.key && (r.next - 1..r.next + 90).contains(&s.frame);
                if !reel.as_ref().is_some_and(fits) {
                    reel = match spare.take() {
                        Some((key, _, Some(r))) if key == s.key && fits(&r) => Some(r),
                        _ => Reel::open(&m, &s.key, s.frame, size),
                    };
                }
                let ok = reel.as_mut().is_some_and(|r| r.seek(s.frame));
                let same = last.as_ref() == Some(&(s.key.clone(), s.frame));
                pack(&mut bag, side, k, ok.then(|| reel.as_ref().unwrap().now.as_slice()), same);
                last = Some((s.key, s.frame));
            }
            _ => {
                pack(&mut bag, side, k, None, false);
                last = None;
            }
        }
        // まだ余裕が無い間はすぐに、余裕ができたらまとめて送る
        let lead = k - me.at.load(Ordering::Relaxed);
        if (lead < 24 || bag.len() > 400_000) && !flush(&mut bag, out) {
            return;
        }
    }
    flush(&mut bag, out);
}

fn flush(bag: &mut Vec<u8>, out: &Channel<Response>) -> bool {
    bag.is_empty() || out.send(Response::new(std::mem::take(bag))).is_ok()
}

/// PGMの音声。番号は、再生を始めた所からの標本の数を CHUNK で割ったもの
fn sound(app: &Arc<Shared>, me: &Player, from: i64, out: &Channel<Response>) {
    const CHUNK: usize = SR / 5;
    let Some(show) = app.look().show.clone() else { return };
    let fps = show.fps();
    let mut n = 0i64;
    let mut k = from;
    let mut raw = vec![0u8; CHUNK * 8];
    let mut held = 0;
    let send = |n: i64, raw: &[u8]| {
        let mut bag = Vec::with_capacity(raw.len() + 9);
        pack(&mut bag, 2, n, Some(raw), false);
        out.send(Response::new(bag)).is_ok()
    };
    while k < show.total && !me.stop.stopped() {
        let part = show.program.iter().find(|p| p.start <= k && k < p.end() && p.media.channels() > 0);
        let next = part.map_or_else(|| show.program.iter().map(|p| p.start).filter(|s| *s > k).min().unwrap_or(show.total), |p| p.end()).min(show.total);
        // この区切りの終わりまでに要る標本の数
        let mut left = (((next - from) as f64 / fps * SR as f64).round() as usize).saturating_sub(n as usize * CHUNK + held);
        let mut run = part.and_then(|p| {
            let mut c = ffmpeg();
            c.args(["-ss", &format!("{:.6}", (k - p.start) as f64 / fps), "-i"]).arg(&p.media.path);
            media::monitor_audio(&mut c, &p.media.audio, left);
            c.args(["-vn", "-ac", "2", "-ar", &SR.to_string(), "-f", "f32le", "-"]);
            Running::start(c).ok()
        });
        while left > 0 && !me.stop.stopped() {
            let want = left.min(CHUNK - held);
            let to = &mut raw[held * 8..(held + want) * 8];
            let got = run.as_mut().map_or(0, |r| fill(r.out(), to).unwrap_or(0));
            to[got..].fill(0);
            (held, left) = (held + want, left - want);
            if held == CHUNK {
                if !send(n, &raw) {
                    return;
                }
                (n, held) = (n + 1, 0);
                let sent = from as f64 + (n as usize * CHUNK) as f64 / SR as f64 * fps;
                while sent > (me.at.load(Ordering::Relaxed) + 2 * AHEAD) as f64 && !me.stop.stopped() {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
        k = next;
    }
    if held > 0 {
        send(n, &raw[..held * 8]);
    }
}
