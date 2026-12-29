//! モニターとタイムラインに出す絵を、素材から1枚ずつ取り出す。
use crate::desk::{Desk, Shared};
use engine::matching::Found;
use engine::media::{self, Media};
use engine::plan::Kind;
use engine::tools::{Stop, ffmpeg, read_all};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

/// モニターで見ているもの
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Sel {
    /// PGM。左はISO収録、右はできあがり
    Air,
    /// カメラ1台。左はスイッチャーが録った映像、右は元素材
    Camera { n: u32 },
    /// 元素材1本
    File { id: u32 },
}

/// 半分に出す絵。どの素材の、何フレーム目か
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shot {
    /// 絵を取り寄せるときの名前
    pub key: String,
    pub frame: i64,
    /// 画面に出す名前
    pub name: String,
    /// 素材の頭からの時刻
    pub time: String,
    /// ISO収録から出した絵
    pub live: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Pair {
    pub left: Option<Shot>,
    pub right: Option<Shot>,
}

fn clock(m: &Media, frame: i64) -> String {
    engine::timecode::Clock::new(m.rate, true).tc(frame)
}

fn shot(key: String, m: &Media, frame: i64, live: bool) -> Option<Shot> {
    (0..m.frames).contains(&frame).then(|| Shot { key, frame, name: m.name(), time: clock(m, frame), live })
}

/// スイッチャーが録った、そのカメラの k フレーム目
fn iso(d: &Desk, cam: u32, k: i64) -> Option<Shot> {
    let s = d.show.as_ref()?;
    let c = s.cameras.get(&cam)?;
    let i = c.iso.iter().position(|p| p.start <= k && k < p.end())?;
    shot(format!("i{cam}-{i}"), &c.iso[i].media, k - c.iso[i].start, true)
}

fn program(d: &Desk, k: i64) -> Option<Shot> {
    let s = d.show.as_ref()?;
    let i = s.program.iter().position(|p| p.start <= k && k < p.end())?;
    shot(format!("p{i}"), &s.program[i].media, k - s.program[i].start, true)
}

/// 左に出す、比べる相手。ISO収録があればそのカメラ、無ければPGM
fn mate(d: &Desk, cam: u32, k: i64) -> Option<Shot> {
    if d.show.as_ref()?.bare() { program(d, k) } else { iso(d, cam, k) }
}

fn placed(d: &Desk, id: u32) -> Option<Found> {
    d.file(id)?.place(d.show.as_ref()?.fps())
}

/// その角度の、できあがりの k フレーム目
fn result(d: &Desk, angle: u32, k: i64) -> Option<Shot> {
    let (s, plan) = (d.show.as_ref()?, d.plan.as_ref()?);
    let p = plan.at(angle, k)?;
    match p.kind {
        Kind::Original => {
            let f = d.files.iter().find(|f| f.path == p.path)?;
            shot(format!("f{}", f.id), f.media.as_ref()?, plan.frame(p, k, s.fps()), false)
        }
        Kind::Iso => iso(d, angle, k),
        Kind::Program => program(d, k),
    }
}

/// 見ているものの、本番の k フレーム目の左右
pub fn pair(d: &Desk, sel: Sel, k: i64) -> Pair {
    let Some(show) = &d.show else { return Pair::default() };
    match sel {
        Sel::Air => {
            let Some(plan) = &d.plan else { return Pair { left: program(d, k), right: None } };
            let i = plan.cuts.partition_point(|c| c.end <= k);
            let cut = plan.cuts.get(i);
            // 場面転換の間は2台の絵が混ざる。混ざった収録のPGMをそのまま見せる
            let mixing = plan.cuts.iter().skip(i.saturating_sub(1)).take(3).any(|c| c.mix > 0 && c.mix_at <= k && k < c.mix_at + c.mix);
            let right = if mixing || show.bare() && cut.is_some_and(|c| c.angle.is_none()) { program(d, k) } else { cut.and_then(|c| c.angle).and_then(|a| result(d, a, k)) };
            Pair { left: program(d, k), right }
        }
        Sel::Camera { n } => Pair { left: mate(d, n, k), right: result(d, n, k) },
        Sel::File { id } => {
            let Some(f) = placed(d, id) else { return Pair { left: program(d, k), right: None } };
            let at = (f.time(k as f64 / show.fps()) * f.media.rate.fps() + 1e-6).floor() as i64;
            Pair { left: f.camera.map_or_else(|| program(d, k), |c| mate(d, c, k)), right: shot(format!("f{id}"), &f.media, at, false) }
        }
    }
}

/// 名前から素材を引く
pub fn media_of(d: &Desk, key: &str) -> Option<Media> {
    let show = d.show.as_ref()?;
    let (kind, rest) = key.split_at_checked(1)?;
    match kind {
        "f" => d.file(rest.parse().ok()?)?.media.clone(),
        "p" => Some(show.program.get(rest.parse::<usize>().ok()?)?.media.clone()),
        "i" => {
            let (c, i) = rest.split_once('-')?;
            Some(show.cameras.get(&c.parse().ok()?)?.iso.get(i.parse::<usize>().ok()?)?.media.clone())
        }
        _ => None,
    }
}

/// 枠に収め、余りは黒で埋める。ハイビジョン以上は、色の決まりを放送用（BT.709）として読む
pub fn fit(m: &Media, w: u32, h: u32) -> String {
    let field = if m.field.is_some() { "bwdif=mode=send_frame," } else { "" };
    let matrix = if m.size.1 >= 720 { "in_color_matrix=bt709:" } else { "" };
    format!(
        "{field}scale='trunc(iw*sar/2)*2':ih,setsar=1,scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2:{matrix}out_color_matrix=bt601:out_range=full:flags=bilinear,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,format=yuvj420p"
    )
}

/// 1枚をJPEGで取り出す
fn frame(m: &Media, frame: i64, w: u32, h: u32) -> Option<Vec<u8>> {
    let read = |hw: &[&str]| {
        let mut c = ffmpeg();
        c.args(hw);
        let skip = media::open_at(&mut c, m, frame);
        c.args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("{skip}{}", fit(m, w, h)), "-c:v", "mjpeg", "-q:v", "3", "-f", "image2pipe", "-"]);
        read_all(c, &Stop::default()).ok().filter(|b| !b.is_empty())
    };
    let hw = media::fast(m);
    read(hw).or_else(|| (!hw.is_empty()).then(|| read(&[])).flatten())
}

