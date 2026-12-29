//! matchback。画面（../src）から頼まれたことを、机（desk）に伝える。
//!
//! 時間のかかる仕事はどれも裏で動かし、画面を止めない。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod davinci;
mod desk;
mod keep;
mod log;
mod menu;
mod picture;
mod player;
mod prefs;
mod project;
mod update;
mod view;
mod worker;

use desk::{Bring, Desk, File, Lanes, Shared, State, Trouble};
use engine::matching::{Found, How, Status, share};
use engine::resolve::To;
use engine::show::Show;
use engine::trouble;
use engine::words::{Text, names};
use engine::{atem, export, folder, media, pgm, text};
use keep::{Recent, Recents};
use picture::{Pair, Pictures, Sel};
use prefs::Prefs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Emitter, Manager};
use view::View;

/// アプリの中で使い回す物
pub struct Ctx {
    pub app: Arc<Shared>,
    player: Mutex<Option<player::Player>>,
    /// 控えを置く場所
    pub data: PathBuf,
    /// DaVinciへの命令を書く場所
    talk: PathBuf,
    /// 小さい絵の控えの場所
    thumbs: PathBuf,
    prefs: Mutex<Prefs>,
}

/// 窓ができる前に、Macから渡されたファイル
static EARLY: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);

/// 困りごとの文を取り出す
fn words(e: trouble::Trouble) -> Text {
    match e {
        trouble::Trouble::Say(t) => t,
        e => Text::same(e.to_string()),
    }
}

impl Ctx {
    /// いま使っている収録を、「最近使った収録」に書いておく
    fn note(&self) {
        note(&self.data, &self.app.look());
    }
}

fn note(data: &Path, d: &Desk) {
    if let Some(s) = &d.show {
        Recents(data.join("recent.json")).note(Recent { root: s.recording().to_path_buf(), name: s.name.clone(), project: d.project.clone(), files: d.files.iter().map(|f| f.path.clone()).collect(), at: keep::now() });
    }
}

type Here<'a> = tauri::State<'a, Ctx>;

// ---- 見る

#[tauri::command]
fn view(c: Here) -> View {
    view::view(&c.app.look())
}

#[tauri::command]
fn lanes(c: Here) -> Arc<Lanes> {
    c.app.look().lanes.clone()
}

#[tauri::command]
fn wave(c: Here) -> Response {
    Response::new(c.app.look().wave.to_vec())
}

#[tauri::command]
fn pair(c: Here, sel: Sel, k: i64) -> Pair {
    picture::pair(&c.app.look(), sel, k)
}

#[tauri::command]
fn play(c: Here, sel: Sel, from: i64, width: u32, height: u32, out: Channel<Response>) {
    let p = player::play(&c.app, sel, from, (width.clamp(64, 1920) / 2 * 2, height.clamp(36, 1080) / 2 * 2), out);
    if let Some(old) = c.player.lock().unwrap().replace(p) {
        old.halt();
    }
}

#[tauri::command]
fn playing(c: Here, k: i64) {
    if let Some(p) = &*c.player.lock().unwrap() {
        p.tick(k);
    }
}

#[tauri::command]
fn halt(c: Here) {
    if let Some(p) = c.player.lock().unwrap().take() {
        p.halt();
    }
}

// ---- 入れる

/// 落とされた物、選ばれた物を受け取る。ISO収録か、カメラの元素材かは中身で見分ける。
/// left: 「スイッチャーの収録」の枠に入れた。動画なら、PGM収録とみなす
#[tauri::command]
fn put(c: Here, paths: Vec<PathBuf>, left: bool) {
    let c: &Ctx = &c;
    if !left || c.app.look().show.is_some() || paths.iter().any(|p| project::is(p) || atem::find(p).is_ok()) {
        return take_in(c, Bring { program: None, paths }, false);
    }
    match pgm::pick(&paths) {
        Ok(p) => take_in(c, Bring { program: Some(p), paths: vec![] }, false),
        Err(e) => c.app.change(|d| d.trouble = Some(Trouble::Show(words(e)))),
    }
}

/// 「いまの作業をどうするか」への答え。go なら、開こうとしていた物を開く
#[tauri::command]
fn answer(c: Here, go: bool) {
    let held = c.app.change(|d| d.ask.take());
    if let Some(b) = held.filter(|_| go) {
        take_in(&c, b, true);
    }
}

