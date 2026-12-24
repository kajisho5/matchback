//! 素材を1本ずつ合わせる係。本番1つにつき、裏で1人だけ働く。
use crate::desk::{Desk, Job, Shared, State, Task, Trouble};
use engine::show::Show;
use engine::matching::{Found, How, Matcher, Status, settle};
use engine::media::Media;
use engine::tools::Stop;
use engine::trouble;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 机の本番が入れ替わるまで働く
pub fn work(app: Arc<Shared>, generation: u64, show: Arc<Show>, stop: Stop) {
    let mut matcher: Option<Matcher> = None;
    while let Some(task) = app.wait(|d| if d.generation == generation { d.next().map(Some) } else { Some(None) }) {
        let id = match task {
            Task::Prepare => None,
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
            Task::Place(id) => {
                let Some(media) = begin(&app, id, State::Working) else { continue };
                let got = m.place(&media, &part);
                app.change(|d| {
                    if d.generation != generation {
                        return;
                    }
                    d.job = None;
                    let Some(f) = d.file_mut(id) else { return };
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
                    match hits {
                        Ok(hits) => {
                            // 近くで絵がぴったり合えば、そこに吸い付ける
                            let mut near = Found { camera: Some(cam), lag, hits, how: How::Picture, ..Found::new(media) };
                            settle(&mut [&mut near], show.fps());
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

/// 「やめる」が効いたあとの片付け。続きは「続ける」を押すまで待つ
fn halt(d: &mut Desk) {
    d.job = None;
    d.paused = true;
}

fn begin(app: &Arc<Shared>, id: u32, state: State) -> Option<Media> {
    app.change(|d| {
        d.job = Some(Job { file: Some(id), part: 0.0 });
        let f = d.file_mut(id)?;
        f.state = state;
        f.media.clone()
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
