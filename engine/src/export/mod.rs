//! 編集ソフトごとのタイムラインの書き方
pub mod fcpxml;
pub mod xml;
pub mod xmeml;

use crate::{plan::{Kind, Piece, Plan}, show::Show, words::Names};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// DaVinci向け。音声の選択と、映像の並べ方を別々に決める。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Separate,
    Embedded,
    Tracks,
}

impl Layout {
    pub fn timeline(self, names: &Names) -> &str {
        if self == Self::Tracks { &names.tracks } else { &names.timeline }
    }
}

pub enum Target {
    Premiere,
    Davinci(Layout),
}

/// 編集ソフトへ渡す音声。モニター再生や同期に使う音声は変えない。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Audio {
    #[default]
    Pgm,
    Originals,
    Both,
    Wav,
    Iso,
}

struct Track<'a> {
    camera: Option<u32>,
    pieces: Vec<&'a Piece>,
    muted: bool,
}

impl Audio {
    fn includes(self, kind: Kind) -> bool {
        match kind {
            Kind::Original => matches!(self, Self::Originals | Self::Both),
            Kind::Program => matches!(self, Self::Pgm | Self::Both),
            Kind::Iso => false,
        }
    }

    fn inputs(self, plan: &Plan) -> Option<&std::collections::BTreeMap<u32, Vec<Piece>>> {
        match self {
            Self::Wav => Some(&plan.wav_audio),
            Self::Iso => Some(&plan.iso_audio),
            _ => None,
        }
    }

    /// 送信時に素材の開始TCを調べる対象。選んでいないWAVや差し替え済みのISOは入れない。
    pub(crate) fn used(self, plan: &Plan) -> Vec<&crate::media::Media> {
        let mut files = plan.used();
        if let Some(inputs) = self.inputs(plan) {
            files.extend(inputs.values().flatten().map(|p| &plan.media[&p.path]));
            files.sort_by(|a, b| a.path.cmp(&b.path));
            files.dedup_by(|a, b| a.path == b.path);
        }
        files
    }

    /// 映像と同じ断片を使い、カットやアングルの選択には連動させない。
    /// 元素材が途切れた区間のISO音声や、まだ位置の決まらない素材は入れない。
    fn tracks(self, plan: &Plan) -> Vec<Track<'_>> {
        if let Some(inputs) = self.inputs(plan) {
            // 複数のISOに同じミックスが入ることがある。最も長く収録された1台だけを有効にする。
            let main = inputs.iter().rev().max_by_key(|(_, v)| v.iter().map(|p| p.end - p.start).sum::<i64>()).map(|(&n, _)| n);
            return inputs.iter().map(|(&n, pieces)| Track {
                camera: Some(n), pieces: pieces.iter().collect(), muted: self == Self::Iso && main != Some(n),
            }).collect();
        }
        let mut tracks = Vec::new();
        let numbers = std::iter::once(plan.program).chain(plan.angles.keys().copied().filter(|&n| n != plan.program));
        for n in numbers {
            let pgm = n == plan.program;
            let kind = if pgm { Kind::Program } else { Kind::Original };
            if !self.includes(kind) { continue }
            let pieces: Vec<_> = plan.angles[&n].pieces.iter()
                .filter(|p| p.kind == kind && p.end > p.start && plan.media[&p.path].channels() > 0)
                .collect();
            if !pieces.is_empty() {
                tracks.push(Track { camera: (!pgm).then_some(n), pieces, muted: !pgm && self == Self::Both });
            }
        }
        tracks
    }

    pub(crate) fn track_count(self, plan: &Plan) -> usize {
        self.tracks(plan).len()
    }

    /// タイムラインに実際に配置できるPGM音声の有無と、音声のあるカメラの台数。
    pub fn sources(plan: &Plan) -> (bool, usize) {
        let tracks = Self::Both.tracks(plan);
        let pgm = tracks.first().is_some_and(|t| t.camera.is_none());
        (pgm, tracks.len() - usize::from(pgm))
    }

    /// 収録を開いたあとにWAVやISOが外れたり入れ替わったら、古い長さのまま使わない。
    pub(crate) fn check_files(self, plan: &Plan) -> std::io::Result<()> {
        for p in self.inputs(plan).into_iter().flat_map(|x| x.values().flatten()) {
            if let Some(stamp) = plan.media[&p.path].stamp {
                if crate::media::Stamp::read(&p.path) != Some(stamp) {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, p.path.display().to_string()));
                }
            }
        }
        Ok(())
    }

    /// 保存先を選んでいる間に素材が外れた場合も、無音のまま渡さない。
    pub fn check(self, plan: &Plan) -> Result<(), crate::words::Text> {
        if let Some(inputs) = self.inputs(plan) {
            if inputs.is_empty() {
                return Err(crate::text!("選択した収録音声がありません。音声を選び直してください。", "The selected recording audio is unavailable. Choose the audio again."));
            }
            return Ok(());
        }
        let (pgm, cameras) = Self::sources(plan);
        if self != Self::Pgm && cameras == 0 {
            return Err(crate::text!("同期した元素材に音声がありません。書き出す音声を選び直してください。", "No synced originals have audio. Choose the export audio again."));
        }
        if self != Self::Originals && !pgm && (cameras > 0 || !plan.wav_audio.is_empty() || !plan.iso_audio.is_empty()) {
            return Err(crate::text!("PGM収録に音声がありません。別の音声を選んでください。", "The PGM recording has no audio. Choose another audio source."));
        }
        Ok(())
    }
}