/// 中（1つ下まで）にスイッチング情報があるか
fn has_record(p: &Path) -> bool {
    let drp = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("drp")) && !atem::hidden(&e.path()));
    if !p.is_dir() {
        return p.extension().is_some_and(|x| x.eq_ignore_ascii_case("drp"));
    }
    drp(p) || std::fs::read_dir(p).into_iter().flatten().flatten().any(|e| e.path().is_dir() && drp(&e.path()))
}

/// sure: いまの作業を片付けてよいと、人が答えた
fn take_in(c: &Ctx, all: Bring, sure: bool) {
    let (app, data) = (c.app.clone(), c.data.clone());
    std::thread::spawn(move || {
        if app.look().update.installing { return }
        let ask = all.clone();
        let Bring { program, mut paths } = all;
        let file = paths.iter().find(|p| project::is(p)).cloned();
        let mut record = program.clone().or_else(|| paths.iter().find(|p| has_record(p)).cloned());
        // 別の物に替わると、保存していない変更や、DaVinciへの送信が消える
        let selected = record.as_ref().and_then(|p| if program.is_some() { Some(p.clone()) } else { atem::find(p).ok() });
        let swap = |d: &Desk| file.is_some() || selected.as_ref().is_some_and(|p| d.show.as_ref().is_some_and(|s| s.recording() != p));
        if !sure && app.change(|d| (swap(d) && (d.dirty() || d.sending.is_some())).then(|| d.ask = Some(ask)).is_some()) {
            return;
        }
        if let Some(p) = file {
            return open_project(&app, &data, &p);
        }
        let empty = app.look().show.is_none();
        if record.is_none() && empty {
            // 収録の中のフォルダ（Video ISO Filesなど）を入れられても、外側から見つける
            record = paths.iter().find(|p| atem::find(p).is_ok()).cloned();
            let videos = folder::all(&paths);
            if record.is_none() && !videos.is_empty() {
                return app.change(|d| {
                    if d.update.installing { return }
                    d.held.extend(videos);
                    d.held.sort();
                    d.held.dedup();
                });
            }
            record = record.or(paths.first().cloned());
        }
        if let Some(p) = record {
            if app.change(|d| d.update.installing || std::mem::replace(&mut d.opening, true)) {
                return;
            }
            let got = if program.is_some() { pgm::load(&p) } else { atem::load(&p) };
            app.change(|d| {
                d.opening = false;
                match got {
                    Ok(show) => {
                        log::write(&format!("open {} cameras {} frames {} {}", show.root.display(), show.cameras.len(), show.total, show.clock.rate.label()));
                        for n in &show.notes {
                            log::write(&format!("note {n}"));
                        }
                        paths.append(&mut d.held);
                        open(d, &app, show, &data);
                    }
                    Err(e) => {
                        log::write(&format!("open {}: {e}", p.display()));
                        d.trouble = Some(Trouble::Show(words(e)));
                    }
                }
            });
            add(&app, &paths);
        } else if !add(&app, &paths) && !paths.is_empty() {
            // 何も足せなかったのに黙っていると、壊れて見える
            app.change(|d| d.trouble = Some(Trouble::Empty));
        }
        note(&data, &app.look());
    });
}

/// プロジェクトファイルを開く
fn open_project(app: &Arc<Shared>, data: &Path, path: &Path) {
    if app.change(|d| d.update.installing || std::mem::replace(&mut d.opening, true)) {
        return;
    }
    let got = project::load(path);
    app.change(|d| {
        d.opening = false;
        match got {
            Ok((show, files, takes)) => {
                log::write(&format!("project {}", path.display()));
                d.close();
                open(d, app, show, data);
                for f in files {
                    let id = d.new_id();
                    d.files.push(File { id, ..f });
                }
                d.project = Some(path.to_path_buf());
                d.stop.again();
                d.rebuild();
                project::put(d, takes);
                (d.saved, d.changed) = (d.essence(), false);
            }
            Err(e) => {
                log::write(&format!("project {}: {e}", path.display()));
                d.trouble = Some(Trouble::Project(words(e)));
            }
        }
    });
    note(data, &app.look());
}