/// 帯に並べる小さい絵。近くの区切りのいいフレームで足りるので、速く取り出せる
fn thumb(m: &Media, frame: i64, h: u32, gray: bool) -> Option<Vec<u8>> {
    let mut c = ffmpeg();
    c.args(["-skip_frame", "nokey", "-noaccurate_seek"]);
    if frame > 0 {
        c.args(["-ss", &format!("{:.3}", m.lead + frame as f64 / m.rate.fps())]);
    }
    c.arg("-i").arg(&m.path);
    let tone = if gray { ",hue=s=0" } else { "" };
    c.args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("{}{tone}", fit(m, h * 16 / 9 / 2 * 2, h)), "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe", "-"]);
    read_all(c, &Stop::default()).ok().filter(|b| !b.is_empty())
}

type Reply = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;

enum Want {
    Frame { key: String, frame: i64, w: u32, h: u32 },
    Thumb { cam: u32, frame: i64, h: u32, gray: bool },
}

type FrameKey = (PathBuf, Option<media::Stamp>, i64, u32, u32);

/// 取り出しの受付。新しく頼まれた物から片付ける
pub struct Pictures {
    app: Arc<Shared>,
    dir: PathBuf,
    line: Mutex<(VecDeque<(Want, Reply)>, VecDeque<(Want, Reply)>)>,
    bell: Condvar,
    /// 最近出した絵の控え。出した順
    seen: Mutex<(HashMap<FrameKey, Arc<Vec<u8>>>, VecDeque<FrameKey>)>,
}

impl Pictures {
    pub fn new(app: Arc<Shared>, dir: PathBuf) -> Arc<Pictures> {
        let me = Arc::new(Pictures { app, dir, line: Mutex::default(), bell: Condvar::new(), seen: Mutex::default() });
        // モニターの絵が、帯の絵の後ろに並ばないように分ける
        for small in [false, false, true, true, true] {
            let me = me.clone();
            std::thread::spawn(move || me.work(small));
        }
        me
    }

