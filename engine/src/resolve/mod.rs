//! DaVinci Resolve Studio に、できたタイムラインを直接送る係。
//!
//! DaVinciに付いてくる fuscript という小さなプログラムに命令を渡す。追加で入れてもらう物は無い。
//! どんな状態のときに何が返ってくるかは、実機で1つずつ調べた（docs/DAVINCI.md）。
mod system;

use crate::show::Show;
use crate::text;
use crate::export::{Audio, Layout, fcpxml};
use crate::media::Media;
use crate::plan::Plan;
use crate::timecode::Rate;
use crate::tools::{Running, Stop, command};
use crate::words::{Text, names};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use system::to_front;

/// いまのDaVinci
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Now {
    /// 入っていない
    Missing,
    /// 閉じている
    Closed,
    /// 動いているが、返事が無い（起動の途中か、外からの指示を受け付けない設定）
    Silent,
    /// 話せる
    Open {
        version: String,
        /// 足せるプロジェクトが開いていれば、その名前。保存していない無題なら空文字
        project: Option<String>,
        fps: String,
        rendering: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum To {
    /// いま開いているプロジェクトに足す
    Open,
    /// 新しいプロジェクトを作る
    New,
}

/// 送っている間のようす
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// DaVinciを開いている
    Opening,
    /// 書き出しが終わるのを待っている
    Rendering,
    /// 設定などの画面が閉じるのを待っている
    Window,
    /// 素材をDaVinciに確かめてもらっている
    Asking,
    /// 素材確認の本数。タイムラインの読み込みは含まない。
    Checking { done: usize, total: usize },
    /// 読み込んでいる
    Loading,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    pub project: String,
    pub timeline: String,
    #[serde(default)]
    pub audio_warning: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Problem {
    Cancelled,
    /// DaVinciが見つからない
    Missing,
    /// 外からの指示を受け付けない設定か、無料のDaVinci
    Refused,
    /// 待っている間に閉じたか、落ちた
    Quit,
    /// 起動か終了の途中のまま進まない
    Stuck,
    /// 開いているプロジェクトが変わった
    Changed { now: String },
    /// 保存していない無題のプロジェクトがあり、切り替えると消えるかもしれない
    Unsaved,
    /// 開いているプロジェクトを保存できなかった
    CannotSave { project: String },
    /// DaVinciが開けない素材
    CannotOpen { files: Vec<String> },
    /// 読み込みに失敗した
    Failed { project: String, detail: Text },
}

type Answer = Vec<Vec<String>>;

struct Talk {
    fuscript: PathBuf,
    desk: PathBuf,
}

fn lua(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' | b'\\' => {
                o.push('\\');
                o.push(b as char);
            }
            0..=31 | 127..=255 => o.push_str(&format!("\\{b:03}")),
            _ => o.push(b as char),
        }
    }
    o + "\""
}

/// DaVinciに渡す場所の書き方。Windowsでも / で書く
fn place(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    s.strip_prefix("//?/UNC/").map(|x| format!("//{x}")).unwrap_or_else(|| s.strip_prefix("//?/").unwrap_or(&s).to_string())
}

impl Talk {
    fn new(desk: &Path) -> Option<Talk> {
        let fuscript = system::fuscript()?;
        // DaVinciは別の場所で動いているので、途中からの書き方（相対パス）では見つけてもらえない
        let desk = std::path::absolute(desk).ok()?;
        std::fs::create_dir_all(&desk).ok()?;
        Some(Talk { fuscript, desk })
    }

