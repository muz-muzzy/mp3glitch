use crate::*;

// ───────────────────────────── pixel formats (pure Rust, no ffmpeg) ─────────────────────────────

/// Layouts that are converted in-process. Anything else (custom `pix_fmt` from a preset) falls back to ffmpeg.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PixFmt {
    Rgb24,
    Bgr24,
    Gbrp,
    Gray,
    Yuv444,
    Yuv420,
}

#[inline]
fn yuv420_chroma_dims(w: usize, h: usize) -> (usize, usize) {
    (w / 2 + w % 2, h / 2 + h % 2)
}

impl PixFmt {
    pub fn parse(s: &str) -> Option<PixFmt> {
        Some(match s {
            "rgb24" => PixFmt::Rgb24,
            "bgr24" => PixFmt::Bgr24,
            "gbrp" => PixFmt::Gbrp,
            "gray" => PixFmt::Gray,
            "yuv444p" => PixFmt::Yuv444,
            "yuv420p" => PixFmt::Yuv420,
            _ => return None,
        })
    }
    pub fn frame_len(self, w: usize, h: usize) -> usize {
        match self {
            PixFmt::Gray => w * h,
            PixFmt::Yuv420 => {
                let (cw, ch) = yuv420_chroma_dims(w, h);
                w * h + cw * ch * 2
            }
            _ => w * h * 3,
        }
    }
    /// Bytes per image row in the first plane — the unit a global shift is "wrapped" by.
    pub fn row_bytes(self, w: usize) -> usize {
        match self {
            PixFmt::Rgb24 | PixFmt::Bgr24 => w * 3,
            _ => w,
        }
    }
}

thread_local! {
    static SERIAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Pool workers already keep every core busy: inside them `par_rows` runs inline instead of spawning threads.
pub fn set_serial(on: bool) {
    SERIAL.with(|s| s.set(on));
}

/// Fill `out` row by row (`row_len` bytes each), splitting the rows across CPU cores for big frames.
pub fn par_rows(out: &mut [u8], row_len: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    if row_len == 0 || out.is_empty() {
        return;
    }
    let rows = out.len() / row_len;
    let n = if SERIAL.with(|s| s.get()) { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8) };
    if n <= 1 || rows < 2 || out.len() < (1 << 18) {
        for (y, r) in out.chunks_exact_mut(row_len).enumerate() {
            f(y, r);
        }
        return;
    }
    let per = rows.div_ceil(n);
    std::thread::scope(|s| {
        for (ci, chunk) in out.chunks_mut(per * row_len).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (k, r) in chunk.chunks_exact_mut(row_len).enumerate() {
                    f(ci * per + k, r);
                }
            });
        }
    });
}

#[inline]
pub fn clamp8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// BT.601 limited-range YCbCr -> RGB (what ffmpeg assumes for untagged yuv).
#[inline]
pub fn yuv_px(y: u8, u: u8, v: u8) -> [u8; 3] {
    let c = (y as i32 - 16) * 298;
    let (d, e) = (u as i32 - 128, v as i32 - 128);
    [clamp8((c + 409 * e + 128) >> 8), clamp8((c - 100 * d - 208 * e + 128) >> 8), clamp8((c + 516 * d + 128) >> 8)]
}

#[inline]
pub fn rgb_to_yuv_px(r: i32, g: i32, b: i32) -> [u8; 3] {
    [
        clamp8(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16),
        clamp8(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128),
        clamp8(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128),
    ]
}

