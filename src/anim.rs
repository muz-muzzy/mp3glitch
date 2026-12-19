//! Looping GIF / MP4 generator: unlocked parameters and masks of every layer oscillate around their current values.
//! Runs on its own thread with its own stage-1 cache, so the live preview worker is untouched.

use crate::*;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum AnimFormat {
    #[default]
    Gif,
    Mp4,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Smooth,
    Glitch,
}

/// How the masks change over the loop.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum MaskEvolutionMode {
    /// Smooth drift, scale and wave distortion of the original shape.
    #[default]
    Warp,
    /// Signed-distance-field morph into another random shape and back.
    Morph,
    /// Held shapes that jump to a new position / size in beat with the frames.
    Shift,
}

/// Export size presets: longest side in px (0 = original).
pub const RES_PRESETS: [u32; 4] = [0, 1080, 720, 480];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct AnimCfg {
    pub format: AnimFormat,
    /// Full mode re-runs codec + SoX for every frame; Fast animates only in-memory parameters.
    pub full: bool,
    pub frames: u32,
    pub fps: u32,
    /// Parameter deviation, % of each parameter's span.
    pub amp: u32,
    /// Mask evolution strength, %.
    pub mask_pct: u32,
    pub motion: Motion,
    pub mask_mode: MaskEvolutionMode,
    /// Longest side of the exported frames in px; 0 = original size.
    pub max_side: u32,
    /// Open the finished file in the default viewer.
    pub open_when_done: bool,
}

impl Default for AnimCfg {
    fn default() -> Self {
        AnimCfg { format: AnimFormat::Gif, full: false, frames: 32, fps: 20, amp: 30, mask_pct: 20, motion: Motion::Smooth, mask_mode: MaskEvolutionMode::Warp, max_side: 720, open_when_done: true }
    }
}

impl AnimCfg {
    pub fn sanitize(&mut self) {
        self.frames = self.frames.clamp(16, 60);
        self.fps = self.fps.clamp(10, 30);
        self.amp = self.amp.min(100);
        self.mask_pct = self.mask_pct.min(100);
        if !RES_PRESETS.contains(&self.max_side) {
            self.max_side = 720;
        }
    }

    /// Frame size for a source of `w`×`h` (even numbers, aspect kept, never upscaled).
    pub fn out_size(&self, w: u32, h: u32) -> (u32, u32) {
        let even = |v: u32| v.max(2) & !1;
        let long = w.max(h);
        if self.max_side == 0 || long <= self.max_side {
            return (even(w), even(h));
        }
        let k = self.max_side as f32 / long as f32;
        (even((w as f32 * k) as u32), even((h as f32 * k) as u32))
    }

    /// Held positions per loop in `Shift` mask mode.
    fn shift_steps(&self) -> u32 {
        (self.frames / 4).max(4)
    }

    /// Number of held steps per loop in `Glitch` motion.
    fn steps(&self) -> u32 {
        (self.frames / 3).max(4)
    }

    /// Value in -1..=1 for parameter `k` of the layer with `seed`, at loop position `t` (0..1). Periodic in `t`.
    fn osc(&self, t: f32, seed: u64, k: u64) -> f32 {
        match self.motion {
            Motion::Smooth => (std::f32::consts::TAU * (t + hash01(seed, k))).sin(),
            Motion::Glitch => {
                let s = self.steps();
                let seg = (t * s as f32).floor() as u64 % s as u64;
                hash01(seed ^ 0xABCD, k * 131 + seg) * 2.0 - 1.0
            }
        }
    }
}

const K_SHIFT: u64 = 1;
const K_RGB: u64 = 2;
const K_CRUSH: u64 = 5;
const K_OPACITY: u64 = 6;
const K_BITRATE: u64 = 7;
const K_RATE: u64 = 8;
const K_OUT: u64 = 9;
const K_FX: u64 = 100;

/// Mask morph data per layer id, prepared once before the frames are rendered.
pub enum MaskPlan {
    Bitmap(MorphPlan),
    Rect([f32; 4]),
}