    /// 命令を渡して、返ってきた行を集める。
    ///
    /// `progress` は確認できた本数が変わるたびに呼ぶ。`tidy` は、途中で切ると作りかけが残る命令。
    /// やめるときは合図のファイルを置いて、DaVinciの側で片付けて終わるのを待つ。
    fn ask(&self, with: &str, body: &str, limit: Duration, stop: &Stop, tidy: bool, progress: &dyn Fn(usize)) -> Result<Answer, Problem> {
        let (file, flag) = (self.desk.join("ask.lua"), self.desk.join("stop"));
        let _ = std::fs::remove_file(&flag);
        let text = format!("local A = {{ stop = {}, {with} }}\n{}\n{body}", lua(&place(&flag)), include_str!("common.lua"));
        let bad = |e: String| Problem::Failed { project: String::new(), detail: Text::same(e) };
        std::fs::write(&file, text).map_err(|e| bad(e.to_string()))?;
        let mut c = command(&self.fuscript);
        c.args(["-l", "lua"]).arg(&file);
        let mut run = Running::start(c).map_err(|e| bad(e.to_string()))?;
        let pipe = BufReader::new(run.take_out());
        let (tx, rx) = std::sync::mpsc::channel();
        let read = std::thread::spawn(move || read_answer(pipe, |n| { let _ = tx.send(n); }));
        let t = Instant::now();
        let mut asked = None;
        while !read.is_finished() {
            if stop.stopped() {
                if !tidy || asked.is_some_and(|a: Instant| a.elapsed() > Duration::from_secs(20)) {
                    return Err(Problem::Cancelled);
                }
                if asked.is_none() {
                    let _ = std::fs::write(&flag, "");
                    asked = Some(Instant::now());
                }
            }
            if let Some(n) = rx.try_iter().last() {
                progress(n);
            }
            if t.elapsed() > limit {
                return Ok(vec![vec!["silent".into()]]);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut out = read.join().unwrap_or_default();
        // 短い応答や途中終了では、最後の通知より先に読み取りが終わることがある。
        if let Some(n) = rx.try_iter().last() {
            progress(n);
        }
        let said = run.said();
        if !said.is_empty() {
            out.push(vec!["error".into(), said]);
        }
        Ok(out)
    }
}

/// 返事を最後まで集めながら、完了した素材の番号を先に画面へ返す。
fn read_answer(mut pipe: impl BufRead, mut progress: impl FnMut(usize)) -> Answer {
    let mut line = Vec::new();
    let mut answer = Vec::new();
    while let Ok(1..) = pipe.read_until(b'\n', &mut line) {
        for fields in read_lines(&line) {
            if matches!(fields[0].as_str(), "checking" | "clip") {
                if let Some(n) = fields.get(1).and_then(|s| s.parse().ok()) { progress(n) }
            }
            answer.push(fields);
        }
        line.clear();
    }
    answer
}

/// 「@@名前<TAB>値…」の行だけを拾う。ほかの行は、DaVinciが勝手に出すお知らせ
fn read_lines(raw: &[u8]) -> Answer {
    String::from_utf8_lossy(raw).lines().filter_map(|l| l.trim_end_matches('\r').strip_prefix("@@").map(|l| l.split('\t').map(String::from).collect())).collect()
}

/// 返事の1行。足りない項目は空文字として読む
struct Line<'a>(&'a [String]);

impl Line<'_> {
    fn at(&self, i: usize) -> &str {
        self.0.get(i).map_or("", String::as_str)
    }
}

fn get<'a>(a: &'a Answer, k: &str) -> Option<Line<'a>> {
    a.iter().find(|l| l[0] == k).map(|l| Line(&l[1..]))
}

/// いまのDaVinciのようすを見る。`desk` は命令を書く作業用のフォルダ。
pub fn look(desk: &Path) -> Now {
    // 自動確認の命令で、同時に始まった送信の命令や中止の合図を上書きしない。
    let Some(talk) = Talk::new(&desk.join("look")) else { return Now::Missing };
    if system::running().is_none() {
        return Now::Closed;
    }
    if !system::ready() {
        return Now::Silent;
    }
    let Ok(a) = talk.ask("", include_str!("look.lua"), Duration::from_secs(10), &Stop::default(), false, &|_| {}) else { return Now::Silent };
    let Some(p) = get(&a, "project") else { return Now::Silent };
    Now::Open {
        version: get(&a, "product").map(|v| v.at(1).to_string()).unwrap_or_default(),
        project: match p.at(0) {
            "named" => Some(p.at(1).to_string()),
            "unsaved" => Some(String::new()),
            _ => None,
        },
        fps: p.at(2).to_string(),
        rendering: get(&a, "rendering").is_some_and(|v| v.at(0) == "true"),
    }
}