/// 本番を机に載せて、合わせる係を働かせ始める
fn open(d: &mut Desk, app: &Arc<Shared>, show: Show, data: &Path) {
    let same = d.show.as_ref().is_some_and(|s| s.recording() == show.recording());
    if same {
        return;
    }
    d.close();
    let show = Arc::new(show);
    (d.keep, d.show) = (keep::Keep::open(data, &show), Some(show.clone()));
    d.cuts = d.keep.cuts();
    d.rebuild();
    d.changed = false;
    let (app, generation, stop) = (app.clone(), d.generation, d.stop.clone());
    std::thread::spawn(move || worker::work(app, generation, show, stop));
}

/// カメラの元素材を足す。動画が1本も無ければ false
fn add(app: &Arc<Shared>, paths: &[PathBuf]) -> bool {
    let Some((show, generation)) = ({
        let d = app.look();
        d.show.clone().map(|s| (s, d.generation))
    }) else {
        return true;
    };
    let found = folder::videos(paths, &show);
    let any = !found.is_empty();
    let new: Vec<(u32, PathBuf)> = app.change(|d| {
        if d.update.installing || d.generation != generation {
            return vec![];
        }
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let have: Vec<PathBuf> = d.files.iter().map(|f| real(&f.path)).collect();
        let fresh: Vec<PathBuf> = found.into_iter().filter(|p| !have.contains(&real(p))).collect();
        if !fresh.is_empty() {
            d.mark("add", 0);
        }
        let mut ids = vec![];
        for p in fresh {
            let mut f = File::new(d.new_id(), p.clone());
            if !d.keep.recall(&mut f) {
                ids.push((f.id, p));
            }
            d.files.push(f);
        }
        if !ids.is_empty() {
            d.paused = false;
            d.stop.again();
        }
        d.rebuild();
        ids
    });
    share(&new, |(id, path)| {
        let got = media::probe(path);
        app.change(|d| {
            if d.generation != generation {
                return;
            }
            if let Some(f) = d.file_mut(*id).filter(|f| f.path == *path && f.state == State::Reading) {
                match got {
                    Ok(m) => (f.media, f.state) = (Some(m), State::Waiting),
                    Err(e) => {
                        log::write(&format!("read {}: {e}", path.display()));
                        f.state = if path.is_file() { State::failed(e) } else { State::Gone };
                    }
                }
            }
        });
    });
    any
}

/// 素材がいまもそこにあるかを見直す。ドライブを外したらオフラインにし、つなぎ直したら元に戻す
fn roll_call(app: &Arc<Shared>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let (generation, all) = {
            let d = app.look();
            let files: Vec<_> = d.files.iter().filter(|f| matches!(f.state, State::Done | State::Gone))
                .map(|f| (f.id, f.path.clone(), f.state.clone(), f.media.as_ref().and_then(|m| m.stamp))).collect();
            (d.generation, files)
        };
        // ネットワークの先は、答えが返るまで何秒もかかることがある。机は止めない
        for (id, path, state, old) in all {
            let back = path.is_file();
            if (!back && state == State::Gone) || (back && state == State::Done && old.is_some() && old == media::Stamp::read(&path)) {
                continue;
            }
            let got = back.then(|| media::probe(&path));
            app.change(|d| {
                if d.generation != generation { return }
                let Some(f) = d.file_mut(id).filter(|f| f.path == path && f.state == state && f.media.as_ref().and_then(|m| m.stamp) == old) else { return };
                if let Some(got) = got {
                    f.reconnect(path, got);
                } else {
                    f.state = State::Gone;
                }
                d.pictures += 1;
                d.rebuild();
            });
        }
    });
}

#[tauri::command]
fn remove(c: Here, id: u32) {
    c.app.edit(|d| {
        // 合わせている最中の素材なら、その仕事は次の区切りで捨てる
        d.mark("remove", id);
        d.files.retain(|f| f.id != id);
        d.rebuild();
    });
    c.note();
}