pub type AnimPlan = BTreeMap<u64, MaskPlan>;

fn shift_mask(m: &Mask, cfg: &AnimCfg, strength: f32, t: f32, seed: u64) -> Mask {
    let steps = cfg.shift_steps();
    let seg = (t * steps as f32).floor() as u64 % steps as u64;
    if seg == 0 || strength <= 0.0 || matches!(m.shape, Shape::Full) {
        return m.clone(); // segment 0 is the original, so the loop closes
    }
    let h = |k: u64| hash01(seed ^ 0x51F7, seg * 17 + k) * 2.0 - 1.0;
    let (dx, dy, sc) = (h(1) * 0.5 * strength, h(2) * 0.5 * strength, 1.0 + h(3) * 0.7 * strength);
    let shape = match &m.shape {
        Shape::Rect(r) => {
            let (cx, cy, w, hh) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0, (r[2] - r[0]) * sc, (r[3] - r[1]) * sc);
            let (w, hh) = (w.clamp(0.01, 1.0), hh.clamp(0.01, 1.0));
            let (cx, cy) = ((cx + dx).clamp(w / 2.0, 1.0 - w / 2.0), (cy + dy).clamp(hh / 2.0, 1.0 - hh / 2.0));
            Shape::Rect([cx - w / 2.0, cy - hh / 2.0, cx + w / 2.0, cy + hh / 2.0])
        }
        Shape::Bitmap(b) => Shape::Bitmap(Arc::new(b.warped(dx, dy, sc, 0.0, 0.0))),
        Shape::Full => Shape::Full,
    };
    Mask { shape, invert: m.invert, feather: m.feather }
}

fn morph_mask(m: &Mask, plan: Option<&MaskPlan>, k: f32) -> Mask {
    let shape = match (&m.shape, plan) {
        (Shape::Bitmap(_), Some(MaskPlan::Bitmap(p))) if k > 0.0 => Shape::Bitmap(Arc::new(p.at(k))),
        (Shape::Rect(r), Some(MaskPlan::Rect(t))) => {
            let l = |a: f32, b: f32| a + (b - a) * k;
            Shape::Rect([l(r[0], t[0]), l(r[1], t[1]), l(r[2], t[2]), l(r[3], t[3])])
        }
        (s, _) => s.clone(),
    };
    Mask { shape, invert: m.invert, feather: m.feather }
}

/// Prepare the distance fields / target rectangles of the Morph mode.
fn build_plan(layers: &[Layer], cfg: &AnimCfg, img: (u32, u32)) -> AnimPlan {
    let mut plan = AnimPlan::new();
    if cfg.mask_mode != MaskEvolutionMode::Morph {
        return plan;
    }
    for l in layers {
        let seed = l.id.wrapping_mul(1000).wrapping_add(7);
        match &l.mask.shape {
            Shape::Bitmap(b) => { plan.insert(l.id, MaskPlan::Bitmap(MorphPlan::new(b, seed, img))); }
            Shape::Rect(r) => {
                let (w, h) = (hash01(seed, 71) * 0.5 + 0.15, hash01(seed, 72) * 0.5 + 0.15);
                let (x, y) = (hash01(seed, 73) * (1.0 - w), hash01(seed, 74) * (1.0 - h));
                let _ = r;
                plan.insert(l.id, MaskPlan::Rect([x, y, x + w, y + h]));
            }
            Shape::Full => {}
        }
    }
    plan
}

