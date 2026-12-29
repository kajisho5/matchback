//! 画面に渡す形。机の中身を、画面がそのまま映せる言葉に直す。
use crate::desk::{Desk, File, Job, State, Trouble, Update, span};
use engine::matching::{How, Status};
use engine::resolve::{Now, Sent, Step};
use engine::words::Text;
use serde::Serialize;

#[derive(Serialize)]
pub struct View {
    pub rev: u64,
    pub opening: bool,
    /// 先に預かっている元素材の数
    pub held: usize,
    /// 別の物を開く前に、いまの作業をどうするかを聞く
    pub ask: bool,
    pub show: Option<ShowView>,
    pub files: Vec<FileView>,
    /// 帯の一覧の番号。変わったら取り直す
    pub lanes: u64,
    pub job: Option<Job>,
    pub paused: bool,
    /// PGM収録の音声を聞き終えた
    pub ready: bool,
    /// カットをまだ見つけ終えていない（PGM収録だけのとき）
    pub cutting: bool,
    pub davinci: Option<Now>,
    pub sending: Option<Step>,
    pub sent: Option<Sent>,
    pub changed: bool,
    pub trouble: Option<Trouble>,
    pub update: Update,
    pub project: Option<ProjectView>,
    /// 取り消せるか、やり直せるか
    pub undo: bool,
    pub redo: bool,
}

#[derive(Serialize)]
pub struct ProjectView {
    pub path: String,
    /// 保存したあとで、中身が変わったか
    pub dirty: bool,
}

#[derive(Serialize)]
pub struct ShowView {
    pub generation: u64,
    pub pictures: u64,
    pub name: String,
    pub root: String,
    pub num: i64,
    pub den: i64,
    pub drop: bool,
    /// ISO収録が無く、PGM収録だけを手がかりにしている
    pub bare: bool,
    /// 頭のタイムコード（フレーム）
    pub origin: i64,
    pub total: i64,
    pub width: u32,
    pub height: u32,
    pub cameras: Vec<CameraView>,
    /// カットの始まりと、そこでPGMに出るカメラ（カメラ以外なら None）
    pub cuts: Vec<i64>,
    pub shots: Vec<Option<u32>>,
    /// PGMの音声があるか
    pub sound: bool,
    /// 同期した元素材から音声を渡せるカメラの台数
    pub audio_cameras: usize,
    pub wav_cameras: usize,
    pub iso_cameras: usize,
    pub notes: Vec<Text>,
}

#[derive(Serialize)]
pub struct CameraView {
    pub n: u32,
    pub name: String,
}

#[derive(Serialize)]
pub struct FileView {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub camera: Option<u32>,
    pub state: &'static str,
    pub note: Text,
    pub used: bool,
    pub info: Option<Info>,
    /// 本番のどのフレームから、どのフレームまでか
    pub span: Option<(i64, i64)>,
    pub shift: i64,
    /// 映像で確かめた所の数と、いちばん大きい外れ（フレーム）
    pub points: usize,
    pub worst: Option<f64>,
    /// カメラの時計が、1時間で何秒ずれるか。＋は進む
    pub drift: Option<f64>,
    /// 1フレーム詰めて合わせ直した所。(映っていない間, 映っている間)
    pub slips: (usize, usize),
    /// 前の素材と重なっていて使わなかったフレーム数
    pub overlap: i64,
}

#[derive(Serialize)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub num: i64,
    pub den: i64,
    pub seconds: f64,
    pub sound: bool,
    pub uneven: bool,
    pub interlaced: bool,
    pub tc: Option<String>,
}