pub struct Order<'a> {
    pub show: &'a Show,
    pub plan: &'a Plan,
    pub audio: Audio,
    pub layout: Layout,
    pub to: To,
    /// 画面に出していた送り先の名前。変わっていたら止める
    pub expect: Option<String>,
    /// 編集ソフトの中に残る名前を英語にするか
    pub en: bool,
    pub desk: &'a Path,
}

/// 送る。DaVinciが閉じていれば開き、手がふさがっていれば待つ。
pub fn send(o: &Order, tell: &dyn Fn(Step), stop: &Stop) -> Result<Sent, Problem> {
    let talk = Talk::new(o.desk).ok_or(Problem::Missing)?;
    let wait = |ms: u64| -> Result<(), Problem> {
        for _ in 0..ms / 50 {
            if stop.stopped() {
                return Err(Problem::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    };

    // 1. 閉じていれば開いて、話せるようになるまで待つ
    let (mut opened, mut t) = (false, Instant::now());
    // 話せる返事が続き始めた時刻と、落ちた案内が出始めた時刻
    let (mut calm, mut down) = (None, None);
    let to = loop {
        let Some(age) = system::running() else {
            // 閉じている最中に頼まれたときも、閉じ終わってから開き直す
            if !opened {
                tell(Step::Opening);
                system::launch().map_err(|_| Problem::Missing)?;
                (opened, t) = (true, Instant::now());
            } else if t.elapsed() > Duration::from_secs(15) {
                return Err(Problem::Quit);
            }
            (calm, down) = (None, None);
            wait(1000)?;
            continue;
        };
        if system::crashed() {
            if down.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(5) {
                return Err(Problem::Quit);
            }
        } else {
            down = None;
        }
        // 起動の途中に話しかけると落ちるので、画面が出るまでは待つだけにする
        let mut so_far = None;
        if system::ready() {
            let a = talk.ask("", include_str!("look.lua"), Duration::from_secs(20), stop, false, &|_| {})?;
            if let Some(p) = get(&a, "project") {
                // 起動の途中でも返事は来る。そのときは、何も無い無題のプロジェクトとページの名前が返る
                let blank = matches!(p.at(0), "none" | "empty");
                let page = get(&a, "page").is_some_and(|v| !v.at(0).is_empty());
                let young = age < Duration::from_secs(60);
                if !(blank && page && young) {
                    let since = *calm.get_or_insert_with(Instant::now);
                    // 開いた直後は、同じ返事が続くことを確かめてから進む
                    if !young || since.elapsed() >= Duration::from_secs(3) {
                        // 開いたばかりのDaVinciには、足す先のプロジェクトが無い
                        break if opened || blank { To::New } else { o.to };
                    }
                    so_far = Some(since);
                }
            }
        }
        calm = so_far;
        // 立ち上がってだいぶ経つのに返事が無いのは、設定で断られているとき
        if (age > Duration::from_secs(120) && t.elapsed() > Duration::from_secs(6)) || t.elapsed() > Duration::from_secs(240) {
            return Err(if system::ready() { Problem::Refused } else { Problem::Stuck });
        }
        tell(Step::Opening);
        wait(1000)?;
    };

    // 2. 送り先を用意して、素材のタイムコードを確かめる。手がふさがっていれば、空くまで待つ
    if let Err(e) = o.audio.check_files(o.plan) {
        return Err(Problem::Failed { project: String::new(), detail: text!(
            "収録音声が変わったか見つかりません。収録を開き直してください。（{e}）",
            "A recording audio file changed or is missing. Reopen the recording. ({e})"
        ) });
    }
    let used: Vec<Media> = o.audio.used(o.plan).into_iter().cloned().collect();
    let files: Vec<String> = used.iter().map(|m| lua(&place(&m.path))).collect();
    let names = names(&o.show.name, o.en);
    let with = format!(
        "new = {}, project = {}, name = {}, expect = {}, files = {{ {} }}",
        to == To::New,
        lua(&o.show.name),
        lua(o.layout.timeline(&names)),
        lua(if to == To::Open { o.expect.as_deref().unwrap_or("") } else { "" }),
        files.join(", ")
    );
    // 手がふさがっている間は「待っている」と出し続け、動き出したら切り替える
    tell(Step::Asking);
    let checked = std::cell::Cell::new(None);
    let ready = loop {
        let a = talk.ask(&with, include_str!("prepare.lua"), Duration::from_secs(600), stop, true, &|done| {
            if !files.is_empty() && done <= files.len() {
                checked.set(Some(done));
                tell(Step::Checking { done, total: files.len() })
            }
        })?;
        if get(&a, "stopped").is_some() {
            return Err(Problem::Cancelled);
        }
        if let Some(p) = get(&a, "changed") {
            return Err(Problem::Changed { now: p.at(0).to_string() });
        }
        if get(&a, "no_project").is_some() {
            return Err(Problem::Changed { now: String::new() });
        }
        if get(&a, "unsaved").is_some() {
            return Err(Problem::Unsaved);
        }
        if let Some(p) = get(&a, "cannot_save") {
            return Err(Problem::CannotSave { project: p.at(0).to_string() });
        }
        if get(&a, "ready").is_some() {
            break a;
        }
        match get(&a, "busy") {
            Some(b) => {
                let step = if b.at(0) == "rendering" { Step::Rendering } else { Step::Window };
                tell(step);
                wait(1500)?;
            }
            None if system::running().is_none() => return Err(Problem::Quit),
            None => {
                let detail = if let Some(error) = get(&a, "error") {
                    Text::same(error.at(0))
                } else if let Some(done) = checked.get() {
                    let total = files.len();
                    text!("素材確認の途中で応答が途切れました（{done}/{total}本）。DaVinciの画面にメッセージが出ていないか確認してください。",
                        "DaVinci stopped responding during media checks ({done}/{total} files). Check DaVinci for a message.")
                } else {
                    text!("送り先の準備中に応答がありませんでした。既存のプロジェクトは削除せず、別名の空のプロジェクトを開いて追加してください。",
                        "No response while preparing the destination. Keep existing projects and add to a new, empty project with a different name.")
                };
                return Err(Problem::Failed { project: get(&a, "project").map(|p| p.at(1).to_string()).unwrap_or_default(), detail });
            }
        }
    };
    let project = get(&ready, "project").map(|p| p.at(1).to_string()).unwrap_or_default();
    let (id, name) = get(&ready, "place").map(|p| (p.at(0).to_string(), p.at(1).to_string())).unwrap_or_default();
    // ここから先でやめるときは、用意した場所を片付ける
    let give_up = |p: Problem| {
        let _ = talk.ask(&format!("place = {}", lua(&id)), include_str!("clean.lua"), Duration::from_secs(30), &Stop::default(), true, &|_| {});
        Err(p)
    };

    // 3. DaVinciの読みに合わせて、タイムラインを書く
    // 返事が欠けた素材を元のタイムコードのまま読み込ませない。
    if id.is_empty() || name.is_empty() || !complete(&ready, used.len()) {
        return give_up(Problem::Failed { project: project.clone(), detail: text!(
            "素材の確認結果がそろわなかったため、読み込みを止めました。",
            "Import stopped because the media check returned incomplete results."
        ) });
    }
    let mut plan = o.plan.clone();
    let mut refused = vec![];
    for l in ready.iter().filter(|l| l[0] == "clip") {
        let Some(m) = l.get(1).and_then(|i| i.parse::<usize>().ok()).and_then(|i| used.get(i.wrapping_sub(1))) else { continue };
        // 音声だけの素材は、読み込めても開始TCが空のことを許す。読み込み失敗（番号だけ）とは区別する。
        if m.wave.is_some() && l.len() >= 5 && l[2].is_empty() { continue }
        let Some(tc) = l.get(2).filter(|t| !t.is_empty()) else {
            refused.push(m.name());
            continue;
        };
        plan.media.insert(m.path.clone(), as_davinci(m, tc, l.get(3).map(String::as_str), l.get(4).map(String::as_str)));
    }
    if stop.stopped() {
        return give_up(Problem::Cancelled);
    }
    if !refused.is_empty() {
        return give_up(Problem::CannotOpen { files: refused });
    }
    let file = talk.desk.join("timeline.fcpxml");
    let bad = |detail: Text| Problem::Failed { project: project.clone(), detail };
    if let Err(e) = std::fs::write(&file, fcpxml::write_layout(o.show, &plan, &name, &names.multicam, o.audio, o.layout)) {
        return give_up(bad(Text::same(e.to_string())));
    }

    // 4. 読み込ませる。途中で切ると中身が欠けるので、ここだけは最後まで待つ
    tell(Step::Loading);
    let with = format!(
        "new = {}, place = {}, name = {}, multicam = {}, file = {}, root = {}, tracks = {}, expect = {}",
        to == To::New,
        lua(&id),
        lua(&name),
        lua(&names.multicam),
        lua(&place(&file)),
        lua(&place(&o.show.root)),
        o.layout == Layout::Tracks,
        lua(&project)
    );
    let a = talk.ask(&with, include_str!("import.lua"), Duration::from_secs(1800), &Stop::default(), true, &|_| {})?;
    if let Some(p) = get(&a, "changed") {
        return Err(Problem::Changed { now: p.at(0).to_string() });
    }
    if get(&a, "done").is_none() {
        if system::running().is_none() {
            return Err(Problem::Quit);
        }
        let why = get(&a, "error").map(|e| Text::same(e.at(0)));
        return Err(bad(why.unwrap_or_else(|| text!("DaVinciが、タイムラインの読み込みを受け付けませんでした。", "DaVinci didn't accept the timeline."))));
    }
    if to == To::New && get(&a, "saved").is_none_or(|s| s.at(0) != "true") {
        return Err(bad(text!("タイムラインを追加しましたが、新規プロジェクトの保存を確認できません。再送する前にDaVinciで保存を確認してください。",
            "Timeline added, but saving the new project was not confirmed. Check the project in DaVinci before sending again.")));
    }
    system::to_front();
    let audio_warning = check_audio(&a, o.audio.track_count(&plan));
    Ok(Sent { project, timeline: name, audio_warning })
}

/// 素材番号は1から始まり、同じ順番で1件ずつ返る。仮に入れた素材が残っていても止める。
fn complete(a: &Answer, total: usize) -> bool {
    get(a, "ready").is_some_and(|s| s.at(0) == "0") &&
        a.iter().filter(|l| l[0] == "clip").map(|l| l.get(1).and_then(|v| v.parse::<usize>().ok())).eq((1..=total).map(Some))
}

/// 音声のある段数だけを比べる。マルチカム内部の状態や実際に鳴るかはここでは分からない。
fn check_audio(a: &Answer, expected: usize) -> Option<Text> {
    if expected == 0 { return None }
    match get(a, "audio_tracks").and_then(|line| line.at(0).parse::<usize>().ok()) {
        Some(n) if n >= expected => None,
        Some(n) => Some(text!(
            "タイムラインを追加しました。音声を{expected}トラック分送りましたが、DaVinciで音声クリップを確認できたのは{n}トラックです。新しいタイムラインの音声を確認してください。",
            "Timeline added. Audio tracks sent: {expected}. Tracks with clips reported by DaVinci: {n}. Check the audio on the new timeline."
        )),
        None => Some(text!(
            "タイムラインを追加しましたが、DaVinciから音声トラックの情報を取得できませんでした。編集前に音声を確認してください。",
            "Timeline added. DaVinci did not report the audio tracks. Check the audio before editing."
        )),
    }
}

/// 素材の頭のタイムコードと速さを、DaVinciの読みにそろえる。食い違ったまま書くと、読み込みが丸ごと失敗する。
fn as_davinci(m: &Media, tc: &str, drop: Option<&str>, fps: Option<&str>) -> Media {
    let mut m = m.clone();
    let drop = tc.contains(';') || drop == Some("1");
    m.tc = Some(if drop { tc.rsplit_once([':', ';']).map_or(tc.to_string(), |(a, b)| format!("{a};{b}")) } else { tc.to_string() });
    if let Some(r) = fps.and_then(Rate::parse) {
        if (r.fps() / m.rate.fps() - 1.0).abs() < 0.002 {
            m.rate = r;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 音声のある段が不足したときだけ知らせる() {
        for (reply, expected, warn) in [("", 0, false), ("", 1, true), ("?", 2, true), ("0", 1, true), ("1", 3, true), ("3", 3, false), ("4", 3, false)] {
            let answer = read_lines(format!("@@audio_tracks\t{reply}\r\n@@done\tproject").as_bytes());
            assert_eq!(check_audio(&answer, expected).is_some(), warn);
        }
    }

    #[test]
    fn 素材確認は返ってきた本数で進めて開始時刻の返事も残す() {
        let raw = b"notice\r\n@@checking\t0\r\n@@clip\t1\t01:00:00:00\t0\n@@clip\t2\n@@ready\t0";
        let mut counts = vec![];
        let answer = read_answer(BufReader::with_capacity(2, &raw[..]), |n| counts.push(n));
        assert_eq!(counts, [0, 1, 2]);
        assert_eq!(answer, read_lines(raw));
        assert_eq!(serde_json::to_string(&Step::Checking { done: 2, total: 4 }).unwrap(), r#"{"checking":{"done":2,"total":4}}"#);
    }

    #[test]
    fn 不完全な素材確認のまま読み込ませない() {
        for (lines, valid) in [
            ("@@clip\t1\n@@clip\t2\n@@ready\t0", true),
            ("@@clip\t1\n@@clip\t1\n@@ready\t0", false),
            ("@@clip\t2\n@@ready\t0", false),
            ("@@clip\t1\n@@clip\t2\n@@ready\t1", false),
        ] {
            assert_eq!(complete(&read_lines(lines.as_bytes()), 2), valid);
        }
    }

    #[test]
    fn 空の返事でも止まらない() {
        let a = read_lines("DaVinci Resolve Script Interpreter\r\n@@project\tempty\tUntitled Project\t24\r\n@@page\t\r\n@@done\r\n".as_bytes());
        assert_eq!(a.len(), 3);
        assert_eq!(get(&a, "project").unwrap().at(1), "Untitled Project");
        assert_eq!(get(&a, "page").unwrap().at(0), "");
        assert_eq!(get(&a, "done").unwrap().at(5), "");
        assert!(get(&a, "ready").is_none());
    }

    #[test]
    fn 命令に入れる文字を安全に書く() {
        assert_eq!(lua("a\"b\\c\n"), "\"a\\\"b\\\\c\\010\"");
        assert_eq!(lua("あ"), "\"\\227\\129\\130\"");
        assert_eq!(place(Path::new("\\\\?\\C:\\a b\\c.mov")), "C:/a b/c.mov");
    }
}
