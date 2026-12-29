//! 素材を1本ずつ合わせる係。本番1つにつき、裏で1人だけ働く。
use crate::desk::{Cuts, Desk, Job, Shared, State, Task, Trouble};
use engine::cuts::{self, Shelf, Take};
use engine::show::Show;
use engine::matching::{Found, How, Matcher, Status, settle, settle_bare};
use engine::media::Media;
use engine::tools::Stop;
use engine::trouble;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 机の本番が入れ替わるまで働く
pub fn work(app: Arc<Shared>, generation: u64, show: Arc<Show>, stop: Stop) {
    let mut matcher: Option<Matcher> = None;
    let shelf = Shelf::default();
    while let Some(task) = app.wait(|d| if d.generation == generation { d.next().map(Some) } else { Some(None) }) {
        let id = match task {
            Task::Prepare | Task::Cuts => None,
            Task::Place(id) | Task::Check(id) => Some(id),
        };
        let part = progress(&app, generation, id);
        let Some(m) = &matcher else {
            // 収録の音を聞くのは最初の1回だけ
            match Matcher::new(&show, &stop, &part) {
                Ok(m) => {
                    let wave = Arc::new(m.wave.peaks.clone());
                    matcher = Some(m);
                    app.change(|d| {
                        if d.generation == generation {
                            (d.ready, d.wave, d.job) = (true, wave, None);
                        }
                    });
                }
                Err(e) => app.change(|d| {
                    if d.generation == generation {
                        halt(d);
                        if let trouble::Trouble::Say(s) = e {
                            crate::log::write(&format!("prepare: {s}"));
                            d.trouble = Some(Trouble::Prepare(s));
                        }
                    }
                }),
            }
            continue;
        };
        match task {
            Task::Prepare => app.change(|d| d.ready = d.ready || d.generation == generation),
            Task::Cuts => find(&app, generation, &show, m, &shelf, &stop),
            Task::Place(id) => {
                let Some(media) = begin(&app, id, generation) else { continue };
                let got = m.place(&media, &part);
                app.change(|d| {
                    if d.generation != generation {
                        return;
                    }
                    d.job = None;
                    let Some(f) = d.file_mut(id).filter(|f| f.state == State::Working && f.media.as_ref() == Some(&media)) else { return };
                    match got {
                        Ok(found) => (f.found, f.state) = (Some(found), State::Done),
                        Err(trouble::Trouble::Cancelled) => {
                            f.state = State::Waiting;
                            return halt(d);
                        }
                        Err(trouble::Trouble::Say(s)) => {
                            crate::log::write(&format!("place {}: {s}", f.name()));
                            f.state = if f.path.is_file() { State::Failed(s) } else { State::Gone };
                        }
                    }
                    d.rebuild();
                    if let Some((f, x)) = d.file(id).and_then(|f| Some((f, f.found.as_ref()?))) {
                        crate::log::write(&format!("place {}: camera {:?} {:?} {:?} lag {:.4} points {}", f.name(), x.camera, x.how, x.status, x.lag, x.hits.len()));
                    }
                });
            }
            Task::Check(id) => {
                let Some((media, cam, lag)) = app.change(|d| {
                    let fps = show.fps();
                    d.job = Some(Job { file: Some(id), part: 0.0 });
                    let f = d.file_mut(id)?;
                    f.check = false;
                    let p = f.place(fps)?;
                    Some((p.media.clone(), p.camera?, p.lag))
                }) else {
                    app.change(|d| d.job = None);
                    continue;
                };
                let hits = m.check(&media, cam, lag);
                app.change(|d| {
                    if d.generation != generation {
                        return;
                    }
                    d.job = None;
                    // 確認中に素材をつなぎ直したり、位置やカメラを変えたりしたら前の答えは使わない。
                    let current = d.file(id).filter(|f| f.state == State::Done).and_then(|f| f.place(show.fps()));
                    if current.is_none_or(|p| p.media != media || p.camera != Some(cam) || p.lag != lag) {
                        return;
                    }
                    match hits {
                        Ok(hits) => {
                            // 近くで絵がぴったり合えば、そこに吸い付ける
                            let mut near = Found { camera: Some(cam), lag, hits, how: How::Picture, ..Found::new(media) };
                            if show.bare() { settle_bare(&mut [&mut near], show.fps()) } else { settle(&mut [&mut near], show.fps()) }
                            let slope = d.slope(cam);
                            let Some(f) = d.file_mut(id) else { return };
                            let hand = f.found.as_ref().is_some_and(|x| x.how == How::Hand);
                            if near.status == Status::Matched {
                                (f.found, f.shift) = (Some(near), 0);
                            } else if hand {
                                if let Some(x) = &mut f.found {
                                    (x.slope, x.worst) = (slope, None);
                                }
                            } else {
                                near.hits.clear();
                                near.lag = f.found.as_ref().map_or(lag, |x| x.lag);
                                near.status = Status::Undecided;
                                f.found = Some(near);
                            }
                            d.rebuild();
                        }
                        Err(trouble::Trouble::Cancelled) => halt(d),
                        Err(trouble::Trouble::Say(s)) => {
                            if let Some(f) = d.file_mut(id) {
                                f.state = if f.path.is_file() { State::Failed(s) } else { State::Gone };
                            }
                            d.rebuild();
                        }
                    }
                });
            }
        }
    }
}

