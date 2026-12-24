//! matchback。画面（../src）から頼まれたことを、机（desk）に伝える。
//!
//! 時間のかかる仕事はどれも裏で動かし、画面を止めない。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod davinci;
mod desk;
mod keep;
mod menu;
mod picture;
mod player;
mod update;
mod view;
mod worker;

use desk::{Desk, File, Lanes, Shared, State, Trouble};
use engine::matching::{Found, How, Status, share};
use engine::resolve::To;
use engine::show::Show;
use engine::tools::Stop;
use engine::{atem, export, folder, media};
use picture::{Pair, Pictures, Sel};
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

/// 落とされた物、選ばれた物を受け取る。スイッチャーの収録か、カメラの元素材かは中身で見分ける。
#[tauri::command]
fn put(c: Here, paths: Vec<PathBuf>) {
    take_in(&c, paths);
}

/// 中（1つ下まで）に切り替えの記録があるか
fn has_record(p: &Path) -> bool {
    let drp = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("drp")) && !atem::hidden(&e.path()));
    if p.is_file() {
        return p.extension().is_some_and(|x| x.eq_ignore_ascii_case("drp"));
    }
    drp(p) || std::fs::read_dir(p).into_iter().flatten().flatten().any(|e| e.path().is_dir() && drp(&e.path()))
}

fn take_in(c: &Ctx, paths: Vec<PathBuf>) {
    let (app, data) = (c.app.clone(), c.data.clone());
    std::thread::spawn(move || {
        let mut paths = paths;
        let empty = app.look().show.is_none();
        let mut record = paths.iter().find(|p| has_record(p)).cloned();
        if record.is_none() && empty {
            // 収録の中のフォルダ（Video ISO Filesなど）を入れられても、外側から見つける
            record = paths.iter().find(|p| atem::find(p).is_ok()).cloned();
            let videos = folder::all(&paths);
            if record.is_none() && !videos.is_empty() {
                return app.change(|d| {
                    d.held.extend(videos);
                    d.held.sort();
                    d.held.dedup();
                });
            }
            record = record.or(paths.first().cloned());
        }
        if let Some(p) = record {
            if app.change(|d| std::mem::replace(&mut d.opening, true)) {
                return;
            }
            let got = atem::load(&p);
            app.change(|d| {
                d.opening = false;
                match got {
                    Ok(show) => {
                        paths.append(&mut d.held);
                        open(d, &app, show, &data);
                    }
                    Err(e) => d.trouble = Some(Trouble::Show(e.to_string())),
                }
            });
        }
        add(&app, &paths);
    });
}

/// 本番を机に載せて、合わせる係を働かせ始める
fn open(d: &mut Desk, app: &Arc<Shared>, show: Show, data: &Path) {
    let same = d.show.as_ref().is_some_and(|s| s.root == show.root && s.name == show.name);
    if same {
        return;
    }
    d.stop.stop();
    d.send_stop.stop();
    let show = Arc::new(show);
    *d = Desk {
        generation: d.generation + 1,
        rev: d.rev,
        last_id: d.last_id,
        keep: keep::Keep::open(data, &show),
        show: Some(show.clone()),
        stop: Stop::default(),
        davinci: d.davinci.take(),
        update: d.update.clone(),
        lanes: Arc::new(Lanes { rev: d.lanes.rev + 1, ..Default::default() }),
        ..Default::default()
    };
    d.rebuild();
    d.changed = false;
    let (app, generation, stop) = (app.clone(), d.generation, d.stop.clone());
    std::thread::spawn(move || worker::work(app, generation, show, stop));
}

/// カメラの元素材を足す
fn add(app: &Arc<Shared>, paths: &[PathBuf]) {
    let Some((show, generation)) = ({
        let d = app.look();
        d.show.clone().map(|s| (s, d.generation))
    }) else {
        return;
    };
    let found = folder::videos(paths, &show);
    let new: Vec<(u32, PathBuf)> = app.change(|d| {
        if d.generation != generation {
            return vec![];
        }
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let have: Vec<PathBuf> = d.files.iter().map(|f| real(&f.path)).collect();
        let fresh: Vec<PathBuf> = found.into_iter().filter(|p| !have.contains(&real(p))).collect();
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
            if let Some(f) = d.file_mut(*id) {
                match got {
                    Ok(m) => (f.media, f.state) = (Some(m), State::Waiting),
                    Err(e) => f.state = State::Failed(e.to_string()),
                }
            }
        });
    });
}

#[tauri::command]
fn remove(c: Here, id: u32) {
    c.app.change(|d| {
        // 合わせている最中の素材なら、その仕事は次の区切りで捨てる
        d.files.retain(|f| f.id != id);
        d.rebuild();
    });
}

/// 見つからなくなった素材の場所を選び直す
#[tauri::command]
fn relocate(c: Here, id: u32, path: PathBuf) {
    let app = c.app.clone();
    std::thread::spawn(move || {
        let got = media::probe(&path);
        app.change(|d| {
            if let Some(f) = d.file_mut(id) {
                *f = File { media: got.as_ref().ok().cloned(), state: got.map_or_else(|e| State::Failed(e.to_string()), |_| State::Waiting), ..File::new(id, path) };
            }
            d.rebuild();
        });
    });
}