/// 画面からの書き出し。XMLが出来上がるまで保存先は開かない。
pub fn save(show: &Show, plan: &Plan, names: &Names, target: Target, audio: Audio, path: &Path, mut progress: impl FnMut(u8)) -> std::io::Result<()> {
    audio.check_files(plan)?;
    let xml = match target {
        Target::Premiere => xmeml::document(show, plan, names, audio),
        Target::Davinci(layout) => fcpxml::document(show, plan, layout.timeline(names), &names.multicam, audio, layout),
    };
    // 同じディスクで最後に置き換える。書き込みや置き換えの失敗時は元のXMLを残す。
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    xml.save(|| Ok(file.as_file_mut()), |n| {
        if n < 100 { progress(n) }
    })?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    progress(100);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{media::Media, plan, show::{Part, Shot, Source}, timecode::{Clock, Rate}, words::names};

    fn recording(streams: Vec<u32>) -> Show {
        let rate = Rate { num: 30, den: 1 };
        let media = |file: &str| Media {
            wave: None, stamp: None,
            path: file.into(), seconds: 10.0, rate, frames: 300, counted: true, size: (1920, 1080), tc: None,
            audio: streams.clone(), codec: "h264".into(), uneven: false, field: None, lead: 0.0, zero: 0.0, run_up: None,
        };
        Show {
            drp: None, root: "/Volumes/SSD".into(), name: "収録".into(), clock: Clock::new(rate, false), origin: 108000, total: 600,
            cameras: Default::default(), notes: vec![],
            program: vec![Part { media: media("1.mov"), start: 0 }, Part { media: media("2.mov"), start: 300 }],
            shots: vec![
                Shot { start: 0, end: 180, source: Source::Program("PGM".into()), mix: 0 },
                Shot { start: 180, end: 600, source: Source::Program("PGM".into()), mix: 0 },
            ],
        }
    }

    #[test]
    fn カメラの映像が欠けた区間だけ本線を使う() {
        let mut show = recording(vec![2]);
        let mut part = show.program[0].clone();
        part.media.path = "cam.mov".into();
        part.media.frames = 90;
        let mut tail = part.clone();
        tail.start = 120;
        show.cameras.insert(1, crate::show::Camera { iso: vec![part, tail], ..Default::default() });
        show.shots[0].source = Source::Camera(1);
        let p = plan::build(&show, &[]);
        assert_eq!(p.cuts.iter().map(|c| (c.start, c.end, c.angle)).collect::<Vec<_>>(),
            [(0, 90, Some(1)), (90, 120, Some(p.program)), (120, 180, Some(1)), (180, 600, Some(p.program))]);
        for k in 0..show.total {
            let c = p.cuts.iter().find(|c| c.start <= k && k < c.end).unwrap();
            assert!(p.at(c.angle.unwrap(), k).is_some());
        }
    }

    #[test]
    fn 分割収録の未判定の末尾を空白にしない() {
        let mut show = recording(vec![2]);
        show.cut(&[crate::cuts::Take { start: 0, end: 300, path: None }], |_| None);
        let plan = plan::build(&show, &[]);
        assert!(plan.cuts.iter().all(|c| c.angle == Some(plan.program)));
        let xml = fcpxml::write(&show, &plan, "test", "multi");
        assert!(!xml.contains("<gap "));
    }

    #[test]
    fn 分割した音声は開始位置を含むカットにつなぐ() {
        let show = recording(vec![1, 1]);
        let xml = fcpxml::write(&show, &plan::build(&show, &[]), "test", "multi");
        assert_eq!(xml.matches("audioSources=\"2\" audioChannels=\"2\"").count(), 2);
        let clips: Vec<_> = xml.split("<mc-clip ").skip(1).collect();
        assert_eq!(clips.len(), 2);
        for clip in clips {
            assert_eq!(clip.matches("Program Audio").count(), 1);
        }
        assert!(xml.contains("lane=\"-1\" offset=\"3610s\""));
    }

    #[test]
    fn モノラルの左右から存在しないチャンネルを参照しない() {
        let mut show = recording(vec![1]);
        show.program[0].media.audio.clear();
        let xml = xmeml::write(&show, &plan::build(&show, &[]), &names("test", false));
        let tracks: Vec<_> = xml.split("<sourcetrack>").skip(1).map(|s| s.split("</sourcetrack>").next().unwrap()).filter(|s| s.contains(">audio<")).collect();
        assert_eq!(tracks.len(), 4);
        assert!(tracks.iter().all(|s| s.contains("<trackindex>1</trackindex>")));
        assert!(!xml.contains("<clipindex>2</clipindex>"));
    }

    #[test]
    fn 置き換えが失敗しても前の中身を残す() {
        let show = recording(vec![2]);
        let plan = plan::build(&show, &[]);
        let dir = tempfile::tempdir().unwrap();
        for target in [Target::Premiere, Target::Davinci(Layout::Separate)] {
            let path = dir.path().join(if matches!(target, Target::Premiere) { "show.xml" } else { "show.fcpxml" });
            std::fs::create_dir(&path).unwrap();
            let old = path.join("old");
            std::fs::write(&old, b"old").unwrap();
            let mut progress = Vec::new();
            assert!(save(&show, &plan, &names("test", false), target, Audio::Pgm, &path, |n| progress.push(n)).is_err());
            assert_eq!(std::fs::read(old).unwrap(), b"old");
            assert_eq!(progress.last(), Some(&99));
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn 保存が成功したときだけ進捗を100にする() {
        let show = recording(vec![]);
        let plan = plan::build(&show, &[]);
        let names = names("test", false);
        for doc in [fcpxml::document(&show, &plan, "test", "multi", Audio::Pgm, Layout::Separate), xmeml::document(&show, &plan, &names, Audio::Pgm)] {
            let mut data = vec![];
            let mut values = vec![];
            doc.save(|| Ok(&mut data), |p| values.push(p)).unwrap();
            assert_eq!(data, doc.page().as_bytes());
            assert!(values.windows(2).all(|v| v[0] < v[1]));
            assert!(values.contains(&50));
            assert_eq!(values.last(), Some(&100));
            values.clear();
            assert!(doc.save(|| Ok(std::io::Cursor::new([0u8; 1])), |p| values.push(p)).is_err());
            assert!(!values.contains(&100));
        }
    }

    /// 30fpsの本番。1台目は60fpsで、元素材の1秒目から使う。2台目は途中から。
    /// どちらもPGMには映らない。ISOにも音声があるが、カメラの音には混ぜない。
    fn cameras() -> (Show, Plan) {
        use crate::matching::{Found, How, Status};
        let mut show = recording(vec![2]);
        let mut files = Vec::new();
        for n in 1..=3 {
            let mut iso = show.program[0].clone();
            iso.media.path = format!("iso-{n}.mov").into();
            let mut m = iso.media.clone();
            show.cameras.insert(n, crate::show::Camera { name: format!("Cam {n}"), iso: vec![iso], ..Default::default() });
            m.path = format!("original-{n}.mov").into();
            m.audio = match n { 1 => vec![1], 2 => vec![2, 2], _ => vec![] };
            if n == 1 {
                m.rate = Rate { num: 60, den: 1 };
                m.frames = 600;
                m.tc = Some("02:00:00:00".into());
            }
            files.push(Found { camera: Some(n), lag: if n == 1 { 1.0 } else { -7.0 }, how: How::Hand, status: Status::Matched, ..Found::new(m) });
        }
        let plan = plan::build(&show, &files.iter().collect::<Vec<_>>());
        (show, plan)
    }

    #[test]
    fn 頭出しとカットをまたぐ音声をカメラ別に残す() {
        let (show, plan) = cameras();
        assert_eq!(Audio::sources(&plan), (true, 2));
        let tracks = Audio::Both.tracks(&plan);
        assert_eq!(tracks.iter().map(|t| (t.camera, t.muted)).collect::<Vec<_>>(), [(None, false), (Some(1), true), (Some(2), true)]);
        assert_eq!(tracks[1].pieces.len(), 1);
        let p = tracks[1].pieces[0];
        assert_eq!((p.start, p.end, p.src), (0, 270, 60));
        let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", Audio::Both);
        let spine = xml.split_once("<spine>").unwrap().1;
        assert_eq!(spine.matches("<audio ").count(), 5);
        assert_eq!(spine.matches("enabled=\"0\"").count(), 2);
        assert_eq!(spine.matches("Program Audio").count(), 2);
        assert!(spine.contains("Cam 1 · original-1.mov\" lane=\"-2\" offset=\"3600s\" start=\"7201s\" duration=\"9s\""));
        assert!(spine.contains("Cam 2 · original-2.mov\" lane=\"-3\" offset=\"3607s\" start=\"0s\" duration=\"10s\""));
        assert!(!spine.contains("iso-") && !spine.contains("original-3.mov"));
        let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", Audio::Originals);
        assert_eq!(xml.split_once("<spine>").unwrap().1.matches("<audio ").count(), 3);
        assert!(!xml.contains("Program Audio") && !xml.contains("enabled=\"0\""));
        assert_eq!(fcpxml::write(&show, &plan, "test", "multi").split_once("<spine>").unwrap().1.matches("<audio ").count(), 2);
    }

    #[test]
    fn 映像だけのマルチカムも通常トラックも編集用音声を残す() {
        let (show, plan) = cameras();
        for mode in [Audio::Both, Audio::Originals, Audio::Pgm] {
            let render = |layout| fcpxml::write_layout(&show, &plan, "test", "multi", mode, layout);
            let before = render(Layout::Embedded);
            let video = render(Layout::Separate);
            let tracks = render(Layout::Tracks);
            let (resources, edit) = video.split_once("<spine>").unwrap();
            assert!(!resources.contains("<audio "));
            assert_eq!(edit, before.split_once("<spine>").unwrap().1);
            assert!(edit.contains("<mc-clip "));
            assert!(!tracks.contains("<mc") && !tracks.contains("<multicam") && !tracks.contains("<transition"));
            assert_eq!(tracks.matches("<video ").count(), video.matches("<video ").count());
            assert_eq!(tracks.matches("<audio ").count(), edit.matches("<audio ").count());
            assert_eq!(tracks.matches("enabled=\"0\"").count(), edit.matches("enabled=\"0\"").count());
            if mode != Audio::Pgm {
                assert!(tracks.contains("Cam 2 · original-2.mov\" lane=\"-"));
                assert!(tracks.contains("offset=\"7s\" start=\"0s\" duration=\"10s\""));
            }
        }
    }

    #[test]
    fn マルチカム内の音声も選択に従い二重再生しない() {
        let (show, plan) = cameras();
        for (mode, streams, tracks) in [(Audio::Pgm, 2, 1), (Audio::Originals, 3, 2), (Audio::Both, 5, 3)] {
            let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", mode);
            let (angles, spine) = xml.split_once("<spine>").unwrap();
            assert_eq!(mode.track_count(&plan), tracks);
            assert_eq!(angles.matches("<audio ").count(), streams);
            assert_eq!(spine.matches("<audio ").count(), streams);
            assert!(!angles.contains("enabled=\"0\""));
            assert_eq!(spine.matches("srcEnable=\"video\"").count(), plan.cuts.len() * 2);
            for clip in angles.split("<clip name=\"").skip(1) {
                let (name, body) = clip.split_once('"').unwrap();
                let body = body.split_once("</clip>").unwrap().0;
                let wanted = match name {
                    "original-1.mov" if mode != Audio::Pgm => 1,
                    "original-2.mov" if mode != Audio::Pgm => 2,
                    "1.mov" | "2.mov" if mode != Audio::Originals => 1,
                    _ => 0,
                };
                assert_eq!(body.matches("<audio ").count(), wanted, "{name}");
                let video = body.split_once("<video ").unwrap().1.split_once("/>").unwrap().0;
                for (i, sound) in body.split("<audio ").skip(1).enumerate() {
                    let sound = sound.split_once("/>").unwrap().0;
                    assert!(video.split_whitespace().all(|attr| sound.split_whitespace().any(|s| s == attr)));
                    assert!(sound.contains(&format!("lane=\"-{}\"", i + 1)));
                    assert_eq!(sound.contains("srcID=\"2\""), i == 1);
                }
            }
        }
    }

    #[test]
    fn 二時間を超える分数レートの収録でずれの補正を内外の音声にも反映する() {
        use crate::matching::{Found, Status};
        use crate::timecode::Sec;
        let mut show = recording(vec![2]);
        let rate = Rate { num: 60000, den: 1001 };
        show.clock = Clock::new(rate, true);
        show.origin = show.clock.frame("23:00:00;00").unwrap();
        show.total = 432000;
        show.program.truncate(1);
        let pgm = &mut show.program[0].media;
        pgm.rate = rate;
        pgm.frames = show.total;
        pgm.seconds = show.total as f64 / rate.fps();
        let mut m = pgm.clone();
        m.path = "stage.mov".into();
        m.rate.num /= 2;
        m.frames = show.total / 2 + 600;
        m.tc = Some("01:00:00;00".into());
        let camera = Found { camera: Some(1), lag: 1.001, slope: 0.00005, status: Status::Matched, ..Found::new(m) };
        show.cameras.insert(1, crate::show::Camera { name: "Cam".into(), ..Default::default() });
        show.shots = (0..360).map(|i| Shot {
            start: i * 1200, end: (i + 1) * 1200, mix: 0,
            source: if i % 2 == 0 { Source::Camera(1) } else { Source::Program("PGM".into()) },
        }).collect();
        let plan = plan::build(&show, &[&camera]);
        assert!(!plan.slips.is_empty());
        let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", Audio::Originals);
        let (angles, spine) = xml.split_once("<spine>").unwrap();
        let pieces = &plan.angles[&1].pieces;
        assert_eq!(angles.matches("<audio ").count(), pieces.len());
        assert_eq!(spine.matches("<audio ").count(), pieces.len());
        let mut next = 0;
        for p in pieces {
            assert_eq!(p.start, next);
            let start = Sec::frames(camera.media.start() + p.src, camera.media.rate);
            let duration = Sec::frames(p.end - p.start, rate);
            let position = Sec::frames(show.origin + p.start, rate);
            let source = format!("offset=\"{start}\" start=\"{start}\" duration=\"{duration}\"");
            assert_eq!(angles.matches(&source).count(), 1);
            assert_eq!(spine.matches(&source).count(), 1);
            assert!(spine.contains(&format!("offset=\"{position}\" start=\"{start}\" duration=\"{duration}\"")));
            next = p.end;
        }
        assert_eq!(next, show.total);
    }

    #[test]
    fn カメラ別wavは内部追加の指定でも映像の切り替えと編集用の音声だけを残す() {
        let mut show = recording(vec![2]);
        show.shots.clear();
        for n in 1..=4 {
            let mut video = show.program[0].clone();
            video.media.frames = 600;
            video.media.seconds = 20.0;
            video.media.tc = Some("01:00:00:00".into());
            video.media.path = format!("cam{n}.mp4").into();
            let mut wav = video.clone();
            wav.media.path.set_extension("wav");
            wav.media.tc = None;
            wav.media.audio = vec![if n % 2 == 0 { 1 } else { 2 }];
            wav.media.wave = Some(crate::media::WaveFormat { hz: 48000, bits: 24, samples: 960000 });
            show.cameras.insert(n, crate::show::Camera {
                name: format!("Cam{n}"), iso: vec![video], wav_parts: vec![wav], ..Default::default()
            });
            let end = i64::from(n) * 150;
            show.shots.push(Shot { start: end - 150, end, source: Source::Camera(n), mix: 0 });
        }
        show.program.clear();
        let plan = plan::build(&show, &[]);
        let write = |audio, layout| fcpxml::write_layout(&show, &plan, "test", "multi", audio, layout);
        let xml = write(Audio::Wav, Layout::Embedded);
        assert!(xml == write(Audio::Wav, Layout::Separate));
        let (angles, spine) = xml.split_once("<spine>").unwrap();
        assert_eq!(angles.matches("<mc-angle ").count(), 4);
        assert!(!angles.contains("<audio "));
        assert_eq!(spine.matches("<mc-clip ").count(), 4);
        assert_eq!(spine.matches("<audio ").count(), 4);
        assert!(!spine.contains("enabled=\"0\""));
        for n in 1..=4 {
            assert!(spine.contains(&format!("angleID=\"angle{n}\"")));
            assert!(spine.contains(&format!("cam{n}.wav")));
        }
        let tracks = write(Audio::Wav, Layout::Tracks);
        assert!(!tracks.contains("<multicam "));
        assert_eq!(tracks.matches("<audio ").count(), 4);
        let iso = write(Audio::Iso, Layout::Embedded);
        assert_eq!(iso.split_once("<spine>").unwrap().0.matches("<audio ").count(), 4);
    }

    #[test]
    fn 元素材に替わっても分割した収録の音声は元の位置を保つ() {
        use crate::matching::{Found, How, Status};
        let mut show = recording(vec![2]);
        let mut files = Vec::new();
        for n in 1..=2 {
            let mut camera = crate::show::Camera { name: format!("Cam{n}"), ..Default::default() };
            for (i, start) in [-30, 210, 440].into_iter().enumerate() {
                let mut part = show.program[0].clone();
                part.start = start;
                part.media.path = format!("cam{n}-{i}.mov").into();
                if n == 1 && i == 1 { part.media.audio.clear() }
                camera.iso.push(part.clone());
                if i == 1 { continue }
                part.media.path.set_extension("wav");
                part.media.wave = Some(crate::media::WaveFormat { hz: 48000, bits: 16, samples: 480000 });
                camera.wav_parts.push(part);
            }
            show.cameras.insert(n, camera);
            let mut m = show.program[0].media.clone();
            m.frames = 640;
            m.path = format!("external{n}.mov").into();
            m.tc = Some("02:00:00:00".into());
            files.push(Found { camera: Some(n), status: Status::Matched, how: How::Hand, lag: 1.0, ..Found::new(m) });
        }
        show.shots[0].source = Source::Camera(1);
        show.shots[1].source = Source::Camera(2);
        show.program.clear();
        let plan = plan::build(&show, &files.iter().collect::<Vec<_>>());
        assert_eq!(plan.wav_audio[&1].iter().map(|p| (p.start, p.end, p.src)).collect::<Vec<_>>(), [(0, 210, 30), (440, 600, 0)]);
        assert_eq!(Audio::Wav.used(&plan).len(), 6);
        assert_eq!(Audio::Originals.used(&plan).len(), 2);
        assert_eq!(Audio::Iso.used(&plan).len(), 7);
        let tracks = Audio::Iso.tracks(&plan);
        assert!(tracks[0].muted && !tracks[1].muted);
        let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", Audio::Wav);
        let (angles, spine) = xml.split_once("<spine>").unwrap();
        assert!(!angles.contains("<audio "));
        assert_eq!(spine.matches("<audio ").count(), 4);
        assert!(spine.contains("offset=\"3600s\" start=\"1s\" duration=\"7s\""));
        assert!(spine.contains("offset=\"10844/3s\" start=\"0s\" duration=\"16/3s\""));
        assert!(!xml.contains("cam1-1.wav") && !xml.contains("enabled=\"0\""));
    }

    #[test]
    fn カメラごとの左右のリンクと音声の有効状態は両シーケンスで同じ() {
        let (show, plan) = cameras();
        for (audio, count, muted) in [(Audio::Pgm, 4, 0), (Audio::Originals, 6, 0), (Audio::Both, 10, 6)] {
            let xml = xmeml::write_with_audio(&show, &plan, &names("test", false), audio);
            let sounds: Vec<_> = xml.split("<sequence ").skip(1).map(|s| s.rsplit_once("<audio>").unwrap().1).collect();
            assert_eq!(sounds.len(), 2);
            for sound in sounds {
                assert_eq!(sound.matches("<clipitem ").count(), count);
                assert_eq!(sound.matches("<enabled>FALSE</enabled>").count(), muted);
                assert_eq!(sound.contains("<name>1.mov</name>"), audio != Audio::Originals);
                if audio == Audio::Pgm { continue }
                assert_eq!(sound.matches("<start>0</start>\n").count(), if audio == Audio::Both { 4 } else { 2 });
                assert_eq!(sound.matches("<in>30</in>").count(), 2);
                assert_eq!(sound.matches("<out>300</out>").count(), if audio == Audio::Both { 10 } else { 6 });
                assert_eq!(sound.matches("<start>210</start>").count(), 4);
                assert!(!sound.contains("original-3.mov") && !sound.contains("iso-"));
                for id in sound.split("<linkclipref>").skip(1).map(|s| s.split('<').next().unwrap()) {
                    assert_eq!(sound.matches(&format!("id=\"{id}\"")).count(), 1);
                }
            }
        }
    }

    #[test]
    fn 選んだ音声がなくなったときに無音のまま進めない() {
        let (_, mut plan) = cameras();
        for p in &plan.angles[&plan.program].pieces {
            plan.media.get_mut(&p.path).unwrap().audio.clear();
        }
        assert_eq!(Audio::sources(&plan), (false, 2));
        assert!(Audio::Both.check(&plan).is_err() && Audio::Pgm.check(&plan).is_err());
        assert!(Audio::Originals.check(&plan).is_ok());
        for media in plan.media.values_mut() { media.audio.clear() }
        assert_eq!(Audio::sources(&plan), (false, 0));
        assert!(Audio::Originals.check(&plan).is_err());
    }
}
