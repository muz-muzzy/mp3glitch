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
        "winget install ffmpeg  (или распакуй ffmpeg в C:\\ffmpeg\\bin); sox — с sourceforge.net/projects/sox"
    } else {
        "sudo apt install ffmpeg sox  (или dnf/pacman install ffmpeg sox)"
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
        let p = self.ffmpeg.as_ref().ok_or_else(|| format!("ffmpeg не найден ({})", install_hint()))?;
        let mut c = Command::new(p);
        c.args(["-hide_banner", "-loglevel", "error", "-y"]).env("PATH", &self.path_env);
        Ok(c)
    }
    pub fn sox(&self) -> Result<Command, String> {
        let p = self.sox.as_ref().ok_or_else(|| format!("sox не найден ({})", install_hint()))?;
        let mut c = Command::new(p);
        c.env("PATH", &self.path_env);
        Ok(c)
    }
}

/// Run `cmd` feeding `input` to stdin; return stdout. Input is written from a thread to avoid deadlocks.
pub fn pipe(mut cmd: Command, input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{what}: не удалось запустить: {e}"))?;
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
