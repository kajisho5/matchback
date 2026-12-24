//! DaVinci Resolve がどこにあるか、動いているか、どうやって開くか。OSごとに違う所だけをここに置く。
#[cfg(not(windows))]
use crate::tools::command;
use std::path::PathBuf;
use std::time::Duration;

#[cfg(target_os = "macos")]
fn app() -> Option<PathBuf> {
    // 公式サイトから入れた物と、App Storeから入れた物で場所が違う
    ["/Applications/DaVinci Resolve/DaVinci Resolve.app", "/Applications/DaVinci Resolve Studio.app", "/Applications/DaVinci Resolve.app"].iter().map(PathBuf::from).find(|p| p.is_dir())
}

#[cfg(target_os = "macos")]
pub fn fuscript() -> Option<PathBuf> {
    app().map(|a| a.join("Contents/Libraries/Fusion/fuscript")).filter(|p| p.is_file())
}

/// 動いていれば、番号と、開いてからの時間
#[cfg(target_os = "macos")]
fn process() -> Option<(i64, Duration)> {
    let o = command("/bin/ps").args(["-axo", "pid=,etime=,comm="]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    let l = s.lines().map(str::trim).find(|l| l.ends_with("/Contents/MacOS/Resolve"))?;
    let mut w = l.split_whitespace();
    Some((w.next()?.parse().ok()?, elapsed(w.next()?)))
}

/// 動いていれば、開いてからの時間
#[cfg(target_os = "macos")]
pub fn running() -> Option<Duration> {
    process().map(|p| p.1)
}

/// ps の「日-時:分:秒」を読む
#[cfg(any(target_os = "macos", test))]
fn elapsed(s: &str) -> Duration {
    let (d, t) = s.split_once('-').unwrap_or(("0", s));
    let sec = t.split(':').fold(0u64, |a, x| a * 60 + x.parse::<u64>().unwrap_or(0));
    Duration::from_secs(d.parse::<u64>().unwrap_or(0) * 86400 + sec)
}

/// 話しかけてよいか。起動の途中に話しかけると、DaVinciが落ちることがある（Windowsで確認）。
///
/// Macでは窓の名前を見るのに許可が要るので、大きさだけを見る。起動画面は小さく、一覧や編集の画面は大きい。
/// 開いてしばらく経っていれば、しまってある窓や、別のデスクトップにある窓も数える。
#[cfg(target_os = "macos")]
pub fn ready() -> bool {
    let Some((pid, age)) = process() else { return false };
    mac::sizes(pid, age > Duration::from_secs(60)).iter().any(|(w, h)| *w >= 700.0 && *h >= 500.0)
}

/// 落ちたときは、Macでは動いている物の一覧からも消える
#[cfg(target_os = "macos")]
pub fn crashed() -> bool {
    false
}

/// 窓の大きさを調べるための、OSの決まった呼び出し
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void};
    type Ref = *const c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative: u32) -> Ref;
        fn CGRectMakeWithDictionaryRepresentation(dict: Ref, rect: *mut Rect) -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFArrayGetCount(a: Ref) -> isize;
        fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
        fn CFDictionaryGetValue(d: Ref, k: Ref) -> Ref;
        fn CFNumberGetValue(n: Ref, kind: isize, out: *mut c_void) -> bool;
        fn CFStringCreateWithCString(a: Ref, s: *const c_char, encoding: u32) -> Ref;
        fn CFRelease(x: Ref);
    }

    /// そのプログラムが持っている、ふつうの窓の大きさ。`all` なら、画面に出ていない窓も
    pub fn sizes(pid: i64, all: bool) -> Vec<(f64, f64)> {
        let mut out = vec![];
        unsafe {
            let key = |s: &std::ffi::CStr| CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), 0x0800_0100);
            let keys = [key(c"kCGWindowOwnerPID"), key(c"kCGWindowLayer"), key(c"kCGWindowBounds")];
            // 0 = すべて、1 = 画面に出ている物だけ
            let list = CGWindowListCopyWindowInfo(u32::from(!all), 0);
            if !list.is_null() {
                for i in 0..CFArrayGetCount(list) {
                    let d = CFArrayGetValueAtIndex(list, i);
                    let num = |k: Ref| {
                        let (v, mut n) = (CFDictionaryGetValue(d, k), 0i64);
                        (!v.is_null() && CFNumberGetValue(v, 4, &mut n as *mut i64 as *mut c_void)).then_some(n)
                    };
                    if num(keys[0]) != Some(pid) || num(keys[1]) != Some(0) {
                        continue;
                    }
                    let (b, mut r) = (CFDictionaryGetValue(d, keys[2]), Rect::default());
                    if !b.is_null() && CGRectMakeWithDictionaryRepresentation(b, &mut r) {
                        out.push((r.w, r.h));
                    }
                }
                CFRelease(list);
            }
            keys.iter().for_each(|k| CFRelease(*k));
        }
        out
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn 窓の一覧を取っても落ちない() {
            assert!(super::sizes(-1, true).is_empty());
            super::sizes(std::process::id() as i64, false);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn launch() -> std::io::Result<()> {
    let a = app().ok_or(std::io::ErrorKind::NotFound)?;
    command("/usr/bin/open").arg("-a").arg(a).status().map(|_| ())
}

#[cfg(target_os = "macos")]
pub fn to_front() {
    let _ = launch();
}

#[cfg(windows)]
fn home() -> PathBuf {
    let base = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).unwrap_or_else(|| "C:\\Program Files".into());
    PathBuf::from(base).join("Blackmagic Design").join("DaVinci Resolve")
}

