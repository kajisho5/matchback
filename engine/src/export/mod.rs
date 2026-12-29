//! 編集ソフトごとのタイムラインの書き方
pub mod fcpxml;
pub mod xml;
pub mod xmeml;

use crate::{plan::Plan, show::Show, words::Names};
use std::path::Path;

/// 画面からの書き出し。XMLが出来上がるまで保存先は開かない。
pub fn save(show: &Show, plan: &Plan, names: &Names, premiere: bool, path: &Path, mut progress: impl FnMut(u8)) -> std::io::Result<()> {
    let xml = if premiere { xmeml::document(show, plan, names) } else { fcpxml::document(show, plan, &names.timeline, &names.multicam) };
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
            stamp: None,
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
        for premiere in [true, false] {
            let path = dir.path().join(if premiere { "show.xml" } else { "show.fcpxml" });
            std::fs::create_dir(&path).unwrap();
            let old = path.join("old");
            std::fs::write(&old, b"old").unwrap();
            let mut progress = Vec::new();
            assert!(save(&show, &plan, &names("test", false), premiere, &path, |n| progress.push(n)).is_err());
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
        for doc in [fcpxml::document(&show, &plan, "test", "multi"), xmeml::document(&show, &plan, &names)] {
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
}