pub fn view(d: &Desk) -> View {
    let (sound, audio_cameras) = d.plan.as_deref().map(engine::export::Audio::sources).unwrap_or_default();
    let show = d.show.as_ref().map(|s| ShowView {
        generation: d.generation,
        pictures: d.pictures,
        name: s.name.clone(),
        root: s.root.to_string_lossy().into_owned(),
        num: s.clock.rate.num,
        den: s.clock.rate.den,
        drop: s.clock.drop,
        bare: s.bare(),
        origin: s.origin,
        total: s.total,
        width: s.size().0,
        height: s.size().1,
        cameras: s.cameras.iter().map(|(n, c)| CameraView { n: *n, name: c.name.clone() }).collect(),
        cuts: d.plan.as_ref().map(|p| p.cuts.iter().map(|c| c.start).collect()).unwrap_or_default(),
        shots: d.plan.as_ref().map(|p| p.cuts.iter().map(|c| c.angle.filter(|a| *a != p.program)).collect()).unwrap_or_default(),
        sound, audio_cameras,
        wav_cameras: d.plan.as_ref().map_or(0, |p| p.wav_audio.len()),
        iso_cameras: d.plan.as_ref().map_or(0, |p| p.iso_audio.len()),
        notes: s.notes.clone(),
    });
    View {
        rev: d.rev,
        opening: d.opening,
        held: d.held.len(),
        ask: d.ask.is_some(),
        show,
        files: d.files.iter().map(|f| file(d, f)).collect(),
        lanes: d.lanes.rev,
        job: d.job,
        paused: d.paused,
        ready: d.ready,
        cutting: d.uncut().is_some(),
        davinci: d.davinci.clone(),
        sending: d.sending,
        sent: d.sent.clone(),
        changed: d.changed,
        trouble: d.trouble.clone(),
        update: d.update.clone(),
        project: d.project.as_ref().map(|p| ProjectView { path: p.to_string_lossy().into_owned(), dirty: d.dirty() }),
        undo: d.can(true),
        redo: d.can(false),
    }
}

fn file(d: &Desk, f: &File) -> FileView {
    let placed = d.show.as_ref().and_then(|s| Some((f.place(s.fps())?, s)));
    let found = f.found.as_ref();
    let state = match &f.state {
        State::Reading => "reading",
        State::Waiting => "waiting",
        State::Working => "working",
        State::Failed(_) => "failed",
        State::Gone => "gone",
        State::Done => match found.map(|x| (x.status, x.how)) {
            Some((Status::Matched, How::Hand)) => "hand",
            Some((Status::Matched, _)) => "matched",
            _ => "undecided",
        },
    };
    let plan = d.plan.as_ref();
    let slips = plan.map_or((0, 0), |p| {
        let mine = |at: i64| placed.as_ref().is_some_and(|(x, s)| { let (a, b) = span(x, s); a <= at && at < b });
        let all: Vec<bool> = p.slips.iter().filter(|x| Some(x.camera) == found.and_then(|x| x.camera) && mine(x.at)).map(|x| x.seen).collect();
        (all.iter().filter(|s| !**s).count(), all.iter().filter(|s| **s).count())
    });
    FileView {
        id: f.id,
        name: f.name(),
        path: f.path.to_string_lossy().into_owned(),
        camera: found.and_then(|x| x.camera),
        state,
        note: match &f.state {
            State::Failed(s) => s.clone(),
            _ => found.map(|x| x.note.clone()).unwrap_or_default(),
        },
        used: f.used,
        info: f.media.as_ref().map(|m| Info { width: m.size.0, height: m.size.1, num: m.rate.num, den: m.rate.den, seconds: m.seconds, sound: m.channels() > 0, uneven: m.uneven, interlaced: m.field.is_some(), tc: m.tc.clone() }),
        span: placed.as_ref().map(|(x, s)| span(x, s)),
        shift: f.shift,
        points: found.map_or(0, |x| x.hits.len()),
        worst: found.and_then(|x| x.worst),
        drift: found.filter(|x| x.slope != 0.0).map(|x| x.slope * 3600.0),
        slips,
        overlap: plan.map_or(0, |p| p.overlaps.iter().filter(|o| o.0 == f.path).map(|o| o.1).sum()),
    }
}