/// 見つからなくなった素材の場所を選び直す
#[tauri::command]
fn relocate(c: Here, id: u32, path: PathBuf) {
    let (app, data) = (c.app.clone(), c.data.clone());
    let Some(old) = app.look().file(id).map(|f| f.path.clone()) else { return };
    std::thread::spawn(move || {
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let target = real(&path);
        let got = media::probe(&path);
        app.edit(|d| {
            if d.file(id).is_none_or(|f| f.path != old) { return }
            if d.files.iter().any(|f| f.id != id && real(&f.path) == target) {
                d.trouble = Some(Trouble::Project(text!("この素材はすでに追加されています。別のファイルを選んでください。", "This clip is already in the list. Choose another file.")));
                return;
            }
            d.mark("relocate", id);
            if let Some(f) = d.file_mut(id) {
                f.reconnect(path, got);
                d.pictures += 1;
            }
            d.rebuild();
            note(&data, d);
        });
    });
}

// ---- 合わせる

#[tauri::command]
fn pause(c: Here) {
    c.app.edit(|d| {
        d.paused = true;
        d.stop.stop();
    });
}

#[tauri::command]
fn resume(c: Here) {
    c.app.edit(|d| {
        d.paused = false;
        d.stop.again();
    });
}

/// もう一度最初から合わせる
#[tauri::command]
fn retry(c: Here, id: u32) {
    c.app.edit(|d| {
        d.mark("retry", id);
        if let Some(f) = d.file_mut(id).filter(|f| f.media.is_some()) {
            (f.state, f.found, f.shift, f.check) = (State::Waiting, None, 0, false);
        }
        d.paused = false;
        d.stop.again();
        d.rebuild();
    });
}

#[tauri::command]
fn use_file(c: Here, id: u32, used: bool) {
    c.app.edit(|d| {
        d.mark("use", id);
        if let Some(f) = d.file_mut(id) {
            f.used = used;
        }
        d.rebuild();
    });
}

/// カメラを人が選ぶ。そのカメラの映像と、いまの位置の近くで合うかを確かめ直す
#[tauri::command]
fn set_camera(c: Here, id: u32, camera: u32) {
    c.app.edit(|d| {
        d.mark("camera", id);
        let bare = d.show.as_ref().is_some_and(|s| s.bare());
        if let Some(f) = d.file_mut(id) {
            if let Some(x) = f.found.as_mut().filter(|_| bare) {
                // 比べるISO収録が無いので、カメラの番号は名前と同じ。位置はそのまま
                x.camera = Some(camera);
            } else if let Some(x) = &mut f.found {
                (x.camera, x.status, x.worst, x.note) = (Some(camera), Status::Undecided, None, Text::default());
                x.hits.clear();
                x.how = How::Picture;
                f.check = true;
            }
        }
        d.paused = false;
        d.stop.again();
        d.rebuild();
    });
}

/// 元素材を、本番のフレームで by だけ後ろへ動かす
#[tauri::command]
fn nudge(c: Here, id: u32, by: i64) {
    c.app.edit(|d| {
        d.mark("nudge", id);
        if let Some(f) = d.file_mut(id).filter(|f| f.found.is_some()) {
            f.shift += by;
        }
        d.rebuild();
    });
}

/// 元素材の頭を、本番の at フレーム目に置く
#[tauri::command]
fn start_at(c: Here, id: u32, at: i64) {
    c.app.edit(|d| {
        let Some(show) = d.show.clone() else { return };
        d.mark("start", id);
        if let Some(f) = d.file_mut(id) {
            if let Some(p) = f.place(show.fps()) {
                f.shift += at - p.begins(show.fps()).round() as i64;
            }
        }
        d.rebuild();
    });
}

/// 「この位置で決める」。決めたあと、近くで絵がぴったり合えばそこに吸い付ける
#[tauri::command]
fn decide(c: Here, id: u32) {
    c.app.edit(|d| {
        let Some(show) = d.show.clone() else { return };
        let Some(p) = d.file(id).and_then(|f| f.place(show.fps())).filter(|p| p.camera.is_some()) else { return };
        let slope = d.slope(p.camera.unwrap_or(0));
        d.mark("decide", id);
        if let Some(f) = d.file_mut(id) {
            f.found = Some(Found { how: How::Hand, status: Status::Matched, hits: vec![], worst: None, slope, note: Text::default(), ..p });
            (f.shift, f.check) = (0, true);
        }
        d.paused = false;
        d.stop.again();
        d.rebuild();
    });
}

// ---- 渡す

