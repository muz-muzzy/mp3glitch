use crate::*;

// ───────────────────────────── tools ─────────────────────────────

/// Finder/Dock launches get a minimal PATH, so look in the usual install locations first.
#[cfg(not(windows))]
pub const TOOL_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin"];
#[cfg(windows)]
pub const TOOL_DIRS: [&str; 2] = [r"C:\ffmpeg\bin", r"C:\Program Files\sox"];

/// Directories searched for the tools, best first: next to the executable (macOS `.app/Contents/MacOS`, portable
/// folders), the unpacked `bundle-tools` cache, the usual install locations, then `PATH`.
pub fn tool_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(d);
    }
    #[cfg(feature = "bundle-tools")]
    dirs.extend(bundled::ensure_extracted());
    dirs.extend(TOOL_DIRS.iter().map(PathBuf::from));
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    dirs
}

pub fn find_tool(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    dirs.iter().map(|d| d.join(&file)).find(|p| p.is_file())
}

/// `bundle-tools`: ffmpeg/sox embedded in the executable as a zip, unpacked once into a per-version cache directory.
#[cfg(feature = "bundle-tools")]
mod bundled {
    use super::*;

    static ARCHIVE: &[u8] = include_bytes!("../bundled_tools/tools.zip");

    fn cache_dir() -> Option<PathBuf> {
        #[cfg(windows)]
        let base = dirs::data_local_dir()?; // %LOCALAPPDATA%
        #[cfg(not(windows))]
        let base = dirs::cache_dir()?; // ~/.cache
        Some(base.join("mp3glitch").join("bin").join(env!("CARGO_PKG_VERSION")))
    }

    fn extract(dir: &Path) -> Result<(), String> {
        let e = |e: &dyn std::fmt::Display| e.to_string();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(ARCHIVE)).map_err(|x| e(&x))?;
        fs::create_dir_all(dir).map_err(|x| e(&x))?;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|x| e(&x))?;
            let Some(name) = f.enclosed_name().and_then(|n| n.file_name().map(|n| n.to_owned())) else { continue };
            if f.is_dir() {
                continue;
            }
            let out = dir.join(name);
            let mut w = fs::File::create(&out).map_err(|x| e(&x))?;
            std::io::copy(&mut f, &mut w).map_err(|x| e(&x))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).map_err(|x| e(&x))?;
            }
        }
        fs::write(dir.join(".ok"), b"").map_err(|x| e(&x))
    }

    /// The cache directory with the unpacked tools (extracted on first run); `None` if that failed.
    pub fn ensure_extracted() -> Option<PathBuf> {
        let dir = cache_dir()?;
        if dir.join(".ok").is_file() {
            return Some(dir);
        }
        // unpack beside the target and rename, so a crash or a second instance never sees half-written files
        let tmp = dir.with_extension(format!("tmp{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        if extract(&tmp).is_err() {
            let _ = fs::remove_dir_all(&tmp);
            return dir.join(".ok").is_file().then_some(dir);
        }
        if fs::rename(&tmp, &dir).is_err() {
            let _ = fs::remove_dir_all(&tmp); // another instance won the race
        }
        dir.join(".ok").is_file().then_some(dir)
    }
}

/// How to install the external tools on this OS.
pub fn install_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "brew install ffmpeg sox"
    } else if cfg!(windows) {
        tr(Tx::HintWindows)
    } else {
        tr(Tx::HintLinux)
    }
}

#[derive(Clone)]
pub struct Tools {
    pub ffmpeg: Option<PathBuf>,
    pub sox: Option<PathBuf>,
    pub path_env: std::ffi::OsString,
}