    fn work(&self, small: bool) {
        loop {
            let (want, reply) = {
                let mut l = self.line.lock().unwrap();
                loop {
                    let q = if small { &mut l.1 } else { &mut l.0 };
                    if let Some(x) = q.pop_back() {
                        break x;
                    }
                    l = self.bell.wait(l).unwrap();
                }
            };
            reply(match want {
                Want::Frame { key, frame, w, h } => self.frame(key, frame, w, h),
                Want::Thumb { cam, frame, h, gray } => self.thumb(cam, frame, h, gray),
            });
        }
    }

    fn frame(&self, key: String, at: i64, w: u32, h: u32) -> Option<Vec<u8>> {
        let m = media_of(&self.app.look(), &key)?;
        let id = (m.path.clone(), m.stamp, at, w, h);
        if m.stamp.is_none() { return frame(&m, at, w, h) }
        if let Some(b) = self.seen.lock().unwrap().0.get(&id) {
            return Some(b.to_vec());
        }
        let b = frame(&m, at, w, h)?;
        let mut s = self.seen.lock().unwrap();
        s.0.insert(id.clone(), Arc::new(b.clone()));
        s.1.push_back(id);
        if s.1.len() > 240 {
            if let Some(old) = s.1.pop_front() {
                s.0.remove(&old);
            }
        }
        Some(b)
    }

    fn thumb(&self, cam: u32, k: i64, h: u32, gray: bool) -> Option<Vec<u8>> {
        let (m, at) = {
            let d = self.app.look();
            let s = d.show.as_ref()?;
            if cam > 0 && s.bare() {
                // ISO収録が無ければ、元素材から出す
                let plan = d.plan.as_ref()?;
                let p = plan.at(cam, k)?;
                (plan.media.get(&p.path)?.clone(), plan.frame(p, k, s.fps()))
            } else {
                let parts = if cam == 0 { &s.program } else { &s.cameras.get(&cam)?.iso };
                let p = parts.iter().find(|p| p.start <= k && k < p.end())?;
                (p.media.clone(), k - p.start)
            }
        };
        let Some(s) = m.stamp else { return thumb(&m, at, h, gray) };
        let file = self.dir.join(crate::keep::tag(&m.path)).join(format!("{}-{}-{:016x}-{at}-{h}{}.jpg", s.len, s.modified, s.sample, if gray { "g" } else { "" }));
        if let Ok(b) = std::fs::read(&file) {
            return Some(b);
        }
        let b = thumb(&m, at, h, gray)?;
        let _ = std::fs::create_dir_all(file.parent()?);
        let _ = std::fs::write(&file, &b);
        Some(b)
    }

    /// 画面からの「/f/名前/フレーム/幅x高さ」「/t/カメラ/フレーム/高さ」を受け付ける
    pub fn ask(&self, path: &str, reply: Reply) {
        let p: Vec<&str> = path.trim_matches('/').split('/').collect();
        let want = (|| match p.as_slice() {
            ["f", key, frame, size] => {
                let (w, h) = size.split_once('x')?;
                Some(Want::Frame { key: key.to_string(), frame: frame.parse().ok()?, w: w.parse::<u32>().ok()?.clamp(16, 3840) / 2 * 2, h: h.parse::<u32>().ok()?.clamp(16, 2160) / 2 * 2 })
            }
            ["t", cam, frame, h] => Some(Want::Thumb { cam: cam.parse().ok()?, frame: frame.parse().ok()?, h: h.trim_end_matches('g').parse::<u32>().ok()?.clamp(16, 200) / 2 * 2, gray: h.ends_with('g') }),
            _ => None,
        })();
        let Some(want) = want else { return reply(None) };
        let mut l = self.line.lock().unwrap();
        if matches!(want, Want::Thumb { .. }) { l.1.push_back((want, reply)) } else { l.0.push_back((want, reply)) }
        drop(l);
        self.bell.notify_all();
    }
}