/// 窓に戻ってきたとき。素材と、DaVinciのようすを見直す
#[tauri::command]
fn look(c: Here) {
    roll_call(&c.app);
    davinci::look(&c.app, c.talk.clone());
}

#[tauri::command]
fn send(c: Here, to: To, audio: export::Audio, layout: export::Layout, expect: Option<String>, en: bool) {
    davinci::send(&c.app, to, audio, layout, expect, en, c.talk.clone());
}

#[tauri::command]
fn stop_sending(c: Here) {
    c.app.look().send_stop.stop();
}

/// 編集ソフトで読み込むファイルを書く。書けなかったら、理由を知らせの窓に出す
#[tauri::command]
async fn write(c: Here<'_>, kind: String, path: PathBuf, audio: export::Audio, layout: export::Layout, en: bool, channel: Channel<f32>) -> Result<(), ()> {
    let (show, plan) = {
        let d = c.app.look();
        (d.show.clone(), d.plan.clone())
    };
    let (Some(show), Some(plan)) = (show, plan) else { return Err(()) };
    if let Err(message) = audio.check(&plan) {
        c.app.change(|d| d.trouble = Some(Trouble::Export(message)));
        return Err(());
    }
    let n = names(&show.name, en);
    let done = tauri::async_runtime::spawn_blocking(move || {
        let target = if kind == "premiere" { export::Target::Premiere } else { export::Target::Davinci(layout) };
        let done = export::save(&show, &plan, &n, target, audio, &path, |value| {
            let _ = channel.send(value as f32 / 100.0);
        });
        log::write(&format!("export {kind} {layout:?} {audio:?} {}: {done:?}", path.display()));
        done
    }).await.map_err(std::io::Error::other).and_then(|r| r);
    done.map_err(|e| c.app.change(|d| {
        let message = if e.kind() == std::io::ErrorKind::InvalidData && matches!(audio, export::Audio::Wav | export::Audio::Iso) {
            text!("収録音声が変わったか見つかりません。収録を開き直してください。（{e}）", "A recording audio file changed or is missing. Reopen the recording. ({e})")
        } else {
            text!("この場所には書き出せません。別の場所を選んでください。（{e}）", "The file can't be written here. Choose another location. ({e})")
        };
        d.trouble = Some(Trouble::Export(message));
    }))
}

// ---- プロジェクトファイル

/// 保存する。path が無ければ、いま開いているファイルに上書きする
#[tauri::command]
fn save(c: Here, path: Option<PathBuf>) -> bool {
    let done = c.app.change(|d| {
        if d.update.installing { return false }
        let Some(to) = path.or(d.project.clone()) else { return false };
        match project::save(d, &to) {
            Ok(()) => {
                (d.project, d.saved) = (Some(to), d.essence());
                true
            }
            Err(e) => {
                d.trouble = Some(Trouble::Project(words(e)));
                false
            }
        }
    });
    c.note();
    done
}

/// 収録を閉じて、最初の画面に戻る
#[tauri::command]
fn close_show(c: Here) {
    c.app.edit(Desk::close);
}

#[tauri::command]
fn step(c: Here, back: bool) {
    c.app.edit(|d| {
        d.step(back);
        note(&c.data, d);
    });
    roll_call(&c.app);
}

/// 最近使った物の1行。place は、プロジェクトファイルか、収録のフォルダ
#[derive(serde::Serialize)]
struct RecentView {
    name: String,
    root: PathBuf,
    place: PathBuf,
    clips: usize,
    at: u64,
    /// いまもそこにあるか
    here: bool,
}

/// 開くときに入れる物。プロジェクトファイルが無くなっていたら、収録と素材を入れ直す
fn again(r: &Recent) -> Bring {
    match r.project.as_ref().filter(|p| p.exists()) {
        Some(p) => Bring { program: None, paths: vec![p.clone()] },
        // 収録がファイルなら、PGM収録
        None if folder::is_video(&r.root) => Bring { program: Some(r.root.clone()), paths: r.files.clone() },
        None => Bring { program: None, paths: std::iter::once(&r.root).chain(&r.files).cloned().collect() },
    }
}

fn place_of(b: &Bring) -> PathBuf {
    b.program.clone().unwrap_or_else(|| b.paths[0].clone())
}

