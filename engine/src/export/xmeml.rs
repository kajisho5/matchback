//! Premiere Pro 用のタイムライン（Final Cut Pro 7 XML, xmeml v5）を書く係。
//!
//! 1つのファイルに、同じ編集を2通り入れる。
//! - マルチカム: カットごとにカメラを替えられる。Premiereは1つの角度につき1ファイルしか読まないので、
//!   どれかのカメラのファイルが切り替わる所で、マルチカムを分ける
//!   （この組み方は iso-assemble（MIT）が Premiere 26.2 で確かめた形を参考にした）
//! - カメラ別の段: カメラごとに段を分け、使う所だけ有効にする。どの編集ソフトでも読める控え
use super::Audio;
use super::xml::{El, el, url};
use crate::show::Show;
use crate::media::{Field, Media};
use crate::plan::{Cut, Piece, Plan};
use crate::timecode::{Clock, Rate};
use crate::words::Names;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn rate(r: Rate) -> El {
    el("rate").t("timebase", r.base()).t("ntsc", if r.ntsc() { "TRUE" } else { "FALSE" })
}

fn timecode(r: Rate, drop: bool, frame: i64) -> El {
    let c = Clock::new(r, drop);
    el("timecode").c(rate(r)).t("string", c.tc(frame)).t("frame", frame).t("displayformat", if c.drop { "DF" } else { "NDF" })
}

fn look(size: (u32, u32), r: Rate, field: Option<Field>) -> El {
    let order = match field {
        Some(Field::Top) => "upper",
        Some(Field::Bottom) => "lower",
        None => "none",
    };
    el("samplecharacteristics").c(rate(r)).t("width", size.0).t("height", size.1).t("anamorphic", "FALSE").t("pixelaspectratio", "square").t("fielddominance", order)
}

struct Doc<'a> {
    show: &'a Show,
    plan: &'a Plan,
    names: &'a Names,
    audio: Audio,
    files: Vec<PathBuf>,
    clips: usize,
    angles: Vec<String>,
}