#[cfg(windows)]
pub fn fuscript() -> Option<PathBuf> {
    Some(home().join("fuscript.exe")).filter(|p| p.is_file())
}

/// 話しかけてよいか。起動の途中と、閉じている最中に話しかけると、DaVinciが落ちることがある。
///
/// 起動画面の窓の名前は「Resolve」。プロジェクトの一覧か、編集の画面が出ていれば、立ち上がっている。
#[cfg(windows)]
pub fn ready() -> bool {
    !crashed() && windows().iter().any(|w| !w.title.is_empty() && w.title != "Resolve")
}

/// 落ちて、問題を知らせる案内を出しているか。案内は、落ちた物とは別のプログラムとして動く
#[cfg(windows)]
pub fn crashed() -> bool {
    pids().len() > 1
}

#[cfg(windows)]
struct Window {
    handle: windows_sys::Win32::Foundation::HWND,
    title: String,
    /// 大きさ。最小化した窓は小さく見えるので、いちばん大きいことにする
    area: i64,
    owned: bool,
}

/// DaVinciの、見えている窓
#[cfg(windows)]
fn windows() -> Vec<Window> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GW_OWNER, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
    struct Find {
        pid: u32,
        all: Vec<Window>,
    }
    unsafe extern "system" fn each(w: HWND, p: LPARAM) -> i32 {
        unsafe {
            let f = &mut *(p as *mut Find);
            let mut id = 0;
            GetWindowThreadProcessId(w, &mut id);
            if id == f.pid && IsWindowVisible(w) != 0 {
                let (mut r, mut t) = (std::mem::zeroed(), [0u16; 256]);
                GetWindowRect(w, &mut r);
                let n = GetWindowTextW(w, t.as_mut_ptr(), t.len() as i32).max(0) as usize;
                let area = if IsIconic(w) != 0 { i64::MAX } else { (r.right - r.left) as i64 * (r.bottom - r.top) as i64 };
                f.all.push(Window { handle: w, title: String::from_utf16_lossy(&t[..n]), area, owned: !GetWindow(w, GW_OWNER).is_null() });
            }
            1
        }
    }
    let Some(pid) = pids().first().copied() else { return vec![] };
    let mut f = Find { pid, all: vec![] };
    unsafe { EnumWindows(Some(each), &mut f as *mut Find as LPARAM) };
    f.all
}

/// 動いているDaVinciの番号
#[cfg(windows)]
fn pids() -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return vec![];
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = vec![];
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("Resolve.exe") {
                found.push(e.th32ProcessID);
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        found
    }
}

/// 動いていれば、開いてからの時間
#[cfg(windows)]
pub fn running() -> Option<Duration> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let id = *pids().first()?;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if h.is_null() {
            return Some(Duration::from_secs(0)); // 管理者として動いていて、時刻までは見えない
        }
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let [a, b, c, d] = &mut t;
        GetProcessTimes(h, a, b, c, d);
        CloseHandle(h);
        // 1601年から数えた100ナノ秒
        let born = ((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64) / 10_000_000;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() + 11_644_473_600;
        Some(Duration::from_secs(now.saturating_sub(born)))
    }
}

#[cfg(windows)]
pub fn launch() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let h = home();
    let mut c = std::process::Command::new(h.join("Resolve.exe"));
    // matchbackを閉じても、DaVinciは動き続ける
    c.creation_flags(0x0000_0008 | 0x0000_0200).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.current_dir(h).spawn().map(|_| ())
}

/// DaVinciの窓を前に出す
#[cfg(windows)]
pub fn to_front() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
    let Some(w) = windows().into_iter().filter(|w| !w.owned).max_by_key(|w| w.area) else { return };
    unsafe {
        if IsIconic(w.handle) != 0 {
            ShowWindow(w.handle, SW_RESTORE);
        }
        SetForegroundWindow(w.handle);
    }
}

// Linuxは開発用。環境変数で、DaVinciの代わりをするプログラムを指定できる。
#[cfg(not(any(windows, target_os = "macos")))]
mod fake {
    use super::*;
    pub fn fuscript() -> Option<PathBuf> {
        std::env::var_os("MATCHBACK_FUSCRIPT").map(PathBuf::from).filter(|p| p.is_file())
    }
    pub fn running() -> Option<Duration> {
        let p = PathBuf::from(std::env::var_os("MATCHBACK_DAVINCI")?);
        let t = std::fs::metadata(p).ok()?.modified().ok()?;
        Some(t.elapsed().unwrap_or_default())
    }
    pub fn ready() -> bool {
        running().is_some()
    }
    pub fn crashed() -> bool {
        false
    }
    pub fn launch() -> std::io::Result<()> {
        command(std::env::var_os("MATCHBACK_LAUNCH").unwrap_or_default()).spawn().map(|_| ())
    }
    pub fn to_front() {}
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use fake::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 経過時間を読む() {
        assert_eq!(elapsed("02:05"), Duration::from_secs(125));
        assert_eq!(elapsed("1-01:00:01"), Duration::from_secs(90001));
    }
}