#[tauri::command(async)]
fn recents(c: Here) -> Vec<RecentView> {
    let line = |r: Recent| {
        let place = place_of(&again(&r));
        RecentView { name: r.project.as_ref().and_then(|p| p.file_stem()).map_or(r.name, |s| s.to_string_lossy().into_owned()), root: r.root, here: place.exists(), place, clips: r.files.len(), at: r.at }
    };
    Recents(c.data.join("recent.json")).all().into_iter().map(line).collect()
}

#[tauri::command]
fn open_recent(c: Here, root: PathBuf, place: PathBuf) {
    if let Some(r) = Recents(c.data.join("recent.json")).all().iter().find(|r| r.root == root && place_of(&again(r)) == place) {
        take_in(&c, again(r), false);
    }
}

#[tauri::command]
fn forget_recents(c: Here) {
    Recents(c.data.join("recent.json")).clear();
}

// ---- 設定と、アプリのこと

/// 設定と、このパソコンの言葉（ja-JP など）
#[tauri::command]
fn prefs(c: Here) -> (Prefs, String) {
    (c.prefs.lock().unwrap().clone(), sys_locale::get_locale().unwrap_or_default())
}

/// 設定を替える。ヘルプの窓も、同じ言葉に替わる
#[tauri::command]
fn set_prefs(handle: AppHandle, c: Here, prefs: Prefs) {
    prefs.save(&c.data);
    let _ = handle.emit("prefs", &prefs);
    *c.prefs.lock().unwrap() = prefs;
}

/// 小さい絵の控えの大きさ（バイト）
#[tauri::command(async)]
fn cache_size(c: Here) -> u64 {
    fn sum(d: &Path) -> u64 {
        std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.metadata().map_or(0, |m| if m.is_dir() { sum(&e.path()) } else { m.len() })).sum()
    }
    sum(&c.thumbs)
}

#[tauri::command(async)]
fn clear_cache(c: Here) {
    let _ = std::fs::remove_dir_all(&c.thumbs);
}

#[tauri::command]
fn version(handle: AppHandle) -> String {
    handle.package_info().version.to_string()
}

/// 決まったページだけを開く
#[tauri::command]
fn page(handle: AppHandle, name: String, en: bool) {
    let home = "https://github.com/kajisho5/matchback";
    let to = match name.as_str() {
        "home" => home.to_string(),
        "releases" => format!("{home}/releases"),
        "report" => format!("{home}/issues/new?template={}.yml&version={}&os={}", if en { "bug-en" } else { "bug-ja" }, handle.package_info().version, std::env::consts::OS),
        _ => return,
    };
    let _ = tauri_plugin_opener::open_url(to, None::<&str>);
}

/// 同梱しているソフトウェアのライセンスを、文字を読むアプリで開く
#[tauri::command]
fn licenses(handle: AppHandle) {
    if let Ok(d) = handle.path().resource_dir() {
        let _ = tauri_plugin_opener::open_path(d.join("licenses.txt"), None::<&str>);
    }
}

#[tauri::command(async)]
fn help(handle: AppHandle, title: String, section: String) {
    let _ = menu::help(&handle, &title, &section);
}

/// Macの画面上端のメニュー。画面が中身を決めて、変わるたびに送ってくる
#[tauri::command]
fn menu(handle: AppHandle, menus: serde_json::Value) {
    menu::set(&handle, menus);
}

#[tauri::command]
fn show_log() {
    if let Some(f) = log::file() {
        let _ = tauri_plugin_opener::reveal_item_in_dir(f);
    }
}

/// 新しいバージョンを確かめる。無いときも返事をする
#[tauri::command]
fn check_update(handle: AppHandle, c: Here) {
    update::check(handle, c.app.clone(), c.data.clone(), true);
}

#[tauri::command]
fn quit(handle: AppHandle, c: Here) {
    if c.app.look().update.installing { return }
    c.app.change(|d| d.stop.stop());
    handle.exit(0);
}

#[tauri::command]
fn close_trouble(c: Here) {
    c.app.change(|d| d.trouble = None);
}

/// フォルダを開いて、そのファイルを見せる
#[tauri::command]
fn reveal(path: PathBuf) {
    let _ = tauri_plugin_opener::reveal_item_in_dir(path);
}

