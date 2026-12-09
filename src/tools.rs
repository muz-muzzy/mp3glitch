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
