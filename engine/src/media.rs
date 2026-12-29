//! 素材ファイルを読む係。FFmpegで、必要な所だけを小さくして取り出す。
use crate::timecode::{Clock, Rate};
use crate::tools::{Running, Stop, ffmpeg, ffprobe, fill, read_all};
use crate::text;
use crate::trouble::{Result, Trouble};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// 音合わせに使う周波数。声や楽器の主な帯域が残る最低限。
pub const SR: usize = 8000;
/// 絵合わせに使う大きさ
pub const PIC: (usize, usize) = (64, 32);
pub const PIX: usize = PIC.0 * PIC.1;
/// 上下8%は、カメラの表示（残量や時刻など）が乗ることがあるので見ない
const CROP: &str = "crop=iw:trunc(ih*0.84/2)*2:0:trunc(ih*0.08/2)*2";

/// インターレースの素材で、先に映る側の走査線
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Field {
    Top,
    Bottom,
}

/// 同名・同じ大きさの別素材を見分ける。大きな収録でも、読んでおくのは頭・中央・末尾だけ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stamp {
    pub len: u64,
    pub modified: u64,
    pub sample: u64,
}

impl Stamp {
    pub fn read(path: &Path) -> Option<Self> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        let len = meta.len();
        let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64;
        let mut bytes = [0; 16384];
        let n = len.min(bytes.len() as u64) as usize;
        let last = len - n as u64;
        let mut sample = 0xcbf2_9ce4_8422_2325u64;
        for at in [0, last / 2, last] {
            file.seek(SeekFrom::Start(at)).ok()?;
            file.read_exact(&mut bytes[..n]).ok()?;
            for &b in &bytes[..n] {
                sample = (sample ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
            if last == 0 { break }
        }
        Some(Self { len, modified, sample })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WaveFormat {
    pub hz: u32,
    pub bits: u32,
    pub samples: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Media {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave: Option<WaveFormat>,
    #[serde(default)]
    pub stamp: Option<Stamp>,
    pub path: PathBuf,
    pub seconds: f64,
    pub rate: Rate,
    pub frames: i64,
    /// フレーム数がファイルに書いてあったか（書いていなければ長さから計算した値）
    pub counted: bool,
    pub size: (u32, u32),
    pub tc: Option<String>,
    /// 音の入り方。1つの数字が1本の音声、中身はチャンネル数
    pub audio: Vec<u32>,
    pub codec: String,
    /// フレームの間隔がそろっていない（スマホなど）
    pub uneven: bool,
    /// インターレースなら、先に映る側
    pub field: Option<Field>,
    /// ファイルの頭から、映像の最初のフレームまでの秒
    pub lead: f64,
    /// ファイルの頭に書いてある時刻
    pub zero: f64,
    /// 索引のない形式（MTSなど）で、狙った所から何秒手前から読めばよいか
    pub run_up: Option<f64>,
}

impl Media {
    pub fn channels(&self) -> usize {
        self.audio.iter().sum::<u32>() as usize
    }
    pub fn name(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// タイムコードの頭（フレーム数）。書いていなければ0。
    pub fn start(&self) -> i64 {
        let Some(tc) = &self.tc else { return 0 };
        Clock::new(self.rate, tc.contains(';')).frame(tc).unwrap_or(0)
    }
    /// 絵を比べるときの細かさ（1秒あたり）。インターレースは、1フレームに入った2つの瞬間を別々に見る
    pub fn moments(&self) -> f64 {
        self.rate.fps() * if self.field.is_some() { 2.0 } else { 1.0 }
    }
    pub fn drop(&self) -> bool {
        self.tc.as_ref().is_some_and(|t| t.contains(';'))
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

fn ratio(v: &Value) -> Option<f64> {
    let (a, b) = v.as_str()?.split_once('/')?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0.0 && b > 0.0).then_some(a / b)
}

pub fn probe(path: &Path) -> Result<Media> {
    if !path.is_file() {
        return Err(Trouble::Say(text!("ファイルが見つかりません。", "The file can't be found.")));
    }
    if crate::folder::is_raw(path) {
        return Err(Trouble::Say(text!("カメラのRAWには対応していません。編集ソフトでMOVなどに書き出した物を使ってください。", "Camera RAW isn't supported. Use a MOV or other video file exported from your editor.")));
    }
    let closed = || Trouble::Say(text!("この形式は読み込めません。", "This format can't be read."));
    let mut c = ffprobe();
    c.args(["-show_streams", "-show_format", "-of", "json"]).arg(path);
    let raw = read_all(c, &Stop::default()).map_err(|_| closed())?;
    let d: Value = serde_json::from_slice(&raw).map_err(|_| closed())?;
    let streams = d["streams"].as_array().cloned().unwrap_or_default();
    let fmt = &d["format"];
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1 && ratio(&s["avg_frame_rate"]).is_some())
        .ok_or_else(|| Trouble::Say(text!("映像が入っていません。", "There is no video in this file.")))?;
    let (avg, nominal) = (ratio(&v["avg_frame_rate"]).unwrap(), ratio(&v["r_frame_rate"]).unwrap_or(0.0));
    let (rate, uneven) = match (Rate::snap(avg), Rate::snap(nominal)) {
        (Some(r), _) => (r, false),
        (None, Some(r)) if (avg / nominal - 1.0).abs() < 0.05 => (r, true),
        _ => return Err(Trouble::Say(text!("{avg:.2} fpsの素材には対応していません。", "{avg:.2} fps isn't supported."))),
    };
    let seconds = num(&v["duration"]).or_else(|| num(&fmt["duration"])).unwrap_or(0.0);
    let counted = num(&v["nb_frames"]).filter(|n| *n > 0.0);
    let frames = counted.unwrap_or_else(|| (seconds * rate.fps()).round()) as i64;
    if frames < 1 {
        return Err(Trouble::Say(text!("映像の長さを読み取れません。", "The length of the video can't be read.")));
    }
    let tc = streams.iter().map(|s| &s["tags"]).chain([&fmt["tags"]]).find_map(|t| t["timecode"].as_str().map(String::from));
    let start = |x: &Value| num(&x["start_time"]);
    let lead = match (start(v), start(fmt)) {
        (Some(a), Some(b)) if a - b > 0.0 && a - b < 10.0 => a - b,
        _ => 0.0,
    };
    let field = match v["field_order"].as_str() {
        Some("tt" | "bt") => Some(Field::Top),
        Some("bb" | "tb") => Some(Field::Bottom),
        _ => None,
    };
    let kind = fmt["format_name"].as_str().unwrap_or("");
    Ok(Media {
        wave: None,
        stamp: Stamp::read(path),
        path: path.to_path_buf(),
        seconds: frames as f64 / rate.fps(),
        rate,
        frames,
        counted: counted.is_some(),
        size: (num(&v["width"]).unwrap_or(0.0) as u32, num(&v["height"]).unwrap_or(0.0) as u32),
        tc,
        audio: streams.iter().filter(|s| s["codec_type"] == "audio").map(|s| num(&s["channels"]).unwrap_or(0.0) as u32).filter(|n| *n > 0).collect(),
        codec: v["codec_name"].as_str().unwrap_or("").to_string(),
        uneven,
        field,
        lead,
        zero: start(fmt).unwrap_or(0.0),
        run_up: matches!(kind, "mpegts" | "mpeg").then(|| run_up(path)),
    })
}

/// ISOの映像に対応する別録りWAV。長さはサンプル数で読み、配置は収録のフレームで数える。
pub fn probe_wave(path: &Path, clock: Clock) -> Option<Media> {
    let mut c = ffprobe();
    c.args(["-select_streams", "a:0", "-show_entries",
        "stream=codec_name,channels,sample_rate,bits_per_sample,duration_ts,time_base:format=format_name:format_tags=time_reference",
        "-of", "json"]).arg(path);
    let d: Value = serde_json::from_slice(&read_all(c, &Stop::default()).ok()?).ok()?;
    let a = &d["streams"][0];
    let hz = num(&a["sample_rate"])? as u32;
    let bits = num(&a["bits_per_sample"])? as u32;
    let channels = num(&a["channels"])? as u32;
    let samples = a["duration_ts"].as_i64()?;
    if d["format"]["format_name"] != "wav" || hz == 0 || channels == 0 || samples <= 0 || a["time_base"] != format!("1/{hz}") {
        return None;
    }
    let rate = clock.rate;
    let seconds = samples as f64 / hz as f64;
    // 分数レートでの1サンプル未満の丸めを除き、WAVの終端を越えない。
    let frames = ((i128::from(samples) + 1) * i128::from(rate.num) / (i128::from(hz) * i128::from(rate.den))) as i64;
    if frames < 1 { return None }
    // BWFの時刻は素材側の開始TC。タイムラインの位置は対応するISO動画から取る。
    let tc = num(&d["format"]["tags"]["time_reference"])
        .map(|n| clock.tc((n / hz as f64 * rate.fps()).round() as i64));
    Some(Media {
        wave: Some(WaveFormat { hz, bits, samples }),
        stamp: Stamp::read(path), path: path.into(), seconds, rate, frames, counted: true,
        size: (0, 0), tc, audio: vec![channels], codec: a["codec_name"].as_str()?.into(),
        uneven: false, field: None, lead: 0.0, zero: 0.0, run_up: None,
    })
}

/// MTSなどは、頼んだ所から次のキーフレームまで絵が出ない。キーフレームの間隔より長く手前から読む。
fn run_up(path: &Path) -> f64 {
    let mut c = ffprobe();
    c.args(["-select_streams", "v:0", "-read_intervals", "%+12", "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"]).arg(path);
    let raw = read_all(c, &Stop::default()).unwrap_or_default();
    let mut keys: Vec<f64> = String::from_utf8_lossy(&raw).lines().filter_map(|l| l.split_once(',')).filter(|(_, f)| f.starts_with('K')).filter_map(|(t, _)| t.parse().ok()).collect();
    keys.sort_by(f64::total_cmp);
    let gap = keys.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    if gap > 0.0 { gap * 1.5 + 0.5 } else { 12.0 }
}

/// PGMの左右が別のモノラル音声に入っている場合も、両方をモニターへ送る。
pub fn monitor_audio(c: &mut Command, streams: &[u32], samples: usize) {
    if matches!(streams, [1, 1, ..]) {
        // 短い側だけ末尾に無音を足す。再生位置からこの区間の末尾まで、左右を同じ長さにしてから結合する
        let fit = format!("aresample=48000,apad=whole_len={samples},atrim=end_sample={samples}");
        let join = format!("[0:a:0]{fit}[l];[0:a:1]{fit}[r];[l][r]join=inputs=2:channel_layout=stereo:map=0.0-FL|1.0-FR[pgm]");
        c.args(["-filter_complex", &join, "-map", "[pgm]"]);
    } else {
        c.args(["-map", "0:a:0"]);
    }
}

/// 音を頭から順に読む。`each` には、全チャンネルを並べた1かたまり（[ch0, ch1, … の繰り返し]）が届く。
pub fn listen(m: &Media, stop: &Stop, mut each: impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
    let ch = m.channels();
    if ch == 0 {
        return Ok(());
    }
    let mut c = ffmpeg();
    c.arg("-i").arg(&m.path);
    if m.audio.len() > 1 {
        // 音声が何本にも分かれている機種でも、ファイルを読むのは1回で済ませる
        let from: String = (0..m.audio.len()).map(|i| format!("[0:a:{i}]")).collect();
        c.args(["-filter_complex", &format!("{from}amerge=inputs={}[a]", m.audio.len()), "-map", "[a]"]);
    } else {
        c.args(["-map", "0:a:0"]);
    }
    c.args(["-ar", &SR.to_string(), "-f", "f32le", "-"]);
    let mut run = Running::start(c)?;
    let mut raw = vec![0u8; 4 * ch * SR];
    let mut x = Vec::with_capacity(ch * SR);
    loop {
        stop.check()?;
        let n = fill(run.out(), &mut raw)?;
        x.clear();
        x.extend(raw[..n - n % (4 * ch)].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())));
        if x.is_empty() {
            break;
        }
        each(&x)?;
    }
    run.finish()
}

/// 小さい白黒の絵。1フレームが PIX バイト。
pub type Pictures = Arc<Vec<u8>>;

/// 同じ所を何度も読まないための控え。
#[derive(Default)]
pub struct Album {
    seen: Mutex<HashMap<(PathBuf, Option<Stamp>, i64, i64, i64), Pictures>>,
}

/// 大きい絵は、パソコンに付いている再生用の回路に手伝わせる（MacとWindows）
pub fn fast(m: &Media) -> &'static [&'static str] {
    if cfg!(any(target_os = "macos", windows)) && m.size.0 > 2000 { &["-hwaccel", "auto"] } else { &[] }
}

/// 素材を入力に足し、first フレーム目から読み始めさせる。返すのは、いちばん先に通すフィルター。
pub fn open_at(c: &mut Command, m: &Media, first: i64) -> String {
    // 半フレーム手前を頼むと、時刻の目盛りが1フレームしかない形式（MXF）で、1つ前のフレームが混ざることがある
    let at = m.lead + (first as f64 - 0.3) / m.rate.fps();
    let mut skip = String::new();
    match m.run_up {
        _ if first <= 0 => {}
        None => drop(c.args(["-ss", &format!("{at:.6}")])),
        Some(up) => {
            c.args(["-copyts", "-noaccurate_seek"]);
            if at > up {
                c.args(["-ss", &format!("{:.6}", at - up)]);
            }
            skip = format!("select='gte(t,{:.6})',", m.zero + at);
        }
    }
    c.arg("-i").arg(&m.path);
    skip
}

const SMALL: &str = "scale=64:32:flags=area,format=gray";

/// 絵合わせに使う小さい白黒の絵。インターレースは、先に映る側だけを見る（2つの瞬間が混ざらないように）
fn small(m: &Media) -> String {
    let field = match m.field {
        Some(Field::Top) => "field=top,",
        Some(Field::Bottom) => "field=bottom,",
        None => "",
    };
    format!("{field}{CROP},{SMALL}")
}

impl Album {
    /// first フレーム目から count フレームを、小さい白黒で読む。端で足りなければ読めたぶんだけ返す。
    pub fn pictures(&self, m: &Media, first: i64, count: i64, stop: &Stop) -> Result<Pictures> {
        let count = count.min(m.frames - first.max(0));
        self.read(m, first.max(0), count, 0, false, stop)
    }

    /// first 番目の瞬間から count 個を読む。インターレースでなければ、フレームと同じ。
    pub fn moments(&self, m: &Media, first: i64, count: i64, stop: &Stop) -> Result<Pictures> {
        if m.field.is_none() {
            return self.pictures(m, first, count, stop);
        }
        let first = first.max(0);
        let count = count.min(m.frames * 2 - first);
        self.read(m, first / 2, count, first % 2, true, stop)
    }

    /// first フレーム目から読み、頭の skip 枚を捨てて count 枚を返す。split なら、1フレームを2つの瞬間に分ける
    fn read(&self, m: &Media, first: i64, count: i64, skip: i64, split: bool, stop: &Stop) -> Result<Pictures> {
        if count <= 0 {
            return Ok(Arc::default());
        }
        let key = (m.path.clone(), m.stamp, first, count, skip + 2 * i64::from(split));
        if let Some(p) = self.seen.lock().unwrap().get(&key) {
            return Ok(p.clone());
        }
        let out = Arc::new(grab(m, first, count, skip, split, stop)?);
        let mut seen = self.seen.lock().unwrap();
        if seen.len() > 1500 {
            seen.clear();
        }
        seen.insert(key, out.clone());
        Ok(out)
    }

    /// 全編を、間を飛ばしながら小さい白黒で読む。step フレームごとに1枚。
    pub fn skim(&self, m: &Media, step: i64, stop: &Stop, mut each: impl FnMut(f32)) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let total = (m.frames / step).max(1) as f32;
        stream(m, step, stop, |p| {
            out.extend_from_slice(p);
            each((out.len() / PIX) as f32 / total);
        })?;
        Ok(out)
    }
}

/// 全編を頭から小さい白黒で読み、何枚かずつ `each` に渡す。長い素材でも、ためずに済む。
pub fn stream(m: &Media, step: i64, stop: &Stop, mut each: impl FnMut(&[u8])) -> Result<()> {
    let mut c = ffmpeg();
    c.args(fast(m)).arg("-i").arg(&m.path);
    c.args(["-map", "0:v:0", "-fps_mode", "passthrough"]);
    let step = if step > 1 { format!("framestep={step},") } else { String::new() };
    c.args(["-vf", &format!("{step}{}", small(m)), "-f", "rawvideo", "-"]);
    let mut run = Running::start(c)?;
    let mut buf = vec![0u8; PIX * 32];
    loop {
        stop.check()?;
        let n = fill(run.out(), &mut buf)?;
        each(&buf[..n / PIX * PIX]);
        if n < buf.len() {
            break;
        }
    }
    run.finish()
}

/// キーフレーム（ほかのフレームに頼らず開けるフレーム）だけを、全編から小さい白黒で抜き出す。(何フレーム目か, 絵)。
///
/// 間のフレームは読みもしないので、長い素材でも、1枚ずつ頭出しするよりずっと速い。
/// どのフレームもキーフレームの形式（ProResなど）では、全編を読むことになるので None を返す。
pub fn keys(m: &Media, stop: &Stop) -> Result<Option<(Vec<i64>, Vec<u8>)>> {
    let dense = match crate::mp4::index(&m.path) {
        Some(i) => i.key.iter().filter(|k| **k).count() * 3 > i.key.len(),
        // 索引の無い形式は、間のフレームを読み飛ばせない
        None => return Ok(None),
    };
    if dense {
        return Ok(None);
    }
    let mut c = ffmpeg();
    c.args(["-discard:v", "nokey", "-skip_frame", "nokey", "-i"]).arg(&m.path);
    // 何フレーム目かは、フレームの時刻を文字で出させて求める
    let say = "metadata=mode=add:key=k:value=1,metadata=mode=print:file='pipe\\:2'";
    c.args(["-map", "0:v:0", "-fps_mode", "passthrough", "-vf", &format!("{say},{}", small(m)), "-f", "rawvideo", "-"]);
    let mut run = Running::with(c, usize::MAX)?;
    let mut pic = Vec::new();
    let mut buf = vec![0u8; PIX * 32];
    loop {
        stop.check()?;
        let n = fill(run.out(), &mut buf)?;
        pic.extend_from_slice(&buf[..n]);
        if n < buf.len() {
            break;
        }
    }
    let said = run.words()?;
    let at: Vec<i64> = said.split("pts_time:").skip(1).filter_map(|s| s.split_whitespace().next()?.parse::<f64>().ok()).map(|t| ((t - m.lead) * m.rate.fps()).round() as i64).collect();
    // 絵の数と時刻の数が合わなければ、どの絵がどのフレームか分からない
    Ok((at.len() == pic.len() / PIX && at.len() > 1 && at.is_sorted()).then_some((at, pic)))
}

/// first フレーム目から count フレームを、控えを取らずに小さい白黒で読む。長い区間に使う。
pub fn run_of(m: &Media, first: i64, count: i64, stop: &Stop) -> Result<Vec<u8>> {
    let count = count.min(m.frames - first.max(0));
    if count <= 0 { Ok(vec![]) } else { grab(m, first.max(0), count, 0, false, stop) }
}

fn grab(m: &Media, first: i64, count: i64, skip: i64, split: bool, stop: &Stop) -> Result<Vec<u8>> {
    let look = if split { format!("separatefields,{CROP},{SMALL}") } else { small(m) };
    let read = |hw: &[&str]| -> Result<Vec<u8>> {
        let mut c = ffmpeg();
        c.args(hw).args(["-threads", "2"]);
        let cut = open_at(&mut c, m, first);
        c.args(["-map", "0:v:0", "-frames:v", &(skip + count).to_string(), "-fps_mode", "passthrough"]);
        c.args(["-vf", &format!("{cut}{look}"), "-f", "rawvideo", "-"]);
        read_all(c, stop)
    };
    let hw = fast(m);
    let mut out = read(hw)?;
    if out.is_empty() && !hw.is_empty() {
        out = read(&[])?;
    }
    out.drain(..(skip as usize * PIX).min(out.len()));
    out.truncate(out.len() / PIX * PIX);
    Ok(out)
}