impl Tools {
    pub fn detect() -> Self {
        let dirs = tool_dirs();
        Tools {
            ffmpeg: find_tool(&dirs, "ffmpeg"),
            sox: find_tool(&dirs, "sox"),
            path_env: std::env::join_paths(dirs).unwrap_or_default(),
        }
    }
    pub fn missing(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.ffmpeg.is_none() { v.push("ffmpeg"); }
        if self.sox.is_none() { v.push("sox"); }
        v
    }
    pub fn ffmpeg(&self) -> Result<Command, String> {
        let p = self.ffmpeg.as_ref().ok_or_else(|| trf(Tx::ToolMissing, &[&"ffmpeg", &install_hint()]))?;
        let mut c = Command::new(p);
        no_window(&mut c);
        c.args(["-hide_banner", "-loglevel", "error", "-y"]).env("PATH", &self.path_env);
        Ok(c)
    }
    pub fn sox(&self) -> Result<Command, String> {
        let p = self.sox.as_ref().ok_or_else(|| trf(Tx::ToolMissing, &[&"sox", &install_hint()]))?;
        let mut c = Command::new(p);
        no_window(&mut c);
        c.env("PATH", &self.path_env);
        Ok(c)
    }
}

/// Upper bound for one ffmpeg/sox pipe call. A stuck child is killed instead of hanging the worker forever.
pub const PIPE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PipeError {
    Cancelled,
    Failed(String),
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PipeError::Cancelled => f.write_str("cancelled"),
            PipeError::Failed(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for PipeError {}

pub enum WaitOutcome {
    Exited(std::process::ExitStatus),
    Cancelled,
    TimedOut,
}

/// Wait for `child`, killing and reaping it when `cancel` becomes true or `timeout` elapses.
/// Polls so a long-running tool stays cancellable without blocking the caller.
pub fn wait_child(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
    cancel: Option<&dyn Fn() -> bool>,
) -> std::io::Result<WaitOutcome> {
    let now = Instant::now();
    let deadline = now.checked_add(timeout).unwrap_or(now + std::time::Duration::from_secs(86_400));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(WaitOutcome::Exited(status)),
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        }
        if cancel.is_some_and(|c| c()) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(WaitOutcome::Cancelled);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(WaitOutcome::TimedOut);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Kill a child and reap it so it cannot linger as a zombie.
pub fn kill_and_wait(child: &mut std::process::Child) -> std::io::Result<std::process::ExitStatus> {
    let _ = child.kill();
    child.wait()
}

/// Run `cmd` feeding `input` to stdin; return stdout. Input is written from a thread to avoid deadlocks.
pub fn pipe(cmd: Command, input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    pipe_with(cmd, input, what, None, PIPE_TIMEOUT).map_err(|e| e.to_string())
}

/// Like [`pipe`], but checks `cancel` while the child runs and kills it after `timeout`.
/// All child handles are drained concurrently, errors are surfaced, and the child is always waited for.
pub fn pipe_with(
    mut cmd: Command,
    input: &[u8],
    what: &str,
    cancel: Option<&dyn Fn() -> bool>,
    timeout: std::time::Duration,
) -> Result<Vec<u8>, PipeError> {
    if cancel.is_some_and(|c| c()) {
        return Err(PipeError::Cancelled);
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| PipeError::Failed(trf(Tx::SpawnFailed, &[&what, &e])))?;
    let (Some(mut stdin), Some(mut stdout), Some(mut stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = kill_and_wait(&mut child);
        return Err(PipeError::Failed(format!("{what}: stdio pipes unavailable")));
    };
    let (waited, wres, ores, eres) = std::thread::scope(|s| {
        let writer = s.spawn(move || {
            let res = stdin.write_all(input).and_then(|_| stdin.flush());
            drop(stdin);
            res
        });
        let out_reader = s.spawn(move || {
            let mut v = Vec::new();
            stdout.read_to_end(&mut v).map(|_| v)
        });
        let err_reader = s.spawn(move || {
            let mut v = Vec::new();
            stderr.read_to_end(&mut v).map(|_| v)
        });
        let waited = wait_child(&mut child, timeout, cancel);
        if waited.is_err() {
            let _ = kill_and_wait(&mut child);
        }
        let wres = writer.join().map_err(|_| format!("{what}: stdin writer panicked"));
        let ores = out_reader.join().map_err(|_| format!("{what}: stdout reader panicked"));
        let eres = err_reader.join().map_err(|_| format!("{what}: stderr reader panicked"));
        (waited, wres, ores, eres)
    });

    let wres = wres.map_err(PipeError::Failed)?;
    let ores = ores.map_err(PipeError::Failed)?;
    let eres = eres.map_err(PipeError::Failed)?;
    let status = match waited {
        Ok(WaitOutcome::Exited(status)) => status,
        Ok(WaitOutcome::Cancelled) => return Err(PipeError::Cancelled),
        Ok(WaitOutcome::TimedOut) => {
            return Err(PipeError::Failed(format!("{what}: timed out after {:.1} s", timeout.as_secs_f64())));
        }
        Err(e) => return Err(PipeError::Failed(format!("{what}: {e}"))),
    };
    let err = match eres {
        Ok(v) => v,
        Err(e) if status.success() => return Err(PipeError::Failed(format!("{what}: stderr: {e}"))),
        Err(_) => Vec::new(),
    };
    if !status.success() {
        let t = String::from_utf8_lossy(&err);
        let tail: Vec<&str> = t.lines().rev().take(4).collect();
        return Err(PipeError::Failed(format!("{what}: {status}\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n"))));
    }
    if let Err(e) = wres {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            return Err(PipeError::Failed(format!("{what}: stdin: {e}")));
        }
    }
    match ores {
        Ok(v) => Ok(v),
        Err(e) => Err(PipeError::Failed(format!("{what}: stdout: {e}"))),
    }
}

// ───────────────────────────── images ─────────────────────────────

/// Save atomically as `<dir>/glitch_<timestamp>[_N].<ext>` without replacing an existing file.
/// `write` gets a temporary path in `dir` with the final extension (so image/ffmpeg encoders see the right format);
/// it becomes visible only after a successful write, and on failure/cancel the temporary file is removed.
pub fn save_unique(dir: &Path, ext: &str, write: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    let ext = ext.trim_start_matches('.');
    if ext.is_empty() || ext.contains(['/', '\\']) {
        return Err(format!("invalid file extension: {ext:?}"));
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let suffix = format!(".{ext}");
    let tmp = tempfile::Builder::new().prefix(".glitch-").suffix(&suffix).tempfile_in(dir).map_err(|e| e.to_string())?;
    let mut tmp = tmp.into_temp_path();
    write(tmp.as_ref())?;
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    for n in 0u32..100_000 {
        let name = if n == 0 { format!("glitch_{ts}{suffix}") } else { format!("glitch_{ts}_{n}{suffix}") };
        let dest = dir.join(name);
        match tmp.persist_noclobber(&dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.path,
            Err(e) => return Err(e.error.to_string()),
        }
    }
    Err("could not find a unique file name".into())
}

/// Spawn a detached helper and reap it on a background thread so it never stays a zombie.
fn spawn_detached(mut c: Command) -> bool {
    no_window(&mut c);
    let Ok(child) = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let child = Arc::new(std::sync::Mutex::new(Some(child)));
    let reaper_child = child.clone();
    let reaper = std::thread::Builder::new().name("external-open".into()).spawn(move || {
        if let Some(mut c) = reaper_child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = c.wait();
        }
    });
    if reaper.is_err() {
        // Thread creation failed (extremely unlikely): reap here instead of leaking a zombie.
        if let Some(mut c) = child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = c.wait();
        }
    }
    true
}