// ---- 合わせる

#[tauri::command]
fn pause(c: Here) {
    c.app.change(|d| {
        d.paused = true;
        d.stop.stop();
    });
}

#[tauri::command]
fn resume(c: Here) {
    c.app.change(|d| {
        d.paused = false;
        d.stop.again();
    });
}

/// もう一度最初から合わせる
#[tauri::command]
fn retry(c: Here, id: u32) {
    c.app.change(|d| {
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
    c.app.change(|d| {
        if let Some(f) = d.file_mut(id) {
            f.used = used;
        }
        d.rebuild();
    });
}

/// カメラを人が選ぶ。そのカメラの映像と、いまの位置の近くで合うかを確かめ直す
#[tauri::command]
fn set_camera(c: Here, id: u32, camera: u32) {
    c.app.change(|d| {
        if let Some(f) = d.file_mut(id) {
            if let Some(x) = &mut f.found {
                (x.camera, x.status, x.worst, x.note) = (Some(camera), Status::Undecided, None, String::new());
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

/// 元素材を、本番のコマで by だけ後ろへ動かす
#[tauri::command]
fn nudge(c: Here, id: u32, by: i64) {
    c.app.change(|d| {
        if let Some(f) = d.file_mut(id).filter(|f| f.found.is_some()) {
            f.shift += by;
        }
        d.rebuild();
    });
}

/// 元素材の頭を、本番の at コマ目に置く
#[tauri::command]
fn start_at(c: Here, id: u32, at: i64) {
    c.app.change(|d| {
        let Some(show) = d.show.clone() else { return };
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
    c.app.change(|d| {
        let Some(show) = d.show.clone() else { return };
        let Some(p) = d.file(id).and_then(|f| f.place(show.fps())).filter(|p| p.camera.is_some()) else { return };
        let slope = d.slope(p.camera.unwrap_or(0));
        if let Some(f) = d.file_mut(id) {
            f.found = Some(Found { how: How::Hand, status: Status::Matched, hits: vec![], worst: None, slope, note: String::new(), ..p });
            (f.shift, f.check) = (0, true);
        }
        d.paused = false;
        d.stop.again();
        d.rebuild();
    });
}

// ---- 渡す

#[tauri::command]
fn look(c: Here) {
    davinci::look(&c.app, c.talk.clone());
}

#[tauri::command]
fn send(c: Here, to: To, expect: Option<String>) {
    davinci::send(&c.app, to, expect, c.talk.clone());
}

#[tauri::command]
fn stop_sending(c: Here) {
    c.app.look().send_stop.stop();
}

/// 編集ソフトで読み込むファイルを書く。書けなかったら、理由を知らせの窓に出す
#[tauri::command]
fn write(c: Here, kind: String, path: PathBuf) -> Result<(), ()> {
    let (show, plan) = {
        let d = c.app.look();
        (d.show.clone(), d.plan.clone())
    };
    let (Some(show), Some(plan)) = (show, plan) else { return Err(()) };
    let name = format!("{} 元素材", show.name);
    let text = if kind == "premiere" { export::xmeml::write(&show, &plan, &name) } else { export::fcpxml::write(&show, &plan, &name) };
    std::fs::write(&path, text).map_err(|e| c.app.change(|d| d.trouble = Some(Trouble::Export(format!("この場所には書き込めませんでした。別の場所を選んでください。（{e}）")))))
}

/// いま書き出せるか。Macのメニューの項目を、押せる・押せないに替える
#[tauri::command]
fn writable(handle: AppHandle, on: bool) {
    menu::writable(&handle, on);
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
            take_in(&h.state::<Ctx>(), given(args.into_iter().skip(1), Path::new(&cwd)));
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
            let _ = pics.set(Pictures::new(shared.clone(), a.path().app_cache_dir()?.join("thumbs")));
            let ctx = Ctx { app: shared.clone(), player: Mutex::new(None), data: data.clone(), talk };
            menu::window(a)?;
            tell(shared.clone(), h.clone());
            // アップデートで開き直したときと、アイコンに素材を落として開いたとき
            let mut first = keep::Reopen(data.join("reopen.json")).take();
            first.extend(given(std::env::args().skip(1), &std::env::current_dir().unwrap_or_default()));
            if !first.is_empty() {
                take_in(&ctx, first);
            }
            update::check(h, shared.clone(), data, false);
            a.manage(ctx);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view, lanes, wave, pair, play, playing, halt, put, remove, relocate, pause, resume, retry, use_file, set_camera, nudge, start_at, decide, look, send, stop_sending, write, writable, close_trouble, reveal, install_update
        ])
        .run(tauri::generate_context!())
        .expect("matchbackを起動できませんでした");
}

/// 起動のときに渡された場所
fn given(args: impl Iterator<Item = String>, cwd: &Path) -> Vec<PathBuf> {
    args.filter(|a| !a.starts_with('-')).map(|a| cwd.join(a)).filter(|p| p.exists()).collect()
}