#[tauri::command]
fn install_update(handle: AppHandle, c: Here) {
    update::install(handle, c.app.clone(), c.data.clone());
}

/// 変わったことを画面へ知らせる。続けて変わったときは、まとめて1回にする
fn tell(app: Arc<Shared>, handle: AppHandle) {
    std::thread::spawn(move || {
        let mut last = u64::MAX;
        loop {
            let v = app.wait(|d| (d.rev != last).then(|| view::view(d)));
            last = v.rev;
            let _ = handle.emit("view", &v);
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

fn main() {
    let shared = Shared::new();
    let pics: Arc<std::sync::OnceLock<Arc<Pictures>>> = Arc::default();
    let door = pics.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, args, cwd| {
            // 2つ目を開こうとしたら、いまの窓を前に出す。素材が渡されていれば入れる
            if let Some(w) = h.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            take_in(&h.state::<Ctx>(), given(args.into_iter().skip(1), Path::new(&cwd)), false);
        }))
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE - tauri_plugin_window_state::StateFlags::DECORATIONS).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("pic", move |_, req, res| {
            let send = move |b: Option<Vec<u8>>| {
                let r = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*").header("Cache-Control", "no-store");
                let r = match b {
                    Some(b) => r.header("Content-Type", "image/jpeg").body(b),
                    None => r.status(404).body(vec![]),
                };
                res.respond(r.unwrap());
            };
            match door.get() {
                Some(p) => p.ask(req.uri().path(), Box::new(send)),
                None => send(None),
            }
        })
        .setup(move |a| {
            let h = a.handle().clone();
            let data = a.path().app_local_data_dir()?;
            let talk = a.path().app_cache_dir()?.join("davinci");
            let _ = std::fs::create_dir_all(&data);
            log::start(&data);
            let thumbs = a.path().app_cache_dir()?.join("thumbs");
            let _ = pics.set(Pictures::new(shared.clone(), thumbs.clone()));
            let prefs = Prefs::load(&data);
            let check = prefs.check;
            let ctx = Ctx { app: shared.clone(), player: Mutex::new(None), data: data.clone(), talk, thumbs, prefs: Mutex::new(prefs) };
            menu::window(a)?;
            tell(shared.clone(), h.clone());
            // アップデートで開き直したときと、アイコンに素材を落として開いたとき
            let mut first = keep::Reopen(data.join("reopen.json")).take();
            let more = given(std::env::args().skip(1), &std::env::current_dir().unwrap_or_default());
            first.program = first.program.or(more.program);
            first.paths.extend(more.paths);
            first.paths.append(&mut EARLY.lock().unwrap());
            if first != Bring::default() {
                take_in(&ctx, first, false);
            }
            if check {
                update::check(h, shared.clone(), data, false);
            }
            a.manage(ctx);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view, lanes, wave, pair, play, playing, halt, put, remove, relocate, pause, resume, retry, use_file, set_camera, nudge, start_at, decide, look, send, stop_sending, write, close_trouble, reveal, install_update, save, close_show, step, recents, open_recent, forget_recents, prefs, set_prefs, cache_size, clear_cache, version, page, licenses, help, menu, show_log, check_update, quit, answer
        ])
        .build(tauri::generate_context!())
        .expect("matchbackを起動できませんでした")
        .run(|_h, _e| {
            // Macで、プロジェクトファイルをダブルクリックしたとき。起動の途中なら、用意ができてから開く
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _e {
                let paths: Vec<PathBuf> = urls.iter().filter_map(|u| u.to_file_path().ok()).collect();
                match _h.try_state::<Ctx>() {
                    Some(c) => take_in(&c, Bring { program: None, paths }, false),
                    None => EARLY.lock().unwrap().extend(paths),
                }
            }
        });
}

/// 起動のときに渡された場所。「--pgm=場所」は、PGM収録のファイル（できたアプリの試験に使う）
fn given(args: impl Iterator<Item = String>, cwd: &Path) -> Bring {
    let mut all = Bring::default();
    for a in args {
        let (pgm, a) = a.strip_prefix("--pgm=").map_or((false, a.as_str()), |x| (true, x));
        let p = cwd.join(a);
        match p.exists() {
            true if pgm => all.program = Some(p),
            true if !a.starts_with('-') => all.paths.push(p),
            _ => {}
        }
    }
    all
}