/// One layer of frame `t` (0..1): animated parameters, opacity and mask; locked parameters stay as they are.
pub fn frame_layer(l: &Layer, t: f32, cfg: &AnimCfg, plan: &AnimPlan) -> LayerJob {
    let amp = cfg.amp as f32 / 100.0;
    let strength = cfg.mask_pct as f32 / 100.0;
    // glitch: masks jump between held shapes; smooth: continuous
    let tm = match cfg.motion {
        Motion::Smooth => t,
        Motion::Glitch => (t * cfg.steps() as f32).floor() / cfg.steps() as f32,
    };
    let env = 0.5 - 0.5 * (std::f32::consts::TAU * tm).cos();
    {
        let seed = l.id.wrapping_mul(1000).wrapping_add(7);
        let o = |k: u64| cfg.osc(t, seed, k);
        let lk = &l.locks;
        let mut p = l.params.clone();
        if !lk.shift {
            p.shift = (p.shift as f32 + amp * 9000.0 * o(K_SHIFT)).abs() as u32;
        }
        for (i, (c, locked)) in [(&mut p.r_shift, lk.r_shift), (&mut p.g_shift, lk.g_shift), (&mut p.b_shift, lk.b_shift)].into_iter().enumerate() {
            if !locked {
                *c = (*c as f32 + amp * 60.0 * o(K_RGB + i as u64 * 10)).abs() as u32;
            }
        }
        if !lk.crush {
            p.crush = (p.crush as f32 + amp * 4.0 * o(K_CRUSH)).abs().round().min(6.0) as u8;
        }
        let mut opacity = l.opacity;
        if !l.mask.is_default() || l.opacity < 100 {
            opacity = (l.opacity as f32 + amp * 60.0 * o(K_OPACITY)).clamp(5.0, 100.0).round() as u32;
        }
        if cfg.full {
            let base_rate = p.rate;
            if !lk.bitrate && p.codec != Codec::None {
                p.bitrate = (p.bitrate as f32 + amp * 48.0 * o(K_BITRATE)).clamp(6.0, 128.0).round() as u32;
            }
            if !lk.rate {
                p.rate = ((p.rate as f32 + amp * 20000.0 * o(K_RATE)).clamp(6000.0, 48000.0) / 100.0).round() as u32 * 100;
            }
            if let (Some(out), false) = (p.out_rate, lk.out_rate) {
                let off = out as f32 - base_rate as f32 + amp * OUT_RATE_SPAN as f32 * o(K_OUT);
                let off = off.clamp(-(OUT_RATE_SPAN as f32), OUT_RATE_SPAN as f32);
                p.out_rate = Some((p.rate as f32 + off).clamp(6000.0, 48000.0).round() as u32);
            }
            if p.sox.raw.is_empty() {
                for fx in Fx::ALL {
                    let i = fx.idx();
                    if lk.fx[i] || !p.sox.on[i] {
                        continue;
                    }
                    for (k, q) in fx.spec().params.iter().enumerate().filter(|(_, q)| !q.label.is_empty()) {
                        let span = q.hi - q.lo;
                        let v = (p.sox.v[i][k] + amp * span * 0.5 * o(K_FX + i as u64 * 8 + k as u64)).clamp(q.lo, q.hi);
                        p.sox.v[i][k] = if q.int { v.round() } else { v };
                    }
                }
                p.sox.clamp_freqs(p.out_rate.unwrap_or(p.rate), &lk.fx);
            }
        }
        let mask = match cfg.mask_mode {
            MaskEvolutionMode::Warp => l.mask.evolved(strength * env, tm, seed),
            MaskEvolutionMode::Morph => morph_mask(&l.mask, plan.get(&l.id), strength * env),
            MaskEvolutionMode::Shift => shift_mask(&l.mask, cfg, strength, t, seed),
        };
        LayerJob { id: l.id, visible: l.visible, opacity, mask, params: p }
    }
}

