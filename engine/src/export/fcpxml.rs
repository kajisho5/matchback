//! DaVinci Resolve 用のタイムライン（FCPXML 1.8）を書く係。
//!
//! 時刻の書き方は、DaVinci Resolve Studio 21.2.2 で書き出した動画の全フレームを調べて決めた（docs/DAVINCI.md）。
//! - マルチカムの頭は、収録の開始タイムコード
//! - 角度の中の素材は、0から数えて置く（ここでもタイムコードを足すと二重になり、絵が固まる）
//! - 素材のタイムコードがDaVinciの読みと違うと、読み込みが丸ごと失敗する
use super::{Audio, Layout};
use super::xml::{El, el, url};
use crate::show::Show;
use crate::media::Media;
use crate::plan::Plan;
use crate::timecode::{Rate, Sec};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DISSOLVE: &str = "FxPlug:4731E73A-8DAC-4113-9A30-AE85B1761265";

struct Shelf<'a> {
    media: &'a BTreeMap<PathBuf, Media>,
    formats: Vec<((u32, u32), Rate)>,
    assets: Vec<&'a Path>,
    out: Vec<El>,
}

impl<'a> Shelf<'a> {
    fn format(&mut self, size: (u32, u32), rate: Rate) -> String {
        let key = (size, rate);
        let i = self.formats.iter().position(|f| *f == key).unwrap_or_else(|| {
            self.formats.push(key);
            let id = format!("r{}", self.formats.len());
            self.out.push(el("format").a("id", id).a("frameDuration", Sec::frames(1, rate)).a("width", size.0).a("height", size.1));
            self.formats.len() - 1
        });
        format!("r{}", i + 1)
    }

    /// (番号, 頭の時刻, 素材)
    fn asset(&mut self, path: &'a Path) -> (String, Sec, &'a Media) {
        let m = &self.media[path];
        let start = Sec::frames(m.start(), m.rate);
        if let Some(i) = self.assets.iter().position(|p| *p == path) {
            return (format!("a{}", i + 1), start, m);
        }
        self.assets.push(path);
        let id = format!("a{}", self.assets.len());
        let mut e = el("asset")
            .a("id", &id)
            .a("name", m.name())
            .a("start", start)
            .a("hasAudio", u8::from(m.channels() > 0));
        e = if let Some(w) = &m.wave {
            e.a("duration", Sec::new(w.samples.into(), w.hz.into())).a("hasVideo", 0).a("audioRate", w.hz)
        } else {
            e.a("duration", Sec::frames(m.frames, m.rate)).a("hasVideo", 1).a("format", self.format(m.size, m.rate))
        };
        if m.channels() > 0 {
            e = e.a("audioSources", m.audio.len()).a("audioChannels", m.channels());
        }
        self.out.push(e.a("src", url(path, "file://", ":")));
        (id, start, m)
    }
}

/// 最初の音声は映像の下、音声だけのクリップでは主段。別ストリームの音声はさらに下に置く。
/// offsetは親クリップ上の位置、startは音声ファイルの中の位置。
fn sounds<'a>(id: &'a str, m: &'a Media, offset: Sec, start: Sec, long: Sec, with_video: bool) -> impl Iterator<Item = El> + 'a {
    m.audio.iter().enumerate().map(move |(i, _)| {
        let lane = i + usize::from(with_video);
        let mut e = el("audio").a("ref", id).a("offset", offset).a("start", start).a("duration", long).a("role", "dialogue");
        if lane > 0 { e = e.a("lane", -(lane as i64)) }
        if i > 0 { e = e.a("srcID", i + 1) }
        e
    })
}

fn form(drop: bool) -> &'static str {
    if drop { "DF" } else { "NDF" }
}

pub fn write(show: &Show, plan: &Plan, name: &str, multicam: &str) -> String {
    write_with_audio(show, plan, name, multicam, Audio::Pgm)
}

pub fn write_with_audio(show: &Show, plan: &Plan, name: &str, multicam: &str, audio: Audio) -> String {
    write_layout(show, plan, name, multicam, audio, Layout::Embedded)
}

pub fn write_layout(show: &Show, plan: &Plan, name: &str, multicam: &str, audio: Audio, layout: Layout) -> String {
    document(show, plan, name, multicam, audio, layout).page()
}

