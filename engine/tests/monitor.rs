//! 同梱用に機能を絞る前のFFmpegで、左右が別の音声になったPGMを作って確かめる。
use engine::{media, tools};

#[test]
#[ignore = "素材の作成にlavfi付きのFFmpegが必要"]
fn 左が無音でも右は聞こえる() {
    let path = std::env::temp_dir().join(format!("matchback-test-{}.mov", std::process::id()));
    let made = tools::ffmpeg()
        .args(["-f", "lavfi", "-i", "color=size=64x64:rate=30:duration=1"])
        .args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=mono:d=1"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=1"])
        .args(["-map", "0:v", "-map", "1:a", "-map", "2:a", "-c:v", "mpeg4", "-c:a", "pcm_s16le", "-n"])
        .arg(&path).status().unwrap();
    assert!(made.success());
    let m = media::probe(&path).unwrap();
    let mut c = tools::ffmpeg();
    c.arg("-i").arg(&path);
    media::monitor_audio(&mut c, &m.audio, 48000);
    let out = c.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(m.audio, [1, 1]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.stdout.len(), 48000 * 8);
    let mut frames = out.stdout.chunks_exact(8);
    assert!(frames.clone().all(|b| b[..4] == [0; 4]));
    assert!(frames.any(|b| f32::from_le_bytes(b[4..].try_into().unwrap()).abs() > 0.1));
}

#[test]
#[ignore = "素材の作成にlavfi付きのFFmpegが必要"]
fn 左右のどちらが短くても長い方の末尾まで聞こえる() {
    for short in [0, 1] {
        let mut c = tools::ffmpeg();
        for side in 0..2 {
            let duration = if side == short { "0.4" } else { "1" };
            c.args(["-f", "lavfi", "-i", &format!("sine=sample_rate=48000:duration={duration}")]);
        }
        // 実際の素材と同じように音声2本を1つの入力にまとめる
        let path = std::env::temp_dir().join(format!("matchback-mono-{}-{short}.mov", std::process::id()));
        assert!(c.args(["-map", "0:a", "-map", "1:a", "-c:a", "pcm_s16le", "-n"]).arg(&path).status().unwrap().success());
        let mut c = tools::ffmpeg();
        c.arg("-i").arg(&path);
        media::monitor_audio(&mut c, &[1, 1], 48000);
        let out = c.args(["-f", "f32le", "-"]).output().unwrap();
        // 短い方が終わっている時刻から再生した場合も、長い方の音は出る
        let mut seek = tools::ffmpeg();
        seek.args(["-ss", "0.6", "-i"]).arg(&path);
        media::monitor_audio(&mut seek, &[1, 1], 19200);
        let tail = seek.args(["-f", "f32le", "-"]).output().unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(out.status.success() && tail.status.success());
        assert_eq!(tail.stdout.len(), 19200 * 8);
        assert!(tail.stdout.chunks_exact(8).any(|b| b[(1 - short) * 4..(1 - short) * 4 + 4] != [0; 4]));
        assert_eq!(out.stdout.len(), 48000 * 8);
        for side in 0..2 {
            let peak = |from: usize, to: usize| out.stdout[from * 8..to * 8].chunks_exact(8)
                .map(|b| f32::from_le_bytes(b[side * 4..side * 4 + 4].try_into().unwrap()).abs()).fold(0.0f32, f32::max);
            assert!(peak(0, 18000) > 0.1);
            if side == short {
                assert_eq!(peak(24000, 48000), 0.0);
            } else {
                assert_eq!(peak(0, 18000), peak(24000, 48000));
            }
        }
    }
}

#[test]
#[ignore = "素材の作成にlavfi付きのFFmpegが必要"]
fn 同じ名前で録り直しても別の動画を本線にしない() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dir = root.join("Video ISO Files");
    std::fs::create_dir(&dir).unwrap();
    let preview = root.join("A-preview.mov");
    assert!(tools::ffmpeg().args(["-f", "lavfi", "-i", "color=size=64x64:rate=30:duration=1", "-c:v", "mpeg4", "-n"])
        .arg(&preview).status().unwrap().success());
    let mut rows = String::new();
    for n in 1..=2 {
        let tc = format!("01:00:0{}:00", n - 1);
        std::fs::copy(&preview, dir.join(format!("Cam {n:02}.mov"))).unwrap();
        assert!(tools::ffmpeg().arg("-i").arg(&preview)
            .args(["-f", "lavfi", "-i", "sine=sample_rate=48000:duration=1", "-timecode", &tc, "-c:v", "copy", "-c:a", "pcm_s16le", "-n"])
            .arg(root.join(format!("Show {n:02}.mov"))).status().unwrap().success());
        let row = serde_json::json!({
            "masterTimecode": tc, "videoMode":"1080p30", "recordingId": n.to_string(),
            "sources": [{"type":"Video", "_index_":1, "file":"Video ISO Files/Cam.mov"}],
            "mixEffectBlocks": [{"_index_":0, "source":1, "onAir":true}]
        });
        rows.push_str(&format!("{row}\n"));
    }
    std::fs::write(root.join("Show.drp"), rows).unwrap();
    let show = engine::atem::load(root).unwrap();
    assert_eq!(show.total, 60);
    assert_eq!(show.cameras[&1].iso.len(), 2);
    assert_eq!(show.program.len(), 2);
    assert!(show.program.iter().all(|p| p.media.channels() == 1));
    std::fs::copy(root.join("Show 01.mov"), root.join("Show.mov")).unwrap();
    assert!(engine::atem::load(root).is_err());
}

