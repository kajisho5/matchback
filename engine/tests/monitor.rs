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
    media::monitor_audio(&mut c, &m.audio);
    let out = c.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(m.audio, [1, 1]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.stdout.len(), 48000 * 8);
    let mut frames = out.stdout.chunks_exact(8);
    assert!(frames.clone().all(|b| b[..4] == [0; 4]));
    assert!(frames.any(|b| f32::from_le_bytes(b[4..].try_into().unwrap()).abs() > 0.1));
}