pub(super) fn document(show: &Show, plan: &Plan, name: &str, multicam: &str, audio: Audio, layout: Layout) -> El {
    let rate = show.clock.rate;
    let at = |k: i64| Sec::frames(k, rate);
    let t0 = at(show.origin);
    let drop = form(show.clock.drop);
    let mut shelf = Shelf { media: &plan.media, formats: vec![], assets: vec![], out: vec![] };
    let base = shelf.format(show.size(), rate);

    let mut cam = el("multicam").a("format", &base).a("tcStart", t0).a("tcFormat", drop);
    let tracks = layout == Layout::Tracks;
    // 通常トラックでは本番全体に1つの土台を置く。音声も映像もその頭から数える。
    let mut bed = el("gap").a("name", "Gap").a("offset", t0).a("start", "0s").a("duration", at(show.total));
    let mut video_lane = 0;
    // Resolveで別ファイルのWAVを内部にも置くと音声トラックが増え、マルチカムの操作時に異常終了する。
    // 直接送信とファイル出力の両方で、WAVは編集用タイムラインだけに置く。
    let embed = layout == Layout::Embedded && audio != Audio::Wav;
    let inputs = audio.inputs(plan).filter(|_| embed);
    for (num, angle) in &plan.angles {
        if angle.pieces.is_empty() { continue }
        video_lane += 1;
        let mut lane = el("mc-angle").a("name", &angle.name).a("angleID", format!("angle{num}"));
        let mut now = 0;
        for p in &angle.pieces {
            if !tracks && p.start > now {
                lane = lane.c(el("gap").a("name", "Gap").a("offset", at(now)).a("start", "0s").a("duration", at(p.start - now)));
            }
            let (id, s0, m) = shelf.asset(&p.path);
            let (start, long) = (s0 + Sec::frames(p.src, m.rate), at(p.end - p.start));
            let video = el("video").a("ref", &id).a("offset", start).a("duration", long).a("start", start);
            let format = shelf.format(m.size, m.rate);
            let mut clip = el("clip").a("name", m.name()).a("offset", at(p.start)).a("duration", long).a("start", start).a("format", format).a("tcFormat", form(m.drop())).c(video);
            // マルチカムを開いたときには各アングルの音を残す。ミュートは編集用タイムラインだけ。
            if tracks {
                bed = bed.c(clip.a("lane", video_lane));
                continue;
            }
            if embed && audio.includes(p.kind) && m.channels() > 0 {
                clip = clip.all(sounds(&id, m, start, start, long, true));
            } else if let Some(parts) = inputs.and_then(|tracks| tracks.get(num)) {
                // ISO側の音声はカメラの録画開始や補正とは別の時計で進む。
                let first = parts.partition_point(|q| q.end <= p.start);
                for q in parts[first..].iter().take_while(|q| q.start < p.end) {
                    let (a, b) = (p.start.max(q.start), p.end.min(q.end));
                    let (aid, origin, source) = shelf.asset(&q.path);
                    let offset = start + at(a - p.start);
                    let from = origin + at(q.src + a - q.start);
                    clip = clip.all(sounds(&aid, source, offset, from, at(b - a), true));
                }
            }
            lane = lane.c(clip);
            now = p.end;
        }
        if !tracks { cam = cam.c(lane) }
    }

    // 音声はカメラ別のレーンに置き、各断片の頭が入るカットにつなぐ。
    let has_video = |angle: u32| !plan.angles[&angle].pieces.is_empty();
    let mut sound = BTreeMap::new();
    for (i, track) in audio.tracks(plan).into_iter().enumerate() {
        let lane = -(i as i64 + 1);
        for p in track.pieces {
            let (id, s0, m) = shelf.asset(&p.path);
            let (anchor, offset) = if tracks {
                (0, at(p.start))
            } else {
                let Some(cut) = plan.cuts.get(plan.cuts.partition_point(|c| c.end <= p.start)) else { continue };
                (cut.start, if cut.angle.is_some_and(has_video) { t0 + at(p.start) } else { at(p.start - cut.start) })
            };
            let start = s0 + Sec::frames(p.src, m.rate);
            let long = at(p.end - p.start);
            let inner = sounds(&id, m, start, start, long, false);
            let name = track.camera.map_or_else(|| "Program Audio".into(), |n| format!("{} · {}", plan.angles[&n].name, m.name()));
            let mut clip = el("clip").a("name", name).a("lane", lane).a("offset", offset).a("start", start).a("duration", long);
            if m.wave.is_none() && track.camera.is_some() {
                clip = clip.a("format", shelf.format(m.size, m.rate)).a("tcFormat", form(m.drop()));
            } else {
                clip = clip.a("tcFormat", drop);
            }
            if track.muted { clip = clip.a("enabled", 0) }
            sound.entry(anchor).or_insert_with(Vec::new).push(clip.all(inner));
        }
    }
    let mut spine = el("spine");
    if tracks {
        spine = spine.c(bed.all(sound.remove(&0).unwrap_or_default()));
    }
    for c in plan.cuts.iter().filter(|_| !tracks) {
        let long = at(c.end - c.start);
        let audio = sound.remove(&c.start).unwrap_or_default();
        let Some(num) = c.angle.filter(|&n| has_video(n)) else {
            spine = spine.c(el("gap").a("name", "Gap").a("offset", t0 + at(c.start)).a("start", "0s").a("duration", long).all(audio));
            continue;
        };
        if c.mix > 0 {
            let fx = el("filter-video").a("ref", "fx1").a("name", "Cross Dissolve");
            spine = spine.c(el("transition").a("name", "Cross Dissolve").a("offset", t0 + at(c.mix_at)).a("duration", at(c.mix)).c(fx));
        }
        // 音声は上で独立して置いた。スイッチングで切り替わったり二重に鳴ったりしないよう映像だけを使う。
        let clip = el("mc-clip")
            .a("name", &plan.angles[&num].name)
            .a("ref", "mc1")
            .a("offset", t0 + at(c.start))
            .a("start", t0 + at(c.start))
            .a("duration", long)
            .a("srcEnable", "video")
            .c(el("mc-source").a("angleID", format!("angle{num}")).a("srcEnable", "video"));
        spine = spine.c(clip.all(audio));
    }

    let seq = el("sequence").a("format", &base).a("duration", at(show.total)).a("tcStart", t0).a("tcFormat", drop).a("audioLayout", "stereo").a("audioRate", "48k").c(spine);
    let project = el("project").a("name", name).c(seq);
    let mut resources = el("resources").all(shelf.out);
    if !tracks {
        resources = resources.c(el("effect").a("id", "fx1").a("name", "Cross Dissolve").a("uid", DISSOLVE))
            .c(el("media").a("id", "mc1").a("name", multicam).c(cam));
    }
    el("fcpxml").a("version", "1.8").c(resources).c(el("library").c(el("event").a("name", "matchback").c(project)))
}