#[test]
#[ignore = "素材の作成にlavfi付きのFFmpegが必要"]
fn 本線も元素材もなくても同名のカメラ別音声を書き出せる() {
    use engine::export::{self, Audio, fcpxml, xmeml};
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let video = root.join("Video ISO Files");
    let audio = root.join("Audio Source Files");
    fs::create_dir(&video).unwrap();
    fs::create_dir(&audio).unwrap();
    let wav = audio.join("Stage CAM 1 01.WAV");
    assert!(tools::ffmpeg().args(["-f", "lavfi", "-i", "color=size=64x64:rate=30:duration=2",
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=2", "-c:v", "mpeg4", "-c:a", "pcm_s16le"])
        .arg(video.join("Stage CAM 1 01.mov")).status().unwrap().success());
    assert!(tools::ffmpeg().args(["-f", "lavfi", "-i", "sine=frequency=660:sample_rate=48000:duration=1",
        "-ac", "2", "-c:a", "pcm_s24le", "-write_bext", "1", "-metadata", "time_reference=172800000"])
        .arg(&wav).status().unwrap().success());
    fs::copy(&wav, audio.join("unused.wav")).unwrap();
    fs::write(root.join("Stage.drp"), serde_json::json!({
        "videoMode":"1080p30", "masterTimecode":"01:00:00:00",
        "mixEffectBlocks":[{"_index_":0,"onAir":true,"source":1}],
        "sources":[{"_index_":1,"name":"Cam","type":"Video","file":"Video ISO Files/Stage CAM 1 01.mov"}]
    }).to_string()).unwrap();
    let show = engine::atem::load(root).unwrap();
    let plan = engine::plan::build(&show, &[]);
    assert!(show.program.is_empty());
    assert_eq!(plan.wav_audio[&1][0].end, 30);
    assert_eq!(plan.iso_audio[&1][0].end, 60);
    // Windowsでは .WAV を .wav でも開ける。実際に採用したパスでメディアを引く。
    let picked = &plan.wav_audio[&1][0].path;
    assert_eq!(picked.canonicalize().unwrap(), wav.canonicalize().unwrap());
    assert_eq!(plan.media[picked].start(), 108000);
    let names = engine::words::names("test", false);
    for mode in [Audio::Wav, Audio::Iso] {
        assert!(mode.check(&plan).is_ok());
        let xml = fcpxml::write_with_audio(&show, &plan, "test", "multi", mode);
        assert!(!xml.contains("unused.wav") && !xml.contains("PGM"));
        assert_eq!(xml.matches("<mc-angle ").count(), 1);
        let (angles, spine) = xml.split_once("<spine>").unwrap();
        assert_eq!(angles.contains("<audio "), mode == Audio::Iso);
        assert_eq!(spine.matches("<audio ").count(), 1);
        assert_eq!(xml.contains("hasVideo=\"0\" audioRate=\"48000\""), mode == Audio::Wav);
        for layout in [export::Layout::Separate, export::Layout::Tracks] {
            let doc = fcpxml::write_layout(&show, &plan, "test", "multi", mode, layout);
            assert_eq!(doc.contains("<multicam "), layout == export::Layout::Separate);
            assert_eq!(doc.matches("<audio ").count(), 1);
            assert_eq!(doc.matches("<video ").count(), 1);
            assert!(doc.split_once("<spine>").unwrap().1.contains("<audio "));
        }
        let prem = xmeml::write_with_audio(&show, &plan, &names, mode);
        assert_eq!(prem.contains("<depth>24</depth>"), mode == Audio::Wav);
    }
    fs::remove_file(&wav).unwrap();
    let path = root.join("target.fcpxml");
    fs::write(&path, "old").unwrap();
    assert!(export::save(&show, &plan, &names, export::Target::Davinci(export::Layout::Separate), Audio::Wav, &path, |_| {}).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    export::save(&show, &plan, &names, export::Target::Davinci(export::Layout::Separate), Audio::Iso, &path, |_| {}).unwrap();
    fs::write(&wav, "broken").unwrap();
    let show = engine::atem::load(root).unwrap();
    let plan = engine::plan::build(&show, &[]);
    assert!(Audio::Wav.check(&plan).is_err());
    assert!(Audio::Iso.check(&plan).is_ok());
}