/// Windows: don't flash a console window for child processes of the GUI app.
pub fn no_window(c: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = c;
}

/// Open a file in the system's default app, or (`reveal`) show it in the file manager.
pub fn open_external(path: &Path, reveal: bool) {
    let mut c;
    #[cfg(target_os = "macos")]
    {
        // Preview.app plays a GIF as a slideshow of frames; Quick Look animates it.
        let gif = !reveal && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"));
        if gif {
            let mut ql = Command::new("qlmanage");
            ql.arg("-p").arg(path);
            if spawn_detached(ql) {
                return;
            }
        }
        c = Command::new("open");
        if reveal { c.arg("-R"); }
        c.arg(path);
    }
    #[cfg(target_os = "windows")]
    {
        if reveal {
            c = Command::new("explorer");
            c.arg(format!("/select,{}", path.display()));
        } else {
            c = Command::new("cmd");
            c.args(["/C", "start", ""]).arg(path);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        c = Command::new("xdg-open");
        c.arg(if reveal { path.parent().unwrap_or(path) } else { path });
    }
    spawn_detached(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_unique_publishes_and_avoids_collisions() {
        let dir = tempfile::tempdir().unwrap();
        let now = chrono::Local::now();
        let mut preexisting = Vec::new();
        for i in 0..10 {
            let ts = (now.clone() + chrono::Duration::seconds(i)).format("%Y%m%d_%H%M%S").to_string();
            let p = dir.path().join(format!("glitch_{ts}.txt"));
            fs::write(&p, "old").unwrap();
            preexisting.push(p);
        }
        let out = save_unique(dir.path(), "txt", |p| {
            assert_eq!(p.extension().and_then(|e| e.to_str()), Some("txt"));
            fs::write(p, "new").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&out).unwrap(), "new");
        assert!(!preexisting.contains(&out));
        for p in &preexisting {
            assert_eq!(fs::read_to_string(p).unwrap(), "old");
        }
        let out2 = save_unique(dir.path(), ".txt", |p| fs::write(p, "second").map_err(|e| e.to_string())).unwrap();
        assert_ne!(out, out2);
        assert_eq!(fs::read_to_string(&out).unwrap(), "new");
        assert_eq!(fs::read_to_string(&out2).unwrap(), "second");
    }

    #[test]
    fn save_unique_removes_temp_on_failure() {
        let dir = tempfile::tempdir().unwrap();
        let err = save_unique(dir.path(), "png", |_| Err("write failed".into())).unwrap_err();
        assert_eq!(err, "write failed");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn save_unique_rejects_empty_or_nested_ext() {
        let dir = tempfile::tempdir().unwrap();
        assert!(save_unique(dir.path(), "", |_| Ok(())).is_err());
        assert!(save_unique(dir.path(), "a/b", |_| Ok(())).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn pipe_with_times_out_and_kills_child() {
        let mut c = Command::new("sleep");
        c.arg("5");
        let t = Instant::now();
        let err = pipe_with(c, &[], "sleep", None, std::time::Duration::from_millis(120)).unwrap_err();
        assert!(matches!(&err, PipeError::Failed(e) if e.contains("timed out")), "{err:?}");
        assert!(t.elapsed() < std::time::Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn pipe_with_cancels_and_kills_child() {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let f = flag.clone();
        let setter = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            f.store(true, Ordering::SeqCst);
        });
        let cancel = || flag.load(Ordering::SeqCst);
        let cancel_fn: &dyn Fn() -> bool = &cancel;
        let mut c = Command::new("sleep");
        c.arg("5");
        let t = Instant::now();
        let err = pipe_with(c, &[], "sleep", Some(cancel_fn), std::time::Duration::from_secs(5)).unwrap_err();
        assert_eq!(err, PipeError::Cancelled);
        assert!(t.elapsed() < std::time::Duration::from_secs(3));
        setter.join().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn pipe_reports_io_and_exit_status() {
        let mut c = Command::new("sh");
        c.args(["-c", "cat"]);
        assert_eq!(pipe(c, b"hello", "cat").unwrap(), b"hello");

        let mut c = Command::new("sh");
        c.args(["-c", "printf boom >&2; exit 7"]);
        let err = pipe(c, &[], "failing").unwrap_err();
        assert!(err.contains("failing") && err.contains("7") && err.contains("boom"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn pipe_checks_cancel_before_spawn() {
        let c = Command::new("__mp3glitch_missing_tool__");
        let cancel = || true;
        let cancel_fn: &dyn Fn() -> bool = &cancel;
        let err = pipe_with(c, &[], "never", Some(cancel_fn), std::time::Duration::from_secs(1)).unwrap_err();
        assert_eq!(err, PipeError::Cancelled);
    }
}