/// RGB24 frame -> raw planar/packed bytes of `fmt`.
pub fn rgb_to_raw(fmt: PixFmt, rgb: &[u8], w: usize, h: usize) -> Vec<u8> {
    let px = |y: usize, x: usize| -> (i32, i32, i32) {
        let o = (y * w + x) * 3;
        (rgb[o] as i32, rgb[o + 1] as i32, rgb[o + 2] as i32)
    };
    let mut out = vec![0u8; fmt.frame_len(w, h)];
    let wh = w * h;
    match fmt {
        PixFmt::Rgb24 => out.copy_from_slice(rgb),
        PixFmt::Bgr24 => par_rows(&mut out, w * 3, |y, row| {
            for x in 0..w {
                let (r, g, b) = px(y, x);
                row[x * 3..x * 3 + 3].copy_from_slice(&[b as u8, g as u8, r as u8]);
            }
        }),
        PixFmt::Gbrp => {
            let (g, rest) = out.split_at_mut(wh);
            let (b, r) = rest.split_at_mut(wh);
            par_rows(g, w, |y, row| (0..w).for_each(|x| row[x] = px(y, x).1 as u8));
            par_rows(b, w, |y, row| (0..w).for_each(|x| row[x] = px(y, x).2 as u8));
            par_rows(r, w, |y, row| (0..w).for_each(|x| row[x] = px(y, x).0 as u8));
        }
        PixFmt::Gray => par_rows(&mut out, w, |y, row| {
            for x in 0..w {
                let (r, g, b) = px(y, x);
                row[x] = ((77 * r + 150 * g + 29 * b + 128) >> 8) as u8; // full range, like ffmpeg's `gray`
            }
        }),
        PixFmt::Yuv444 => {
            let (yp, rest) = out.split_at_mut(wh);
            let (up, vp) = rest.split_at_mut(wh);
            par_rows(yp, w, |y, row| (0..w).for_each(|x| { let (r, g, b) = px(y, x); row[x] = rgb_to_yuv_px(r, g, b)[0]; }));
            par_rows(up, w, |y, row| (0..w).for_each(|x| { let (r, g, b) = px(y, x); row[x] = rgb_to_yuv_px(r, g, b)[1]; }));
            par_rows(vp, w, |y, row| (0..w).for_each(|x| { let (r, g, b) = px(y, x); row[x] = rgb_to_yuv_px(r, g, b)[2]; }));
        }
        PixFmt::Yuv420 => {
            let (cw, ch) = yuv420_chroma_dims(w, h);
            let (yp, rest) = out.split_at_mut(wh);
            let (up, vp) = rest.split_at_mut(cw * ch);
            par_rows(yp, w, |y, row| (0..w).for_each(|x| { let (r, g, b) = px(y, x); row[x] = rgb_to_yuv_px(r, g, b)[0]; }));
            let avg = |cy: usize, cx: usize| -> [u8; 3] {
                let (mut r, mut g, mut b) = (2, 2, 2);
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let p = px((cy * 2 + dy).min(h.saturating_sub(1)), (cx * 2 + dx).min(w.saturating_sub(1)));
                    r += p.0; g += p.1; b += p.2;
                }
                rgb_to_yuv_px(r >> 2, g >> 2, b >> 2)
            };
            par_rows(up, cw, |y, row| (0..cw).for_each(|x| row[x] = avg(y, x)[1]));
            par_rows(vp, cw, |y, row| (0..cw).for_each(|x| row[x] = avg(y, x)[2]));
        }
    }
    out
}

/// Raw bytes of `fmt` (exactly `fmt.frame_len(w, h)` long) -> RGB24.
pub fn raw_to_rgb(fmt: PixFmt, raw: &[u8], w: usize, h: usize) -> Vec<u8> {
    let wh = w * h;
    let mut out = vec![0u8; wh * 3];
    par_rows(&mut out, w * 3, |y, row| match fmt {
        PixFmt::Rgb24 => row.copy_from_slice(&raw[y * w * 3..(y + 1) * w * 3]),
        PixFmt::Bgr24 => {
            let s = &raw[y * w * 3..(y + 1) * w * 3];
            for x in 0..w {
                row[x * 3] = s[x * 3 + 2];
                row[x * 3 + 1] = s[x * 3 + 1];
                row[x * 3 + 2] = s[x * 3];
            }
        }
        PixFmt::Gbrp => {
            let (g, b, r) = (&raw[y * w..], &raw[wh + y * w..], &raw[2 * wh + y * w..]);
            for x in 0..w {
                row[x * 3] = r[x];
                row[x * 3 + 1] = g[x];
                row[x * 3 + 2] = b[x];
            }
        }
        PixFmt::Gray => {
            for x in 0..w {
                let v = raw[y * w + x];
                row[x * 3..x * 3 + 3].copy_from_slice(&[v, v, v]);
            }
        }
        PixFmt::Yuv444 => {
            for x in 0..w {
                let i = y * w + x;
                row[x * 3..x * 3 + 3].copy_from_slice(&yuv_px(raw[i], raw[wh + i], raw[2 * wh + i]));
            }
        }
        PixFmt::Yuv420 => {
            let (cw, ch) = yuv420_chroma_dims(w, h);
            let uv = wh + cw * ch;
            for x in 0..w {
                let c = (y / 2) * cw + x / 2;
                row[x * 3..x * 3 + 3].copy_from_slice(&yuv_px(raw[y * w + x], raw[wh + c], raw[uv + c]));
            }
        }
    });
    out
}

