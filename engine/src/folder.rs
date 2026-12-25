//! 入れられたフォルダから、元素材の動画を集める。
use crate::atem::hidden;
use crate::show::Show;
use std::path::{Path, PathBuf};

const VIDEO: [&str; 14] = ["mov", "mp4", "mxf", "m4v", "mts", "m2ts", "m2t", "ts", "mpg", "avi", "mkv", "webm", "wmv", "3gp"];
/// カメラのRAW。同梱のFFmpegでは読めない。黙って飛ばさず、読めないと出すために拾う
const RAW: [&str; 6] = ["braw", "r3d", "crm", "ari", "arx", "nev"];

pub fn is_raw(p: &Path) -> bool {
    p.extension().is_some_and(|x| RAW.iter().any(|v| x.eq_ignore_ascii_case(v)))
}

pub fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|x| VIDEO.iter().any(|v| x.eq_ignore_ascii_case(v))) || is_raw(p)
}

fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(d) else { return };
    let mut all: Vec<PathBuf> = all.flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if hidden(&p) {
            continue;
        }
        if p.is_dir() {
            // カメラが作る小さい確認用の動画（ソニーのSubなど）は元素材ではない
            let skip = p.file_name().is_some_and(|n| ["sub", "thmbnl", "proxy", "proxies"].contains(&n.to_string_lossy().to_lowercase().as_str()));
            if deep < 8 && !skip {
                walk(&p, deep + 1, out);
            }
        } else if is_video(&p) {
            out.push(p);
        }
    }
}

/// スイッチャーが作った映像か。元素材を収録フォルダの中に置く人もいるので、フォルダごとは除かない。
fn from_switcher(p: &Path, root: &Path) -> bool {
    p.parent() == Some(root) || p.starts_with(root.join("Video ISO Files"))
}

/// 入れられた物の中の動画を、全部集める
pub fn all(given: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = vec![];
    for g in given {
        if g.is_dir() {
            walk(g, 0, &mut all);
        } else if is_video(g) && !hidden(g) {
            all.push(g.clone());
        }
    }
    all
}

/// 動画を集める。スイッチャーが作った映像と、同じ物の重なりは除く。
pub fn videos(given: &[PathBuf], show: &Show) -> Vec<PathBuf> {
    let mut all = all(given);
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let root = real(&show.root);
    let program: Vec<PathBuf> = show.program.iter().map(|p| real(&p.media.path)).collect();
    let mut seen: Vec<PathBuf> = vec![];
    all.retain(|p| {
        let r = real(p);
        if from_switcher(&r, &root) || program.contains(&r) || seen.contains(&r) {
            return false;
        }
        seen.push(r);
        true
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 収録フォルダの中に置いた元素材は拾う() {
        let root = Path::new("/a/本番");
        assert!(from_switcher(Path::new("/a/本番/本番 01.mp4"), root));
        assert!(from_switcher(Path::new("/a/本番/Video ISO Files/本番 CAM 1 01.mp4"), root));
        assert!(!from_switcher(Path::new("/a/本番/カメラ素材/カメラ1/A001.MOV"), root));
        assert!(!from_switcher(Path::new("/a/カメラ素材/A001.MOV"), root));
    }
}
