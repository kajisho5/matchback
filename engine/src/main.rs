//! 開発と検査のための、画面の無い matchback。配るアプリには入れない。
//!
//! 同期する: matchback-cli ISO収録のフォルダかPGM収録のファイル 元素材のフォルダ [--fcpxml 出力] [--premiere 出力] [--audio pgm|originals|both|wav|iso] [--layout separate|embedded|tracks] [--json 出力]
//! 送る:     matchback-cli send 答え.json open|new 作業用のフォルダ [--audio pgm|originals|both|wav|iso] [--layout separate|embedded|tracks] [--expect プロジェクト名] [--move 手元の場所 送り先での場所] [--stop-after 秒]
//! 見る:     matchback-cli look 作業用のフォルダ
use engine::export::{self, Audio, Layout, Target};
use engine::matching::{Found, Matcher, Status, settle, settle_bare};
use engine::tools::Stop;
use engine::{atem, cuts, folder, pgm, plan, resolve, show, words};
use std::path::Path;
use std::time::Instant;

/// --layout tracks はマルチカムなし、embedded はカメラ別WAVを除いて内部にも音声を置く。
fn layout(args: &[String]) -> Layout {
    let Some(i) = args.iter().position(|s| s == "--layout") else { return Layout::default() };
    match args.get(i + 1).map(String::as_str) {
        Some("tracks") => Layout::Tracks,
        Some("embedded") => Layout::Embedded,
        Some("separate") => Layout::Separate,
        _ => {
            eprintln!("--layout は separate、embedded、tracks のいずれかを指定してください。");
            std::process::exit(2);
        }
    }
}

fn audio(args: &[String]) -> Audio {
    let Some(i) = args.iter().position(|s| s == "--audio") else { return Audio::Pgm };
    match args.get(i + 1).map(String::as_str) {
        Some("originals") => Audio::Originals,
        Some("both") => Audio::Both,
        Some("pgm") => Audio::Pgm,
        Some("wav") => Audio::Wav,
        Some("iso") => Audio::Iso,
        _ => {
            eprintln!("--audio は pgm、originals、both、wav、iso のいずれかを指定してください。");
            std::process::exit(2);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("look") => return println!("{}", serde_json::to_string(&resolve::look(Path::new(&args[1]))).unwrap()),
        Some("send") => std::process::exit(send(&args)),
        _ => {}
    }
    if args.len() < 2 {
        eprintln!("使い方: matchback-cli ISO収録のフォルダ 元素材のフォルダ [--fcpxml 出力] [--premiere 出力] [--audio pgm|originals|both|wav|iso] [--layout separate|embedded|tracks] [--json 出力]");
        std::process::exit(2);
    }
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// 別のパソコンで作った答えを、このパソコンのDaVinciに送る（検査用）
fn send(args: &[String]) -> i32 {
    #[derive(serde::Deserialize)]
    struct Answer {
        show: show::Show,
        plan: plan::Plan,
    }
    let opt = |k: &str, n: usize| args.iter().position(|a| a == k).and_then(|i| args.get(i + n)).cloned();
    let mut text = std::fs::read_to_string(&args[1]).unwrap();
    if let (Some(a), Some(b)) = (opt("--move", 1), opt("--move", 2)) {
        text = text.replace(&a, &b.replace('\\', "/"));
    }
    let a: Answer = serde_json::from_str(&text).unwrap();
    let to = if args[2] == "new" { resolve::To::New } else { resolve::To::Open };
    let t = Instant::now();
    let audio = audio(args);
    if let Err(e) = audio.check(&a.plan) {
        eprintln!("{e}");
        return 1;
    }
    let order = resolve::Order { show: &a.show, plan: &a.plan, audio, layout: layout(args), to, expect: opt("--expect", 1), en: args.iter().any(|a| a == "--en"), desk: Path::new(&args[3]) };
    let stop = Stop::default();
    if let Some(s) = opt("--stop-after", 1).and_then(|s| s.parse().ok()) {
        let stop = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs_f64(s));
            stop.stop();
        });
    }
    let got = resolve::send(&order, &|s| println!("{:6.1}秒 {s:?}", t.elapsed().as_secs_f64()), &stop);
    println!("{:6.1}秒 {got:?}", t.elapsed().as_secs_f64());
    i32::from(got.is_err())
}

