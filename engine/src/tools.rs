//! 同梱のFFmpegを探して動かす。元のファイルは読むだけで、書き込みは一切しない。
use crate::text;
use crate::trouble::{Result, Trouble};
use crate::words::Text;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// 「やめる」を、動いている処理の奥まで伝える。
#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    /// 止めた物を、続きから動かせるように戻す
    pub fn again(&self) {
        self.0.store(false, Ordering::Relaxed);
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.stopped() { Err(Trouble::Cancelled) } else { Ok(()) }
    }
}

static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

fn name(tool: &str) -> String {
    if cfg!(windows) { format!("{tool}.exe") } else { tool.to_string() }
}

/// FFmpegの場所。環境変数 → アプリと同じフォルダ → PATH（開発中だけ使う）の順に探す。
fn dir() -> Option<PathBuf> {
    DIR.get_or_init(|| {
        if let Some(d) = std::env::var_os("MATCHBACK_FFMPEG_DIR") {
            return Some(PathBuf::from(d));
        }
        let here = std::env::current_exe().ok()?.canonicalize().ok()?.parent()?.to_path_buf();
        here.join(name("ffmpeg")).is_file().then_some(here)
    })
    .clone()
}

/// 黒い画面を出さずに外のプログラムを動かす。
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.stdin(Stdio::null());
    c
}

pub fn ffmpeg() -> Command {
    let mut c = command(dir().map(|d| d.join(name("ffmpeg"))).unwrap_or_else(|| name("ffmpeg").into()));
    c.args(["-hide_banner", "-nostdin", "-v", "error"]);
    c
}

pub fn ffprobe() -> Command {
    let mut c = command(dir().map(|d| d.join(name("ffprobe"))).unwrap_or_else(|| name("ffprobe").into()));
    c.args(["-hide_banner", "-v", "error"]);
    c
}

/// 動かしたFFmpegを1つの組に入れる。アプリがどんな終わり方をしても、Windowsが組ごと終わらせる。
/// 残っていると ffmpeg.exe を書き換えられず、アプリを新しいバージョンに入れ替えられない。
#[cfg(windows)]
mod group {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::*;

    static JOB: OnceLock<usize> = OnceLock::new();

    fn job() -> HANDLE {
        *JOB.get_or_init(|| unsafe {
            let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut x: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            x.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(j, JobObjectExtendedLimitInformation, (&raw const x).cast(), size_of_val(&x) as u32);
            j as usize
        }) as HANDLE
    }

    pub fn add(c: &Child) {
        unsafe { AssignProcessToJobObject(job(), c.as_raw_handle() as HANDLE) };
    }

    fn alive() -> u32 {
        unsafe {
            let mut x: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            QueryInformationJobObject(job(), JobObjectBasicAccountingInformation, (&raw mut x).cast(), size_of_val(&x) as u32, std::ptr::null_mut());
            x.ActiveProcesses
        }
    }

    /// 動いているFFmpegを全部止めて、終わりきるのを待つ
    pub fn end_all() {
        let start = Instant::now();
        while alive() > 0 && start.elapsed() < Duration::from_secs(5) {
            unsafe { TerminateJobObject(job(), 1) };
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
#[cfg(windows)]
pub use group::end_all;

/// 動かしているプログラム。手放したら必ず止める。
pub struct Running {
    child: Child,
    err: Arc<Mutex<String>>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    pub fn start(c: Command) -> Result<Running> {
        // 困りごとの文は、頭の部分だけあれば足りる
        Running::with(c, 4000)
    }

    /// 文字の出力を keep バイトまで取っておく
    pub fn with(mut c: Command, keep: usize) -> Result<Running> {
        let most = keep;
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        let what = Path::new(c.get_program()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut child = c.spawn().map_err(|e| Trouble::Say(text!("{what}を起動できませんでした（{e}）。", "{what} couldn't be started ({e}).")))?;
        #[cfg(windows)]
        if matches!(&*what, "ffmpeg" | "ffprobe") {
            group::add(&child);
        }
        let err = Arc::new(Mutex::new(String::new()));
        let (mut pipe, keep) = (child.stderr.take().unwrap(), err.clone());
        let reader = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut s = keep.lock().unwrap();
                if s.len() < most {
                    s.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
            }
        });
        Ok(Running { child, err, reader: Some(reader) })
    }

    pub fn out(&mut self) -> &mut std::process::ChildStdout {
        self.child.stdout.as_mut().unwrap()
    }

    /// 出力を、別の所で読むために受け取る
    pub fn take_out(&mut self) -> std::process::ChildStdout {
        self.child.stdout.take().unwrap()
    }

    /// ここまでにプログラムが出した、困りごとの文
    pub fn said(&mut self) -> String {
        let _ = self.child.wait();
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
        self.err.lock().unwrap().trim().to_string()
    }

    /// 終わるのを待つ。うまくいかなかったら、プログラムが出した文を返す。
    pub fn finish(self) -> Result<()> {
        self.words().map(drop)
    }

    /// 終わるのを待って、文字の出力を返す
    pub fn words(mut self) -> Result<String> {
        drop(self.child.stdout.take());
        let status = self.child.wait()?;
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
        let s = self.err.lock().unwrap().trim().to_string();
        if status.success() {
            return Ok(s);
        }
        Err(Trouble::Say(if s.is_empty() { text!("処理が途中で止まりました（{status}）。", "The process stopped partway ({status}).") } else { Text::same(s) }))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 出力を最後まで読む。
pub fn read_all(c: Command, stop: &Stop) -> Result<Vec<u8>> {
    let mut run = Running::start(c)?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        stop.check()?;
        let n = run.out().read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    run.finish()?;
    Ok(out)
}

/// いっぱいになるまで読む。途中で終わったら読めたぶんの長さを返す。
pub fn fill(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}
