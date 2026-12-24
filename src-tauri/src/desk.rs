//! 机の上。入れた本番と元素材、合わせた結果を1か所で持つ。画面は、ここを映すだけ。
use crate::keep::Keep;
use engine::show::Show;
use engine::matching::{Found, How, Status, settle};
use engine::media::Media;
use engine::plan::{self, Kind, Plan};
use engine::resolve::{Now, Problem, Sent, Step};
use engine::tools::Stop;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// 中身を読んでいる
    Reading,
    /// 順番待ち
    Waiting,
    /// 合わせている
    Working,
    /// 終わった。合ったか、決められないかは found にある
    Done,
    /// 使えない。その理由
    Failed(String),
    /// ファイルが見つからない
    Gone,
}

/// カメラの元素材1本
pub struct File {
    pub id: u32,
    pub path: PathBuf,
    pub media: Option<Media>,
    pub state: State,
    pub found: Option<Found>,
    /// 人がずらしたコマ。後ろへが＋
    pub shift: i64,
    pub used: bool,
    /// カメラや位置を人が決めたので、絵で確かめ直す
    pub check: bool,
}

impl File {
    pub fn new(id: u32, path: PathBuf) -> File {
        File { id, path, media: None, state: State::Reading, found: None, shift: 0, used: true, check: false }
    }
    pub fn name(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// 人がずらしたぶんも入れた、いまの位置
    pub fn place(&self, fps: f64) -> Option<Found> {
        let mut f = self.found.clone()?;
        f.lag -= self.shift as f64 / fps;
        Some(f)
    }
    pub fn matched(&self) -> bool {
        self.state == State::Done && self.found.as_ref().is_some_and(|f| f.status == Status::Matched)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    /// 元素材
    Original,
    /// スイッチャーの収録のまま
    Live,
    /// 位置が決まっていない元素材
    Undecided,
}

/// タイムラインに描く帯1つ
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bar {
    pub a: i64,
    pub b: i64,
    pub fill: Fill,
    pub file: Option<u32>,
}

#[derive(Default, Serialize)]
pub struct Lanes {
    pub rev: u64,
    /// カメラごとの段
    pub cameras: BTreeMap<u32, Vec<Bar>>,
    /// 本線
    pub air: Vec<Bar>,
}

pub enum Task {
    /// 収録の本線の音を聞いて、合わせる準備をする
    Prepare,
    Place(u32),
    Check(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Job {
    /// 準備の間は None
    pub file: Option<u32>,
    pub part: f32,
}

/// 画面に出す困りごと
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Trouble {
    /// 収録フォルダを読めなかった
    Show(String),
    /// 合わせる準備ができなかった
    Prepare(String),
    Send(Problem),
    Export(String),
    Update(String),
    /// 新しいバージョンは無い。いまのバージョンの番号
    Newest(String),
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Update {
    pub version: Option<String>,
    /// 入れ替えている間の進み具合
    pub part: Option<f32>,
}

#[derive(Default)]
pub struct Desk {
    /// 本番を入れ替えるたびに増える。古い仕事の答えを捨てるのに使う
    pub generation: u64,
    pub rev: u64,
    pub opening: bool,
    /// スイッチャーの収録より先に入れられた元素材。収録が入ったら足す
    pub held: Vec<PathBuf>,
    pub show: Option<Arc<Show>>,
    pub keep: Keep,
    pub stop: Stop,
    pub paused: bool,
    pub ready: bool,
    pub job: Option<Job>,
    pub wave: Arc<Vec<u8>>,
    pub files: Vec<File>,
    pub last_id: u32,
    pub plan: Option<Arc<Plan>>,
    pub lanes: Arc<Lanes>,
    pub davinci: Option<Now>,
    pub looking: bool,
    pub sending: Option<Step>,
    pub send_stop: Stop,
    pub sent: Option<Sent>,
    /// 最後に送ったあとで、内容が変わったか
    pub changed: bool,
    pub trouble: Option<Trouble>,
    pub update: Update,
}

impl Desk {
    pub fn new_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }
    pub fn file(&self, id: u32) -> Option<&File> {
        self.files.iter().find(|f| f.id == id)
    }
    pub fn file_mut(&mut self, id: u32) -> Option<&mut File> {
        self.files.iter_mut().find(|f| f.id == id)
    }

    pub fn next(&self) -> Option<Task> {
        if self.show.is_none() || self.paused {
            return None;
        }
        if !self.ready {
            return Some(Task::Prepare);
        }
        if let Some(f) = self.files.iter().find(|f| f.check && f.state == State::Done) {
            return Some(Task::Check(f.id));
        }
        self.files.iter().find(|f| f.state == State::Waiting && f.used).map(|f| Task::Place(f.id))
    }

    /// 同じカメラの素材をまとめて仕上げ、タイムラインの設計図を作り直す
    pub fn rebuild(&mut self) {
        let Some(show) = self.show.clone() else {
            self.plan = None;
            self.lanes = Arc::default();
            return;
        };
        let fps = show.fps();
        for cam in show.cameras.keys() {
            let mut group: Vec<&mut Found> = self.files.iter_mut().filter(|f| f.state == State::Done && f.used).filter_map(|f| f.found.as_mut()).filter(|f| f.camera == Some(*cam)).collect();
            settle(&mut group, fps);
        }
        let live: Vec<(u32, Found)> = self.files.iter().filter(|f| f.state == State::Done && f.used).filter_map(|f| Some((f.id, f.place(fps)?))).collect();
        let plan = plan::build(&show, &live.iter().map(|(_, f)| f).collect::<Vec<_>>());
        self.lanes = Arc::new(lanes(&show, &plan, &self.files, &live, self.lanes.rev + 1));
        if self.plan.as_ref().is_none_or(|p| p.angles != plan.angles) {
            self.changed = true;
        }
        self.plan = Some(Arc::new(plan));
        self.keep.save(&self.files);
    }

    /// 同じカメラで分かっている、時計の進み方
    pub fn slope(&self, cam: u32) -> f64 {
        self.files.iter().filter(|f| f.matched()).filter_map(|f| f.found.as_ref()).filter(|f| f.camera == Some(cam) && f.how != How::Hand).map(|f| f.slope).next().unwrap_or(0.0)
    }
}

/// 帯の一覧。同じ素材が続く所は1本にまとめ、位置の決まっていない素材は仮の位置に置く。
fn lanes(show: &Show, plan: &Plan, files: &[File], live: &[(u32, Found)], rev: u64) -> Lanes {
    let id = |p: &PathBuf| files.iter().find(|f| &f.path == p).map(|f| f.id);
    let mut out = Lanes { rev, ..Default::default() };
    for (&cam, c) in plan.angles.iter().filter(|(c, _)| **c != plan.program) {
        let mut bars: Vec<Bar> = vec![];
        for p in &c.pieces {
            let (fill, file) = if p.kind == Kind::Original { (Fill::Original, id(&p.path)) } else { (Fill::Live, None) };
            match bars.last_mut() {
                Some(l) if l.b == p.start && l.fill == fill && l.file == file => l.b = p.end,
                _ => bars.push(Bar { a: p.start, b: p.end, fill, file }),
            }
        }
        for (n, f) in live.iter().filter(|(_, f)| f.status == Status::Undecided && f.camera == Some(cam)) {
            let (a, b) = span(f, show);
            bars = bars
                .into_iter()
                .flat_map(|x| {
                    let (lo, hi) = (a.max(x.a), b.min(x.b));
                    if x.fill != Fill::Live || lo >= hi {
                        return vec![x];
                    }
                    let part = |a, b, fill, file| (b > a).then_some(Bar { a, b, fill, file });
                    [part(x.a, lo, Fill::Live, None), part(lo, hi, Fill::Undecided, Some(*n)), part(hi, x.b, Fill::Live, None)].into_iter().flatten().collect()
                })
                .collect();
        }
        out.cameras.insert(cam, bars);
    }
    for c in &plan.cuts {
        let own = c.angle.and_then(|a| out.cameras.get(&a));
        let parts: Vec<Bar> = match own {
            Some(bars) => bars.iter().filter(|b| b.b > c.start && b.a < c.end).map(|b| Bar { a: b.a.max(c.start), b: b.b.min(c.end), ..b.clone() }).collect(),
            None if c.angle.is_some() => vec![Bar { a: c.start, b: c.end, fill: Fill::Live, file: None }],
            None => vec![],
        };
        for p in parts {
            match out.air.last_mut() {
                Some(l) if l.b == p.a && l.fill == p.fill => l.b = p.b,
                _ => out.air.push(Bar { file: None, ..p }),
            }
        }
    }
    out
}

/// 元素材が、本番のどのコマからどのコマまでに当たるか
pub fn span(f: &Found, show: &Show) -> (i64, i64) {
    let a = f.begins(show.fps());
    let n = f.media.seconds / (1.0 + f.slope) * show.fps();
    (a.round() as i64, (a + n).round() as i64)
}

/// 机と、変わったことを知らせる鈴
pub struct Shared {
    desk: Mutex<Desk>,
    bell: Condvar,
}

impl Shared {
    pub fn new() -> Arc<Shared> {
        Arc::new(Shared { desk: Mutex::default(), bell: Condvar::new() })
    }
    pub fn look(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// 中身を変えて、画面と仕事係に知らせる
    pub fn change<R>(&self, f: impl FnOnce(&mut Desk) -> R) -> R {
        let mut d = self.look();
        let r = f(&mut d);
        d.rev += 1;
        drop(d);
        self.bell.notify_all();
        r
    }
    /// 答えが出るまで、変わるたびに見直しながら待つ
    pub fn wait<R>(&self, mut f: impl FnMut(&mut Desk) -> Option<R>) -> R {
        let mut d = self.look();
        loop {
            if let Some(r) = f(&mut d) {
                return r;
            }
            d = self.bell.wait(d).unwrap_or_else(|e| e.into_inner());
        }
    }
}