/// カットを見つける。途中で素材の位置が変わったら、そこでやめて最初からやり直す
fn find(app: &Arc<Shared>, generation: u64, show: &Show, m: &Matcher, shelf: &Shelf, stop: &Stop) {
    let Some(air) = &m.air else { return };
    let started = app.change(|d| {
        let key = d.uncut().filter(|_| d.generation == generation)?;
        (d.job, d.partial) = (Some(Job { file: None, part: 0.0 }), Some(vec![]));
        d.rebuild();
        Some((key, d.sure()))
    });
    let Some((key, files)) = started else { return };
    let mut tell = |part: f32, takes: Vec<Take>| {
        app.change(|d| {
            let same = d.generation == generation && d.uncut().as_ref() == Some(&key);
            if same {
                (d.job, d.partial) = (Some(Job { file: None, part }), Some(takes));
                d.rebuild();
            }
            same
        })
    };
    let begun = Instant::now();
    let got = cuts::find(show, air, &files, shelf, stop, &mut tell);
    app.change(|d| {
        if d.generation != generation {
            return;
        }
        (d.job, d.partial) = (None, None);
        match got {
            Ok(Some(takes)) => {
                crate::log::write(&format!("cuts: {} takes, {} on camera, {:.1} s", takes.len(), takes.iter().filter(|t| t.path.is_some()).count(), begun.elapsed().as_secs_f32()));
                d.cuts.retain(|c| c.key != key);
                d.cuts.push(Cuts { key, takes });
                if d.cuts.len() > 8 {
                    d.cuts.remove(0);
                }
            }
            Ok(None) => {}
            Err(trouble::Trouble::Cancelled) => halt(d),
            Err(trouble::Trouble::Say(s)) => {
                crate::log::write(&format!("cuts: {s}"));
                halt(d);
                d.trouble = Some(Trouble::Cuts(s));
            }
        }
        d.rebuild();
    });
}

/// 「やめる」が効いたあとの片付け。続きは「続ける」を押すまで待つ
fn halt(d: &mut Desk) {
    d.job = None;
    d.paused = true;
}

fn begin(app: &Arc<Shared>, id: u32, generation: u64) -> Option<Media> {
    // 読み込み中に削除して取り消すと、読み込み結果が届いていないことがある
    let missing = {
        let d = app.look();
        let f = d.file(id)?;
        f.media.is_none().then(|| f.path.clone())
    };
    let read = missing.map(|path| {
        let got = engine::media::probe(&path);
        (path, got)
    });
    app.change(|d| {
        if d.generation != generation || d.paused { return None }
        let f = d.file_mut(id).filter(|f| f.state == State::Waiting && f.used)?;
        if let Some((path, got)) = read.filter(|(p, _)| p == &f.path && f.media.is_none()) {
            f.reconnect(path, got);
        }
        let m = f.media.clone()?;
        f.state = State::Working;
        d.job = Some(Job { file: Some(id), part: 0.0 });
        Some(m)
    })
}

/// 進み具合を、画面が追える速さで知らせる
fn progress(app: &Arc<Shared>, generation: u64, file: Option<u32>) -> impl Fn(f32) + use<> {
    let app = app.clone();
    let last = std::cell::Cell::new(Instant::now() - Duration::from_secs(1));
    move |part| {
        if last.get().elapsed() > Duration::from_millis(80) {
            last.set(Instant::now());
            app.change(|d| {
                if d.generation == generation {
                    d.job = Some(Job { file, part });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::File;

    #[test]
    fn 削除を取り消した素材が無くても処理中のままにしない() {
        let dir = tempfile::tempdir().unwrap();
        let app = Shared::new();
        app.change(|d| {
            d.files.push(File::new(1, dir.path().join("missing.mov")));
            d.mark("remove", 1);
            d.files.clear();
            d.step(true);
        });
        assert!(begin(&app, 1, 0).is_none());
        let d = app.look();
        assert_eq!(d.file(1).unwrap().state, State::Gone);
        assert!(d.job.is_none());
    }
}
