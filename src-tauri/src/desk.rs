//! 机の上。入れた本番と元素材、合わせた結果を1か所で持つ。画面は、ここを映すだけ。
use crate::keep::Keep;
use engine::cuts::{self, Take};
use engine::show::{Camera, Show};
use engine::matching::{Found, How, Status, settle, settle_bare};
use engine::media::Media;
use engine::pgm;
use engine::plan::{self, Kind, Plan};
use engine::resolve::{Now, Problem, Sent, Step};
use engine::tools::Stop;
use engine::words::Text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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
    Failed(Text),
    /// ファイルが見つからない
    Gone,
}

impl State {
    pub fn failed(e: engine::trouble::Trouble) -> State {
        match e {
            engine::trouble::Trouble::Say(t) => State::Failed(t),
            e => State::Failed(Text::same(e.to_string())),
        }
    }
}

/// カメラの元素材1本
#[derive(Clone)]
pub struct File {
    pub id: u32,
    pub path: PathBuf,
    pub media: Option<Media>,
    pub state: State,
    pub found: Option<Found>,
    /// 人がずらしたフレーム。後ろへが＋
    pub shift: i64,
    pub used: bool,
    /// カメラや位置を人が決めたので、映像で確かめ直す
    pub check: bool,
}

impl File {
    pub fn new(id: u32, path: PathBuf) -> File {
        File { id, path, media: None, state: State::Reading, found: None, shift: 0, used: true, check: false }
    }
    /// ドライブの再接続と、場所の選び直しで同じ判定を使う
    pub fn reconnect(&mut self, path: PathBuf, got: engine::trouble::Result<Media>) {
        self.path = path;
        match got {
            Ok(m) => {
                if let Some(x) = self.found.as_mut().filter(|x| m.stamp.is_some() && x.media.stamp == m.stamp) {
                    x.media = m.clone();
                    self.state = State::Done;
                } else {
                    (self.found, self.shift, self.check, self.state) = (None, 0, false, State::Waiting);
                }
                self.media = Some(m);
            }
            Err(e) => {
                (self.media, self.found, self.shift, self.check) = (None, None, 0, false);
                self.state = if self.path.is_file() { State::failed(e) } else { State::Gone };
            }
        }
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
    /// ISO収録のまま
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
    /// PGM
    pub air: Vec<Bar>,
}

pub enum Task {
    /// PGM収録の音声を聞いて、合わせる準備をする
    Prepare,
    Place(u32),
    Check(u32),
    /// カットを見つける（PGM収録だけのとき）
    Cuts,
}

/// 見つけたカット。どの素材を、どの位置に置いて見つけたかも覚えておく
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cuts {
    pub key: String,
    pub takes: Vec<Take>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Job {
    /// 準備の間は None
    pub file: Option<u32>,
    pub part: f32,
}

/// 読み取り専用の場所から起動したときの案内
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateAdvice {
    Copy,
    Open,
    Manual,
}

/// 画面に出す困りごと
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Trouble {
    /// 収録フォルダを読めなかった
    Show(Text),
    /// 合わせる準備ができなかった
    Prepare(Text),
    /// カットを見つけている途中で、素材を読めなくなった
    Cuts(Text),
    /// 入れた物の中に、動画が無かった
    Empty,
    /// プロジェクトファイルを開けない、保存できない
    Project(Text),
    Send(Problem),
    Export(Text),
    Audio(Text),
    Update(String),
    /// Macで起動したアプリのあるボリュームが読み取り専用
    #[cfg(target_os = "macos")]
    UpdateReadOnly(UpdateAdvice),
    /// 新しいバージョンは無い。いまのバージョンの番号
    Newest(String),
}

#[derive(Clone, Default, Serialize)]
pub struct Update {
    /// ボタンに出したバージョンのURLと署名。画面には渡さない。
    #[serde(skip)]
    pub pending: Option<Arc<tauri_plugin_updater::Update>>,
    /// 起動時の確認中に、人がメニューからも確かめた場合に返事をする
    #[serde(skip)]
    pub asked: bool,
    pub checking: bool,
    pub installing: bool,
    pub version: Option<String>,
    /// 入れ替えている間の進み具合
    pub part: Option<f32>,
}

/// 入れられた物
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bring {
    /// PGM収録のファイル。人がそう決めて入れた物だけ
    pub program: Option<PathBuf>,
    pub paths: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Desk {
    /// 本番を入れ替えるたびに増える。古い仕事の答えを捨てるのに使う
    pub generation: u64,
    /// 同じ本番を開いたまま素材が替わったとき、画面に残った絵を取り直すための番号
    pub pictures: u64,
    pub rev: u64,
    pub opening: bool,
    /// ISO収録より先に入れられた元素材。収録が入ったら足す
    pub held: Vec<PathBuf>,
    /// 別の物を開こうとしたが、いまの作業をどうするかを、先に聞く物
    pub ask: Option<Bring>,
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
    /// 見つけたカット。新しい物が後ろ。位置を戻したときに、見つけ直さずに済ませる
    pub cuts: Vec<Cuts>,
    /// カットを見つけている途中の、頭からここまでの分
    pub partial: Option<Vec<Take>>,
    pub davinci: Option<Now>,
    pub looking: bool,
    pub sending: Option<Step>,
    pub send_stop: Stop,
    pub sent: Option<Sent>,
    /// 最後に送ったあとで、内容が変わったか
    pub changed: bool,
    pub trouble: Option<Trouble>,
    pub update: Update,
    /// 開いているプロジェクトファイルと、最後に保存したときの中身
    pub project: Option<PathBuf>,
    pub saved: String,
    /// 取り消すときに戻る所と、やり直すときに進む所
    past: Vec<Vec<File>>,
    future: Vec<Vec<File>>,
    last: Option<(&'static str, u32, Instant)>,
}

impl Desk {
    /// 片付けて、最初の画面に戻す
    pub fn close(&mut self) {
        self.stop.stop();
        self.send_stop.stop();
        *self = Desk {
            generation: self.generation + 1,
            rev: self.rev,
            last_id: self.last_id,
            davinci: self.davinci.take(),
            update: self.update.clone(),
            lanes: Arc::new(Lanes { rev: self.lanes.rev + 1, ..Default::default() }),
            ..Default::default()
        };
    }

    /// 人が手を加える直前に呼ぶ。続けて同じ素材をずらしたときは、まとめて1回にする
    pub fn mark(&mut self, what: &'static str, id: u32) {
        let now = Instant::now();
        let same = what == "nudge" && self.last.is_some_and(|(w, i, t)| w == what && i == id && now - t < Duration::from_millis(1200));
        self.last = Some((what, id, now));
        self.future.clear();
        if !same {
            self.past.push(self.files.clone());
            // 何時間も使い続けても増えすぎないように
            if self.past.len() > 100 {
                self.past.remove(0);
            }
        }
    }
    pub fn can(&self, back: bool) -> bool {
        if back { !self.past.is_empty() } else { !self.future.is_empty() }
    }
    /// 1つ前か、1つ先に戻す
    pub fn step(&mut self, back: bool) {
        let Some(to) = (if back { self.past.pop() } else { self.future.pop() }) else { return };
        let now = std::mem::take(&mut self.files);
        self.files = to
            .into_iter()
            .map(|f| match now.iter().find(|n| n.id == f.id && n.path == f.path) {
                // 取り消す対象は編集だけ。差し替え前の素材や古い同期結果を復活させない。
                Some(n) if n.media.as_ref().and_then(|m| m.stamp) != f.media.as_ref().and_then(|m| m.stamp)
                    => File { used: f.used, ..n.clone() },
                Some(n) if n.state == State::Gone => File { state: State::Gone, ..f },
                Some(n) if f.state == State::Gone => File { used: f.used, ..n.clone() },
                // まだ合わせていなかった素材が、いまは合っているなら、その答えは残す
                Some(n) if matches!(f.state, State::Reading | State::Waiting | State::Working) => File { shift: f.shift, used: f.used, ..n.clone() },
                Some(_) => f,
                // 削除・再リンクの取り消しで戻ったファイルは、再確認の後に使う。
                None if f.state == State::Done && f.media.is_some() => File { state: State::Gone, ..f },
                None if matches!(f.state, State::Reading | State::Waiting | State::Working) => File { state: State::Waiting, media: None, ..f },
                None => f,
            })
            .collect();
        if back { self.future.push(now) } else { self.past.push(now) }
        self.pictures += 1;
        self.last = None;
        self.paused = false;
        self.stop.again();
        self.rebuild();
    }

    /// 保存する中身。前に保存したときと比べて、変わったかを見る
    pub fn essence(&self) -> String {
        let of = |f: &File| f.found.as_ref().map(|x| format!("{:?} {:.5} {:.8} {:?} {:?}", x.camera, x.lag, x.slope, x.status, x.how)).unwrap_or_default();
        self.files.iter().map(|f| format!("{}|{}|{}|{}\n", f.path.display(), f.used, f.shift, of(f))).collect()
    }

    /// 保存したあとで、プロジェクトの中身が変わったか。ファイルにしていない間は、控えがあるので聞かない
    pub fn dirty(&self) -> bool {
        self.project.is_some() && self.essence() != self.saved
    }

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
        if let Some(f) = self.files.iter().find(|f| f.state == State::Waiting && f.used) {
            return Some(Task::Place(f.id));
        }
        self.uncut().map(|_| Task::Cuts)
    }

    /// カットを見つける手がかりになる素材。位置の決まった物だけ
    pub fn sure(&self) -> Vec<Found> {
        let fps = self.show.as_ref().map_or(1.0, |s| s.fps());
        self.files.iter().filter(|f| f.used && f.matched()).filter_map(|f| f.place(fps)).collect()
    }

    /// いまの素材の置き方で、まだカットを見つけていなければ、その置き方
    pub fn uncut(&self) -> Option<String> {
        if !self.show.as_ref().is_some_and(|s| s.bare()) || self.files.iter().any(|f| f.used && (f.check || matches!(f.state, State::Reading | State::Waiting | State::Working))) {
            return None;
        }
        let sure = self.sure();
        let key = cuts::key(&sure);
        (!sure.is_empty() && self.cuts.iter().all(|c| c.key != key)).then_some(key)
    }

    /// PGM収録だけのとき。カメラの番号と、見つけたカットを、本番の形に入れる
    fn shape(&mut self, show: Arc<Show>) -> Arc<Show> {
        let mut show = Show::clone(&show);
        pgm::number(&mut self.files.iter_mut().filter(|f| f.state == State::Done).filter_map(|f| f.found.as_mut()).collect::<Vec<_>>());
        let on = |f: &&File| f.used && f.state == State::Done;
        show.cameras = self.files.iter().filter(on).filter_map(|f| f.found.as_ref()?.camera).map(|c| (c, Camera { name: format!("Camera {c}"), ..Default::default() })).collect();
        for cam in show.cameras.keys() {
            let mut group: Vec<&mut Found> = self.files.iter_mut().filter(|f| f.state == State::Done && f.used).filter_map(|f| f.found.as_mut()).filter(|f| f.camera == Some(*cam)).collect();
            settle_bare(&mut group, show.fps());
        }
        let key = cuts::key(&self.sure());
        let takes = self.cuts.iter().find(|c| c.key == key).map(|c| &c.takes).or(self.partial.as_ref()).filter(|_| !key.is_empty());
        let camera = |p: &std::path::Path| self.files.iter().filter(on).find(|f| f.path == p && f.matched()).and_then(|f| f.found.as_ref()?.camera);
        let takes = takes.cloned().unwrap_or_default();
        show.cut(&takes, camera);
        Arc::new(show)
    }

    /// 同じカメラの素材をまとめて仕上げ、タイムラインの設計図を作り直す
    pub fn rebuild(&mut self) {
        let Some(mut show) = self.show.clone() else {
            self.plan = None;
            self.lanes = Arc::default();
            return;
        };
        let fps = show.fps();
        if show.bare() {
            show = self.shape(show);
            self.show = Some(show.clone());
        } else {
            self.settle(&show);
        }
        let live: Vec<(u32, Found)> = self.files.iter().filter(|f| f.state == State::Done && f.used).filter_map(|f| Some((f.id, f.place(fps)?))).collect();
        let plan = plan::build(&show, &live.iter().map(|(_, f)| f).collect::<Vec<_>>());
        self.lanes = Arc::new(lanes(&show, &plan, &self.files, &live, self.lanes.rev + 1));
        if self.plan.as_ref().is_none_or(|p| p.angles != plan.angles || p.cuts != plan.cuts) {
            self.changed = true;
        }
        self.plan = Some(Arc::new(plan));
        self.keep.save(&self.files, &self.cuts);
    }

    fn settle(&mut self, show: &Show) {
        let fps = show.fps();
        for cam in show.cameras.keys() {
            let mut group: Vec<&mut Found> = self.files.iter_mut().filter(|f| f.state == State::Done && f.used).filter_map(|f| f.found.as_mut()).filter(|f| f.camera == Some(*cam)).collect();
            settle(&mut group, fps);
        }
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
    let bare = show.bare();
    for &cam in show.cameras.keys() {
        let mut bars: Vec<Bar> = vec![];
        for p in plan.angles.get(&cam).into_iter().flat_map(|a| &a.pieces) {
            let (fill, file) = if p.kind == Kind::Original { (Fill::Original, id(&p.path)) } else { (Fill::Live, None) };
            match bars.last_mut() {
                Some(l) if l.b == p.start && l.fill == fill && l.file == file => l.b = p.end,
                _ => bars.push(Bar { a: p.start, b: p.end, fill, file }),
            }
        }
        for (n, f) in live.iter().filter(|(_, f)| f.status == Status::Undecided && f.camera == Some(cam)) {
            let (a, b) = span(f, show);
            if bare {
                // ISO収録の帯が無いので、仮の位置にそのまま置く
                let (a, b) = (a.max(0), b.min(show.total));
                if a < b && bars.iter().all(|x| x.b <= a || b <= x.a) {
                    bars.push(Bar { a, b, fill: Fill::Undecided, file: Some(*n) });
                    bars.sort_by_key(|x| x.a);
                }
                continue;
            }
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

/// 元素材が、本番のどのフレームからどのフレームまでに当たるか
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
    /// 更新中は再起動後に残らない編集を受け付けない。進捗や裏の仕事の通知は続ける。
    pub fn edit(&self, f: impl FnOnce(&mut Desk)) {
        self.change(|d| {
            if !d.update.installing { f(d) }
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn desk() -> Desk {
        let mut d = Desk { last_id: 2, ..Default::default() };
        d.files = vec![File::new(1, "/a/C0001.MP4".into()), File::new(2, "/a/C0002.MP4".into())];
        d.files.iter_mut().for_each(|f| f.state = State::Done);
        d
    }
    /// 素材をずらす。画面から頼まれたときと同じ順に呼ぶ
    fn nudge(d: &mut Desk, id: u32, by: i64) {
        d.mark("nudge", id);
        d.file_mut(id).unwrap().shift += by;
    }

    #[test]
    fn 更新が終わるまで編集を受け付けない() {
        let app = Shared::new();
        app.change(|d| { *d = desk(); d.update.installing = true; });
        app.edit(|d| nudge(d, 1, 2));
        assert_eq!(app.look().file(1).unwrap().shift, 0);
        app.change(|d| d.update.installing = false);
        app.edit(|d| nudge(d, 1, 2));
        assert_eq!(app.look().file(1).unwrap().shift, 2);
    }

    #[test]
    fn 取り消すと戻り_やり直すと進む() {
        let mut d = desk();
        d.mark("remove", 1);
        d.files.retain(|f| f.id != 1);
        d.mark("use", 2);
        d.file_mut(2).unwrap().used = false;
        assert!(d.can(true) && !d.can(false));
        d.step(true);
        assert!(d.file(2).unwrap().used && d.file(1).is_none());
        d.step(true);
        assert_eq!(d.files.iter().map(|f| f.id).collect::<Vec<_>>(), [1, 2]);
        assert!(!d.can(true));
        d.step(false);
        assert!(d.file(1).is_none());
        // 戻したあとで別のことをしたら、その先はもう無い
        nudge(&mut d, 2, 1);
        assert!(!d.can(false));
    }

    #[test]
    fn 続けてずらした分は_1回で取り消せる() {
        let mut d = desk();
        (0..5).for_each(|_| nudge(&mut d, 1, 1));
        nudge(&mut d, 2, 3);
        d.step(true);
        assert_eq!((d.file(1).unwrap().shift, d.file(2).unwrap().shift), (5, 0));
        d.step(true);
        assert_eq!(d.file(1).unwrap().shift, 0);
        assert!(!d.can(true));
    }

    #[test]
    fn 取り消しても_合わせ終わった答えは捨てない() {
        let mut d = desk();
        d.file_mut(1).unwrap().state = State::Waiting;
        d.mark("use", 2);
        d.file_mut(2).unwrap().used = false;
        // 取り消す前に、1本目を合わせ終えた
        d.file_mut(1).unwrap().state = State::Done;
        d.step(true);
        assert_eq!(d.file(1).unwrap().state, State::Done);
    }
}