pub enum AnimMsg {
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

/// A running export.
pub struct AnimJob {
    pub rx: Receiver<AnimMsg>,
    pub progress: Arc<AtomicUsize>,
    cancel: Arc<AtomicU64>,
    pub total: usize,
    pub started: Instant,
}

impl AnimJob {
    pub fn cancel(&self) {
        self.cancel.fetch_add(1, Ordering::SeqCst);
    }
}

/// Overall export limit; a stuck ffmpeg cannot keep the export thread alive forever.
const ANIM_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Time ffmpeg gets to finish writing after the last frame or after being killed.
const ANIM_FINISH_TIMEOUT: Duration = Duration::from_secs(60);
/// Budget for finished-but-unwritten frame pieces held in memory.
const ANIM_PIECE_BUDGET: usize = 1_500_000_000;

fn memory_window(workers: usize, n_layers: usize, piece_bytes: usize, total_tasks: usize) -> Option<usize> {
    if n_layers == 0 {
        return Some(1);
    }
    // A frame is composited only after all its layers are ready, so one frame's pieces must fit at once.
    if piece_bytes.checked_mul(n_layers).map_or(true, |b| b > ANIM_PIECE_BUDGET) {
        return None;
    }
    let target = workers.saturating_mul(3).max(n_layers.saturating_mul(2)).max(8);
    let cap = if piece_bytes == 0 { target } else { (ANIM_PIECE_BUDGET / piece_bytes).max(1) };
    Some(target.min(cap).min(total_tasks.max(1)).max(n_layers).max(1))
}

pub fn spawn(tools: Tools, src: Arc<Source>, layers: Vec<Layer>, mut cfg: AnimCfg, dir: PathBuf, wake: Wake) -> AnimJob {
    cfg.sanitize();
    let ext = if cfg.format == AnimFormat::Gif { "gif" } else { "mp4" };
    let (tx, rx) = channel();
    let progress = Arc::new(AtomicUsize::new(0));
    let cancel = Arc::new(AtomicU64::new(0));
    let total = cfg.frames as usize;
    {
        let (progress, cancel, wake) = (progress.clone(), cancel.clone(), wake);
        std::thread::spawn(move || {
            // working copies at the export resolution, made once before any frame is rendered
            let (src, layers) = scale_work(&src, layers, &cfg);
            let cancelled = AtomicBool::new(false);
            // The final name is chosen only after a successful encode; a failed/cancelled export leaves no file.
            let res = save_unique(&dir, ext, |tmp| {
                let mut r = run(&tools, &src, &layers, &cfg, tmp, &progress, &cancel, true);
                if matches!(&r, Err(e) if e.starts_with(ENC_FAILED)) && cfg.format == AnimFormat::Mp4 && hw_h264(&tools) {
                    progress.store(0, Ordering::Relaxed);
                    r = run(&tools, &src, &layers, &cfg, tmp, &progress, &cancel, false); // hardware encoder refused: libx264
                }
                match r {
                    Ok(true) => Ok(()),
                    Ok(false) => {
                        cancelled.store(true, Ordering::SeqCst);
                        Err(String::new())
                    }
                    Err(e) => Err(e),
                }
            });
            let msg = match res {
                Ok(path) => AnimMsg::Done(path),
                Err(_) if cancelled.load(Ordering::SeqCst) => AnimMsg::Cancelled,
                Err(e) => AnimMsg::Failed(e),
            };
            let _ = tx.send(msg);
            wake();
        });
    }
    AnimJob { rx, progress, cancel, total, started: Instant::now() }
}

/// Prefix of the error raised when the ffmpeg encoder process itself fails.
const ENC_FAILED: &str = "ffmpeg:";

/// Source image and mask bitmaps scaled to the export size.
fn scale_work(src: &Source, mut layers: Vec<Layer>, cfg: &AnimCfg) -> (Arc<Source>, Vec<Layer>) {
    let (w, h) = (src.full.w, src.full.h);
    let (nw, nh) = cfg.out_size(w, h);
    if (nw, nh) == (w, h) {
        return (Arc::new(Source { id: src.id, full: src.full.clone() }), layers);
    }
    let full = image::RgbImage::from_raw(w, h, src.full.data.clone())
        .map(|img| image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle))
        .map(|img| Rgb { w: nw, h: nh, data: img.into_raw() })
        .unwrap_or_else(|| Rgb { w, h, data: src.full.data.clone() });
    let (mw, mh) = mask_dims(full.w, full.h);
    for l in &mut layers {
        if let Shape::Bitmap(b) = &l.mask.shape {
            if b.w > mw || b.h > mh {
                l.mask.shape = Shape::Bitmap(Arc::new(b.resized(mw, mh)));
            }
        }
    }
    (Arc::new(Source { id: src.id, full: Arc::new(full) }), layers)
}