impl Doc<'_> {
    fn rate(&self) -> Rate {
        self.show.clock.rate
    }

    /// 素材のフレーム数を、タイムラインのフレーム数に直す。
    /// クリップの中の数字は、素材の速さに関係なく、すべてタイムラインのフレーム数で書く
    /// （素材のフレーム数で書くと、29.97fpsの素材をDaVinciが半分の位置で読んだ）。
    fn scale(&self, m: &Media, n: i64) -> i64 {
        (n as f64 * self.rate().fps() / m.rate.fps()).round() as i64
    }

    fn file(&mut self, path: &Path) -> El {
        if let Some(i) = self.files.iter().position(|p| p == path) {
            return el("file").a("id", format!("file-{}", i + 1));
        }
        self.files.push(path.to_path_buf());
        let m = &self.plan.media[path];
        let mut inside = el("media");
        if m.wave.is_none() {
            inside = inside.c(el("video").c(look(m.size, m.rate, m.field)));
        }
        if m.channels() > 0 {
            let (depth, hz) = m.wave.as_ref().map_or((16, 48000), |w| (w.bits, w.hz));
            inside = inside.c(el("audio").c(el("samplecharacteristics").t("depth", depth).t("samplerate", hz)).t("channelcount", m.channels()));
        }
        el("file")
            .a("id", format!("file-{}", self.files.len()))
            .t("name", m.name())
            .t("pathurl", url(path, "file://localhost", "%3a"))
            .c(rate(m.rate))
            .t("duration", m.frames)
            .c(timecode(m.rate, m.drop(), m.start()))
            .c(inside)
    }

    /// piece のうち本番の a〜b だけを、段の at に置く
    fn clip(&mut self, p: &Piece, a: i64, b: i64, at: i64, name: &str, on: bool) -> El {
        self.clips += 1;
        let m = &self.plan.media[&p.path];
        let from = self.scale(m, p.src) + (a - p.start);
        el("clipitem")
            .a("id", format!("clip-{}", self.clips))
            .t("name", name)
            .t("enabled", if on { "TRUE" } else { "FALSE" })
            .t("duration", self.scale(m, m.frames))
            .c(rate(self.rate()))
            .t("start", at)
            .t("end", at + b - a)
            .t("in", from)
            .t("out", from + b - a)
            .c(self.file(&p.path))
            .c(el("sourcetrack").t("mediatype", "video").t("trackindex", 1))
    }

    fn dissolve(&self, c: &Cut) -> El {
        let fx = el("effect").t("name", "Cross Dissolve").t("effectid", "Cross Dissolve").t("effectcategory", "Dissolve").t("effecttype", "transition").t("mediatype", "video");
        el("transitionitem").c(rate(self.rate())).t("start", c.mix_at).t("end", c.mix_at + c.mix).t("alignment", "center").c(fx)
    }

    fn sequence(&self, id: &str, name: &str, tracks: Vec<El>, sound: Vec<El>) -> El {
        let video = el("video").c(el("format").c(look(self.show.size(), self.rate(), self.show.field()))).all(tracks);
        let audio = el("audio").t("numOutputChannels", 2).c(el("format").c(el("samplecharacteristics").t("depth", 16).t("samplerate", 48000))).all(sound);
        el("sequence")
            .a("id", id)
            .t("name", name)
            .t("duration", self.show.total)
            .c(rate(self.rate()))
            .c(timecode(self.rate(), self.show.clock.drop, self.show.origin))
            .c(el("media").c(video).c(audio))
    }

    /// PGM、カメラの順に並べる。ステレオの左右は同じ組の中だけでリンクする。
    fn sound(&mut self, tag: &str) -> Vec<El> {
        let mut tracks = Vec::new();
        let plan = self.plan;
        for group in self.audio.tracks(plan) {
            // PGMは従来のステレオ。元素材は3ch目以降も別の組で残す。
            let channels = if group.camera.is_none() { 2 } else {
                group.pieces.iter().map(|p| plan.media[&p.path].channels()).max().unwrap_or(0)
            };
            for first in (1..=channels).step_by(2) {
                let base = tracks.len();
                for ch in 1..=2 {
                    let mut track = el("track").a("currentExplodedTrackIndex", ch - 1).a("totalExplodedTrackCount", 2).a("premiereTrackType", "Stereo");
                    for (i, p) in group.pieces.iter().filter(|p| plan.media[&p.path].channels() >= first).enumerate() {
                        let m = &plan.media[&p.path];
                        let id = |side: usize| format!("{tag}-{}-{}", base + side, i + 1);
                        let name = group.camera.map_or_else(|| m.name(), |n| format!("{} · {}", plan.angles[&n].name, m.name()));
                        let mut c = el("clipitem").a("id", id(ch)).a("premiereChannelType", "stereo").t("name", name);
                        if group.muted { c = c.t("enabled", "FALSE") }
                        let from = self.scale(m, p.src);
                        c = c.t("duration", self.scale(m, m.frames)).c(rate(self.rate()))
                            .t("start", p.start).t("end", p.end).t("in", from).t("out", from + p.end - p.start).c(self.file(&p.path));
                        // モノラルなら、左右とも存在するチャンネルを使う。
                        let source = (first + ch - 1).min(m.channels());
                        c = c.c(el("sourcetrack").t("mediatype", "audio").t("trackindex", source));
                        for side in 1..=2 {
                            c = c.c(el("link").t("linkclipref", id(side)).t("mediatype", "audio").t("trackindex", base + side).t("clipindex", i + 1).t("groupindex", 1));
                        }
                        track = track.c(c);
                    }
                    tracks.push(track.t("outputchannelindex", ch));
                }
            }
        }
        tracks
    }

    /// どのカメラのファイルも切り替わらない区間に分ける
    fn groups(&self) -> Vec<(i64, i64)> {
        let mut edge: BTreeSet<i64> = self.plan.angles.values().flat_map(|a| a.pieces.iter().flat_map(|p| [p.start, p.end])).collect();
        edge.extend([0, self.show.total]);
        let v: Vec<i64> = edge.into_iter().collect();
        v.windows(2).map(|w| (w[0], w[1])).collect()
    }

    fn multicam(&mut self) -> El {
        let groups = self.groups();
        let mut track = el("track");
        for c in &self.plan.cuts {
            let Some(num) = c.angle else { continue };
            if c.mix > 0 {
                track = track.c(self.dissolve(c));
            }
            let first = groups.partition_point(|g| g.1 <= c.start);
            for (n, &(g0, g1)) in groups.iter().enumerate().skip(first).take_while(|(_, g)| g.0 < c.end) {
                let (a, b) = (c.start.max(g0), c.end.min(g1));
                let Some(p) = self.plan.at(num, a) else { continue };
                let mut item = self.clip(p, a, b, a, &self.plan.angles[&num].name, true);
                // マルチカムの中の位置は、その区間の頭から数える
                for k in &mut item.kids {
                    k.retime("duration", g1 - g0);
                    k.retime("in", a - g0);
                    k.retime("out", b - g0);
                }
                let mut multi = el("multiclip").a("id", format!("multi-{}", n + 1)).t("name", format!("{} {}", self.names.multicam, n + 1)).t("collapsed", "FALSE").t("synctype", 1);
                for (&cam, angle) in &self.plan.angles {
                    let Some(q) = self.plan.at(cam, g0) else { continue };
                    let id = format!("angle-{}-{cam}", n + 1);
                    let mut clip = el("clip").a("id", &id);
                    if !self.angles.contains(&id) {
                        self.angles.push(id);
                        let inner = self.clip(q, g0, g1, 0, &angle.name, true);
                        clip = clip.t("name", format!("{cam} {}", angle.name)).t("duration", g1 - g0).c(rate(self.rate())).t("in", 0).t("out", g1 - g0).t("defaultangle", cam);
                        clip = clip.c(el("media").c(el("video").c(el("track").c(inner))));
                    }
                    multi = multi.c(el("angle").t("activevideoangle", if cam == num { "TRUE" } else { "FALSE" }).t("activeaudioangle", "FALSE").c(clip));
                }
                track = track.c(item.c(multi));
            }
        }
        let sound = self.sound("multi-sound");
        self.sequence("sequence-1", &self.names.timeline, vec![track], sound)
    }

    fn stacked(&mut self) -> El {
        let cuts = &self.plan.cuts;
        let mut tracks = vec![];
        for (&num, angle) in &self.plan.angles {
            let mut track = el("track");
            for p in &angle.pieces {
                let mut marks: BTreeSet<i64> = cuts.iter().flat_map(|c| [c.start, c.end]).filter(|x| p.start < *x && *x < p.end).collect();
                marks.extend([p.start, p.end]);
                let v: Vec<i64> = marks.into_iter().collect();
                for w in v.windows(2) {
                    let on = cuts.iter().any(|c| c.start <= w[0] && w[0] < c.end && c.angle == Some(num));
                    let label = self.plan.media[&p.path].name();
                    track = track.c(self.clip(p, w[0], w[1], w[0], &label, on));
                }
            }
            tracks.push(track.t("enabled", "TRUE").t("locked", "FALSE"));
        }
        let sound = self.sound("stack-sound");
        self.sequence("sequence-2", &self.names.tracks, tracks, sound)
    }
}

pub fn write(show: &Show, plan: &Plan, names: &Names) -> String {
    write_with_audio(show, plan, names, Audio::Pgm)
}

pub fn write_with_audio(show: &Show, plan: &Plan, names: &Names, audio: Audio) -> String {
    document(show, plan, names, audio).page()
}

pub(super) fn document(show: &Show, plan: &Plan, names: &Names, audio: Audio) -> El {
    let mut d = Doc { show, plan, names, audio, files: vec![], clips: 0, angles: vec![] };
    let kids = el("children").c(d.multicam()).c(d.stacked());
    el("xmeml").a("version", "5").c(el("project").t("name", &names.timeline).c(kids))
}
