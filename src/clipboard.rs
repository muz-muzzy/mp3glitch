use crate::*;

// ───────────────────────────── clipboard ─────────────────────────────

/// Decode `%XX` escapes of a file:// URL.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A path of an existing file that is on the clipboard: Finder/Telegram file reference, or text that is a path / file URL.
pub fn clipboard_file() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("osascript")
            .args(["-e", "try", "-e", "POSIX path of (the clipboard as «class furl»)", "-e", "end try"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok();
        if let Some(o) = out.filter(|o| o.status.success()) {
            let t = String::from_utf8_lossy(&o.stdout);
            let p = PathBuf::from(t.trim_end_matches(['\n', '\r']));
            if !p.as_os_str().is_empty() && p.is_file() {
                return Some(p);
            }
        }
    }
    let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()?;
    let line = text.lines().next()?.trim().trim_matches(['"', '\'']);
    let path = match line.strip_prefix("file://") {
        Some(rest) => percent_decode(rest.strip_prefix("localhost").unwrap_or(rest)),
        None => line.to_string(),
    };
    // Windows file URLs look like file:///C:/dir/x.png
    let path = match path.strip_prefix('/') {
        Some(r) if cfg!(windows) && r.as_bytes().get(1) == Some(&b':') => r.to_string(),
        _ => path,
    };
    let p = expand_tilde(&path);
    p.is_file().then_some(p)
}

pub fn clipboard_image() -> Option<image::RgbImage> {
    let img = arboard::Clipboard::new().and_then(|mut c| c.get_image()).ok()?;
    let rgb: Vec<u8> = img.bytes.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    image::RgbImage::from_raw(img.width as u32, img.height as u32, rgb)
}

// ───────────────────────────── app ─────────────────────────────