fn run(args: &[String]) -> engine::trouble::Result<()> {
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
    let (t, stop) = (Instant::now(), Stop::default());
    let from = Path::new(&args[0]);
    let mut show = if from.is_file() && folder::is_video(from) { pgm::load(from)? } else { atem::load(from)? };
    let files = folder::videos(&[Path::new(&args[1]).to_path_buf()], &show);
    println!("収録: カメラ{}台、{}フレーム、カット{}。元素材{}本", show.cameras.len(), show.total, show.shots.len(), files.len());
    for n in &show.notes {
        println!("  {n}");
    }
    let heard = show.clone();
    let m = Matcher::new(&heard, &stop, &|_| {})?;
    println!("  収録の音声を解析した {:.1}秒", t.elapsed().as_secs_f64());
    let mut found: Vec<Found> = vec![];
    // 前の答えの同期を使い、カットの検出だけをやり直す（検査用）
    if let Some(p) = opt("--from") {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p)?).unwrap();
        found = serde_json::from_value(v["found"].clone()).unwrap();
    }
    let rest: Vec<_> = files.iter().filter(|f| found.iter().all(|x| &x.media.path != *f)).collect();
    for f in rest {
        let media = match engine::media::probe(f) {
            Ok(m) => m,
            Err(e) => {
                println!("[読み込めない] {} {e}", f.display());
                continue;
            }
        };
        let s = Instant::now();
        let got = m.place(&media, &|_| {})?;
        println!("  {}: カメラ{} {:?} 測定{}か所 {:.1}秒", media.name(), got.camera.map_or("？".into(), |c| c.to_string()), got.how, got.hits.len(), s.elapsed().as_secs_f64());
        found.push(got);
    }
    if show.bare() {
        pgm::number(&mut found.iter_mut().collect::<Vec<_>>());
        show.cameras = found.iter().filter_map(|f| f.camera).map(|c| (c, show::Camera { name: format!("Camera {c}"), ..Default::default() })).collect();
    }
    for cam in show.cameras.keys() {
        let mut g: Vec<&mut Found> = found.iter_mut().filter(|f| f.camera == Some(*cam)).collect();
        if show.bare() { settle_bare(&mut g, show.fps()) } else { settle(&mut g, show.fps()) }
    }
    for f in &found {
        let s = if f.status == Status::Matched { "同期" } else { "要確認" };
        println!("[{s}] カメラ{} {} {:+.4}秒 {:+.0}ppm 測定{} 外れ{}フレーム {}", f.camera.map_or("？".into(), |c| c.to_string()), f.media.name(), f.lag, f.slope * 1e6, f.hits.len(), f.worst.map_or("？".into(), |w| format!("{w:.2}")), f.note);
    }
    if let Some(air) = &m.air {
        let s = Instant::now();
        let sure: Vec<Found> = found.iter().filter(|f| f.status == Status::Matched).cloned().collect();
        let takes = cuts::find(&show, air, &sure, &m.shelf, &stop, &mut |_, _| true)?.unwrap_or_default();
        println!("カットを検出した {:.1}秒", s.elapsed().as_secs_f64());
        for t in &takes {
            println!("  {:>7} {:>7}  {}", t.start, t.end, t.path.as_ref().map_or("PGMのまま".into(), |p| p.file_name().unwrap().to_string_lossy().into_owned()));
        }
        show.cut(&takes, |p| sure.iter().find(|f| f.media.path == p).and_then(|f| f.camera));
    }
    let plan = plan::build(&show, &found.iter().collect::<Vec<_>>());
    println!("補正した所{:?}\n{:.1}秒", plan.slips.iter().map(|s| (s.camera, s.at, s.seen)).collect::<Vec<_>>(), t.elapsed().as_secs_f64());
    let names = words::names(&show.name, args.iter().any(|a| a == "--en"));
    for (key, target) in [("--fcpxml", Target::Davinci(layout(args))), ("--premiere", Target::Premiere)] {
        if let Some(p) = opt(key) {
            let audio = audio(args);
            audio.check(&plan).map_err(engine::trouble::Trouble::Say)?;
            export::save(&show, &plan, &names, target, audio, Path::new(p), |_| {})?;
        }
    }
    if let Some(p) = opt("--json") {
        let v = serde_json::json!({ "show": show, "found": found, "plan": plan });
        std::fs::write(p, serde_json::to_vec(&v).unwrap())?;
    }
    Ok(())
}