/// Is the VideoToolbox H.264 encoder available (macOS only; probed once)?
#[cfg(target_os = "macos")]
fn hw_h264(tools: &Tools) -> bool {
    static HW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HW.get_or_init(|| {
        let Ok(mut c) = tools.ffmpeg() else { return false };
        c.arg("-encoders");
        pipe_with(c, &[], "ffmpeg -encoders", None, Duration::from_secs(15))
            .map(|o| String::from_utf8_lossy(&o).contains("h264_videotoolbox"))
            .unwrap_or(false)
    })
}

#[cfg(not(target_os = "macos"))]
fn hw_h264(_tools: &Tools) -> bool {
    false
}

/// A finished layer of one frame (`None` entries are hidden layers).
struct Piece {
    rgb: Arc<Rgb>,
    alpha: Option<Arc<Vec<u8>>>,
    opacity: u32,
}

/// Ok(true) = finished, Ok(false) = cancelled.
#[allow(clippy::too_many_arguments)]
fn run(tools: &Tools, src: &Arc<Source>, layers: &[Layer], cfg: &AnimCfg, out: &Path, progress: &AtomicUsize, cancel: &AtomicU64, hw: bool) -> Result<bool, String> {
    let (w, h) = (src.full.w, src.full.h);
    let n_frames = cfg.frames as usize;
    let n_layers = layers.len();
    let total_tasks = n_frames.checked_mul(n_layers).ok_or_else(|| "animation: too many tasks".to_string())?;
    let piece_bytes = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "animation: frame too large".to_string())?;
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 64);
    let window = memory_window(workers, n_layers, piece_bytes, total_tasks)
        .ok_or_else(|| "animation: one frame exceeds the memory limit".to_string())?;
    // Each live task also needs raw, decoded and staging buffers, apart from
    // completed pieces. Don't start dozens of codecs for a large original.
    let workers = workers.min(window).min((ANIM_PIECE_BUDGET / piece_bytes.max(1) / 4).max(1));
    if let Some(d) = out.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut c = tools.ffmpeg()?;
    c.args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-framerate", &cfg.fps.to_string(), "-i", "pipe:0", "-an"]);
    match cfg.format {
        AnimFormat::Gif => {
            c.args(["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5", "-loop", "0"]);
        }
        AnimFormat::Mp4 => {
            if hw && hw_h264(tools) {
                // hardware encoder wants a bitrate rather than a CRF
                let kbps = ((w as f64 * h as f64 * cfg.fps as f64 * 0.12 / 1000.0) as u32).clamp(2000, 60000);
                c.args(["-c:v", "h264_videotoolbox", "-b:v", &format!("{kbps}k"), "-allow_sw", "1"]);
            } else {
                c.args(["-c:v", "libx264", "-preset", "fast", "-crf", "20"]);
            }
            c.args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
        }
    }
    c.arg(out).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| trf(Tx::SpawnFailed, &[&"ffmpeg", &e]))?;
    let (Some(stdin), Some(mut stderr)) = (child.stdin.take(), child.stderr.take()) else {
        let _ = kill_and_wait(&mut child);
        let _ = fs::remove_file(out);
        return Err("ffmpeg: stdio pipes unavailable".into());
    };
    let err_thread = std::thread::spawn(move || {
        let mut v = Vec::new();
        let res = stderr.read_to_end(&mut v);
        (String::from_utf8_lossy(&v).into_owned(), res.map(|_| ()))
    });

    // The writer thread owns ffmpeg's stdin so a blocked write can always be interrupted by killing the child.
    let (frame_tx, frame_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(1);
    let (wtx, wrx) = channel::<Result<(), String>>();
    let writer = std::thread::spawn(move || {
        let mut stdin = stdin;
        let res = (|| -> Result<(), String> {
            while let Ok(frame) = frame_rx.recv() {
                stdin.write_all(&frame).map_err(|e| format!("ffmpeg: {e}"))?;
            }
            stdin.flush().map_err(|e| format!("ffmpeg: {e}"))
        })();
        let _ = wtx.send(res);
    });

    let failure: Mutex<Option<String>> = Mutex::new(None);
    let stop = AtomicBool::new(false);
    let fail = |e: String| {
        failure.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert(e);
        stop.store(true, Ordering::SeqCst);
    };
    let check = || {
        if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 { Err(RenderErr::Cancelled) } else { Ok(()) }
    };
    let start = Instant::now();
    let deadline = start.checked_add(ANIM_TIMEOUT).unwrap_or(start + Duration::from_secs(86_400));

    // Fast mode: codec / SoX settings never change between frames, so every layer's stage 1 runs once, shared
    let shared: Vec<Option<(DecKey, Arc<Vec<u8>>)>> = if cfg.full {
        vec![None; n_layers]
    } else {
        let slots: Vec<Mutex<Option<(DecKey, Arc<Vec<u8>>)>>> = (0..n_layers).map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..workers.min(n_layers.max(1)) {
                s.spawn(|| {
                    set_serial(true);
                    let dir = match tempfile::tempdir() { Ok(d) => d, Err(e) => return fail(format!("tempdir: {e}")) };
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        if i >= n_layers || stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                            return;
                        }
                        let l = &layers[i];
                        if !l.visible {
                            continue;
                        }
                        // opacity never reaches 0 in the animation unless it is 0 already
                        match decode_layer(src, &LayerJob::of(l), tools, dir.path(), &check, true) {
                            Ok(v) => *slots[i].lock().unwrap_or_else(|p| p.into_inner()) = Some(v),
                            Err(RenderErr::Cancelled) => return,
                            Err(RenderErr::Failed(e)) => return fail(e),
                        }
                    }
                });
            }
        });
        slots.into_iter().map(|m| m.into_inner().unwrap_or_else(|p| p.into_inner())).collect()
    };

    let plan = if stop.load(Ordering::SeqCst) { AnimPlan::new() } else { build_plan(layers, cfg, (w, h)) };
    // One flat queue of (frame, layer) tasks, frame-major: every core stays busy across frame boundaries.
    // A compositor (this thread) blends finished layers of a frame in order and feeds ffmpeg strictly in order.
    let next = AtomicUsize::new(0);
    let written = AtomicUsize::new(0);
    // finished-but-unwritten layers are held in memory: cap them by the piece budget
    let worker_count = workers.min(total_tasks.max(1));
    let (ptx, prx) = channel::<(usize, usize, Option<Piece>)>();
    let mut frames_written = 0usize;
    let mut early_status: Option<std::process::ExitStatus> = None;
    if !stop.load(Ordering::SeqCst) {
        let mut frames_done = 0usize;
        std::thread::scope(|s| {
            for _ in 0..worker_count {
                let ptx = ptx.clone();
                let (next, written, stop, plan, shared, check, fail) = (&next, &written, &stop, &plan, &shared, &check, &fail);
                s.spawn(move || {
                    set_serial(true);
                    let dir = match tempfile::tempdir() { Ok(d) => d, Err(e) => return fail(format!("tempdir: {e}")) };
                    loop {
                        if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                            return;
                        }
                        let k = next.fetch_add(1, Ordering::SeqCst);
                        if k >= total_tasks || n_layers == 0 {
                            return;
                        }
                        let (frame, li) = (k / n_layers, k % n_layers);
                        // bounded look-ahead keeps memory flat when the compositor is behind
                        while k >= written.load(Ordering::SeqCst).saturating_mul(n_layers).saturating_add(window) {
                            if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(3));
                        }
                        if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                            return;
                        }
                        let job = frame_layer(&layers[li], frame as f32 / n_frames as f32, cfg, plan);
                        let piece = if job.visible && job.opacity > 0 {
                            let mut cache = match &shared[li] {
                                Some((key, dec)) => LayerCache::with_dec(key.clone(), dec.clone()),
                                None => LayerCache::default(),
                            };
                            match render_layer(src, &job, tools, dir.path(), check, &mut cache, true) {
                                Ok((rgb, alpha)) => Some(Piece { rgb, alpha, opacity: job.opacity }),
                                Err(RenderErr::Cancelled) => return,
                                Err(RenderErr::Failed(e)) => return fail(e),
                            }
                        } else {
                            None
                        };
                        if ptx.send((frame, li, piece)).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(ptx);
            let mut pending: BTreeMap<usize, (usize, Vec<Option<Piece>>)> = BTreeMap::new();
            let mut at = 0;
            'outer: while at < n_frames {
                if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                    break;
                }
                if Instant::now() >= deadline {
                    fail(format!("animation timed out after {} s", ANIM_TIMEOUT.as_secs()));
                    break;
                }
                let (frame, li, piece) = match prx.recv_timeout(Duration::from_millis(20)) {
                    Ok(v) => v,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if let Ok(Some(st)) = child.try_wait() {
                            early_status = Some(st);
                            break;
                        }
                        continue;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                };
                let e = pending.entry(frame).or_insert_with(|| (0, (0..n_layers).map(|_| None).collect()));
                e.0 += 1;
                e.1[li] = piece;
                while pending.get(&at).is_some_and(|e| e.0 == n_layers) {
                    let (_, pieces) = pending.remove(&at).unwrap();
                    let mut canvas = src.full.data.clone();
                    for p in pieces.into_iter().flatten() {
                        blend(&mut canvas, &p.rgb.data, p.alpha.as_deref().map(|v| v.as_slice()), p.opacity, w as usize);
                    }
                    let mut frame = Some(canvas);
                    loop {
                        if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                            break 'outer;
                        }
                        if Instant::now() >= deadline {
                            fail(format!("animation timed out after {} s", ANIM_TIMEOUT.as_secs()));
                            break 'outer;
                        }
                        match frame_tx.try_send(frame.take().unwrap()) {
                            Ok(()) => break,
                            Err(std::sync::mpsc::TrySendError::Full(b)) => {
                                frame = Some(b);
                                std::thread::sleep(Duration::from_millis(2));
                            }
                            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break 'outer,
                        }
                    }
                    at += 1;
                    written.store(at, Ordering::SeqCst);
                    progress.store(at, Ordering::Relaxed);
                }
            }
            frames_done = at;
            stop.store(true, Ordering::SeqCst);
        });
        frames_written = frames_done;
    }
    drop(frame_tx);

    // Let the writer drain and close stdin (or kill ffmpeg if it stopped consuming input).
    let mut writer_done = false;
    let mut wait_deadline = deadline;
    if frames_written >= n_frames {
        wait_deadline = wait_deadline.min(Instant::now() + ANIM_FINISH_TIMEOUT);
    }
    let writer_result: Result<(), String> = loop {
        let aborted = cancel.load(Ordering::SeqCst) != 0
            || failure.lock().unwrap_or_else(|p| p.into_inner()).is_some()
            || early_status.is_some()
            || frames_written < n_frames;
        if aborted && early_status.is_none() {
            let _ = child.kill();
            wait_deadline = wait_deadline.min(Instant::now() + Duration::from_secs(10));
        }
        let deadline_hit = Instant::now() >= deadline;
        let no_failure = deadline_hit && failure.lock().unwrap_or_else(|p| p.into_inner()).is_none();
        if no_failure {
            fail(format!("animation timed out after {} s", ANIM_TIMEOUT.as_secs()));
            let _ = child.kill();
            wait_deadline = wait_deadline.min(Instant::now() + Duration::from_secs(10));
        }
        match wrx.recv_timeout(Duration::from_millis(20)) {
            Ok(r) => {
                writer_done = true;
                break r;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if Instant::now() >= wait_deadline {
                    break Err("ffmpeg: frame writer timed out".into());
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                writer_done = true;
                break Err("ffmpeg: frame writer stopped".into());
            }
        }
    };
    if writer_done {
        let _ = writer.join();
    }
    let writer_err = match writer_result {
        Ok(()) => None,
        Err(e) => Some(e),
    };

    let aborted = cancel.load(Ordering::SeqCst) != 0
        || failure.lock().unwrap_or_else(|p| p.into_inner()).is_some()
        || early_status.is_some()
        || frames_written < n_frames
        || writer_err.is_some();
    if aborted && early_status.is_none() {
        let _ = child.kill();
    }
    let mut finish_timeout = false;
    let mut wait_err = None;
    let status_opt = if let Some(st) = early_status {
        Some(st)
    } else {
        match wait_child(&mut child, ANIM_FINISH_TIMEOUT, Some(&|| cancel.load(Ordering::SeqCst) != 0)) {
            Ok(WaitOutcome::Exited(st)) => Some(st),
            Ok(WaitOutcome::Cancelled) => None,
            Ok(WaitOutcome::TimedOut) => {
                finish_timeout = true;
                None
            }
            Err(e) => {
                wait_err = Some(format!("ffmpeg: {e}"));
                None
            }
        }
    };
    if finish_timeout {
        fail(format!("animation finish timed out after {} s", ANIM_FINISH_TIMEOUT.as_secs()));
    }
    if let Some(e) = wait_err {
        fail(e);
    }
    let failure = failure.into_inner().unwrap_or_else(|p| p.into_inner());
    let cancelled = cancel.load(Ordering::SeqCst) != 0;
    let incomplete = frames_written < n_frames;
    let (err, err_read) = match err_thread.join() {
        Ok(v) => v,
        Err(_) => (String::new(), Err(std::io::Error::new(std::io::ErrorKind::Other, "stderr reader panicked"))),
    };
    let status_failed = status_opt.as_ref().is_some_and(|s| !s.success());
    let success = failure.is_none() && !cancelled && !incomplete && !status_failed && writer_err.is_none() && err_read.is_ok() && status_opt.is_some();
    if !success {
        let _ = fs::remove_file(out);
    }
    if let Some(e) = failure {
        return Err(e);
    }
    if cancelled {
        return Ok(false);
    }
    if let Some(st) = status_opt.as_ref().filter(|s| !s.success()) {
        let tail: Vec<&str> = err.lines().rev().take(4).collect();
        return Err(format!("{ENC_FAILED} {st}\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    if let Some(e) = writer_err {
        return Err(e);
    }
    if incomplete {
        return Err(format!("{ENC_FAILED} exited before all frames were written"));
    }
    if let Err(e) = err_read {
        return Err(format!("ffmpeg: stderr: {e}"));
    }
    if status_opt.is_none() {
        return Err(format!("{ENC_FAILED} did not exit"));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_size_stays_even_and_bounded() {
        let mut cfg = AnimCfg::default();
        cfg.max_side = 0;
        assert_eq!(cfg.out_size(1, 1), (2, 2));
        assert_eq!(cfg.out_size(3, 5), (2, 4));
        assert_eq!(cfg.out_size(2, 2), (2, 2));
        cfg.max_side = 480;
        assert_eq!(cfg.out_size(960, 540), (480, 270));
        let (w, h) = cfg.out_size(1, 5000);
        assert!(w >= 2 && h >= 2 && w % 2 == 0 && h % 2 == 0);
    }

    #[test]
    fn memory_window_respects_budget_and_progress() {
        // one huge frame piece: capped by the budget, but at least one frame's layers
        assert_eq!(memory_window(16, 2, 200_000_000, 60 * 2), Some(7));
        // a frame with more layers than fit in the budget is rejected instead of risking OOM/deadlock
        assert_eq!(memory_window(16, 30, 200_000_000, 60 * 30), None);
        // normal small frames still get the concurrency target
        assert_eq!(memory_window(16, 30, 10_000_000, 60 * 30), Some(60));
        // never less than one frame's layers, otherwise the compositor could never complete a frame
        assert_eq!(memory_window(1, 30, 1_000_000, 30), Some(30));
        // task count is capped too
        assert_eq!(memory_window(4, 1, 268_000_000, 16), Some(5));
    }
}
