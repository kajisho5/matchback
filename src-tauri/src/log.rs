//! 起きたことの記録。困ったときに、使う人が自分で見たり、報告に付けたりするための物。外へは送らない。
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static TO: OnceLock<Mutex<PathBuf>> = OnceLock::new();
/// これより大きくなったら、古い物を1つだけ残して書き直す
const FULL: u64 = 1_000_000;

pub fn start(dir: &Path) {
    let _ = TO.set(Mutex::new(dir.join("matchback.log")));
    write(&format!("--- matchback {} {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        write(&format!("panic: {p}"));
        old(p);
    }));
}

pub fn file() -> Option<PathBuf> {
    TO.get().map(|t| t.lock().unwrap_or_else(|e| e.into_inner()).clone())
}

pub fn write(line: &str) {
    let Some(to) = TO.get() else { return };
    let to = to.lock().unwrap_or_else(|e| e.into_inner());
    if std::fs::metadata(&*to).is_ok_and(|m| m.len() > FULL) {
        let _ = std::fs::rename(&*to, to.with_extension("old.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&*to) {
        let _ = writeln!(f, "{} {line}", now());
    }
}

/// いまの時刻（世界標準時）
fn now() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (day, s) = (t.div_euclid(86400), t.rem_euclid(86400));
    // 1970年からの日数を、年月日に直す（Howard Hinnant の civil_from_days）
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}