/// ffmpeg fallbacks for pixel formats we don't convert ourselves.
pub fn ffmpeg_to_raw(tools: &Tools, rgb: &[u8], w: usize, h: usize, pix_fmt: &str) -> Result<Vec<u8>, String> {
    ffmpeg_to_raw_with(tools, rgb, w, h, pix_fmt, None).map_err(|e| e.to_string())
}

pub fn ffmpeg_to_raw_with(
    tools: &Tools,
    rgb: &[u8],
    w: usize,
    h: usize,
    pix_fmt: &str,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Vec<u8>, PipeError> {
    let mut c = tools.ffmpeg().map_err(PipeError::Failed)?;
    c.args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-i", "pipe:0", "-f", "rawvideo", "-pix_fmt", pix_fmt, "pipe:1"]);
    pipe_with(c, rgb, "image -> rawvideo", cancel, PIPE_TIMEOUT)
}

pub fn ffmpeg_to_rgb(tools: &Tools, raw: &[u8], w: usize, h: usize, pix_fmt: &str) -> Result<Vec<u8>, String> {
    ffmpeg_to_rgb_with(tools, raw, w, h, pix_fmt, None).map_err(|e| e.to_string())
}

pub fn ffmpeg_to_rgb_with(
    tools: &Tools,
    raw: &[u8],
    w: usize,
    h: usize,
    pix_fmt: &str,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Vec<u8>, PipeError> {
    let mut c = tools.ffmpeg().map_err(PipeError::Failed)?;
    c.args(["-f", "rawvideo", "-pix_fmt", pix_fmt, "-s", &format!("{w}x{h}"), "-i", "pipe:0", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]);
    pipe_with(c, raw, "rawvideo -> RGB", cancel, PIPE_TIMEOUT)
}

/// Linear-interpolation resample of u8 audio: what Output Rate != Input Rate does to the stream.
pub fn resample_u8(data: &[u8], from: u32, to: u32) -> Vec<u8> {
    let n = data.len();
    if n == 0 || from == to {
        return data.to_vec();
    }
    let m = (n as u64 * to as u64 / from as u64) as usize;
    let ratio = from as f64 / to as f64;
    (0..m)
        .map(|i| {
            let p = i as f64 * ratio;
            let k = p as usize;
            let fr = p - k as f64;
            let (a, b) = (data[k.min(n - 1)] as f64, data[(k + 1).min(n - 1)] as f64);
            (a + (b - a) * fr + 0.5) as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yuv420_frame_len_matches_written_bytes_for_odd_and_tiny_frames() {
        for (w, h) in [(2, 2), (3, 3), (1, 1), (1, 5), (5, 1), (0, 0)] {
            let rgb = vec![100u8; w * h * 3];
            let raw = rgb_to_raw(PixFmt::Yuv420, &rgb, w, h);
            assert_eq!(raw.len(), PixFmt::Yuv420.frame_len(w, h), "{w}x{h}");
            let out = raw_to_rgb(PixFmt::Yuv420, &raw, w, h);
            assert_eq!(out.len(), w * h * 3, "{w}x{h}");
        }
    }

    #[test]
    fn yuv420_even_layout_is_unchanged() {
        assert_eq!(PixFmt::Yuv420.frame_len(2, 2), 6);
        assert_eq!(PixFmt::Yuv420.frame_len(4, 2), 12);
        assert_eq!(PixFmt::Yuv420.frame_len(3, 3), 17);
        assert_eq!(PixFmt::Yuv420.frame_len(1, 1), 3);
    }

    #[test]
    fn yuv420_small_roundtrip_stays_close() {
        let rgb = [100u8, 150, 200];
        let raw = rgb_to_raw(PixFmt::Yuv420, &rgb, 1, 1);
        let back = raw_to_rgb(PixFmt::Yuv420, &raw, 1, 1);
        for (a, b) in rgb.iter().zip(&back) {
            assert!((*a as i32 - *b as i32).abs() <= 3, "{rgb:?} -> {back:?}");
        }
    }

    #[test]
    fn par_rows_ignores_empty_inputs() {
        let mut empty: Vec<u8> = vec![];
        par_rows(&mut empty, 0, |_, _| panic!("must not run"));
        par_rows(&mut empty, 4, |_, _| panic!("must not run"));
        let mut out = vec![0u8; 4];
        par_rows(&mut out, 0, |_, _| panic!("must not run"));
    }
}

// ───────────────────────────── render worker ─────────────────────────────
