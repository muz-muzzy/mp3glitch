use crate::*;

// ───────────────────────────── tools ─────────────────────────────

/// Finder/Dock launches get a minimal PATH, so look in the usual install locations first.
#[cfg(not(windows))]
pub const TOOL_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin"];
#[cfg(windows)]
pub const TOOL_DIRS: [&str; 2] = [r"C:\ffmpeg\bin", r"C:\Program Files\sox"];

pub fn find_tool(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    for d in TOOL_DIRS {
        let p = Path::new(d).join(&file);
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(&file)).find(|p| p.is_file())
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
    pub ffprobe: Option<PathBuf>,
    pub sox: Option<PathBuf>,
    pub path_env: std::ffi::OsString,
}

impl Tools {
    pub fn detect() -> Self {
        let mut dirs: Vec<PathBuf> = TOOL_DIRS.iter().map(PathBuf::from).collect();
        if let Some(p) = std::env::var_os("PATH") {
            dirs.extend(std::env::split_paths(&p));
        }
        Tools {
            ffmpeg: find_tool("ffmpeg"),
            ffprobe: find_tool("ffprobe"),
            sox: find_tool("sox"),
            path_env: std::env::join_paths(dirs).unwrap_or_default(),
        }
    }
    pub fn missing(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.ffmpeg.is_none() { v.push("ffmpeg"); }
        if self.ffprobe.is_none() { v.push("ffprobe"); }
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

/// Run `cmd` feeding `input` to stdin; return stdout. Input is written from a thread to avoid deadlocks.
pub fn pipe(mut cmd: Command, input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| trf(Tx::SpawnFailed, &[&what, &e]))?;
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let (out, err) = std::thread::scope(|s| {
        s.spawn(move || {
            let _ = stdin.write_all(input);
        });
        let e = s.spawn(move || {
            let mut v = Vec::new();
            let _ = stderr.read_to_end(&mut v);
            v
        });
        let mut o = Vec::new();
        let _ = stdout.read_to_end(&mut o);
        (o, e.join().unwrap_or_default())
    });
    let status = child.wait().map_err(|e| format!("{what}: {e}"))?;
    if !status.success() {
        let t = String::from_utf8_lossy(&err);
        let tail: Vec<&str> = t.lines().rev().take(4).collect();
        return Err(format!("{what}: {status}\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    Ok(out)
}

// ───────────────────────────── images ─────────────────────────────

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
            let ql = Command::new("qlmanage").arg("-p").arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if ql.is_ok() {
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
    no_window(&mut c);
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
