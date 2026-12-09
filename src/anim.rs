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
        let long = w.max(h);
        if self.max_side == 0 || long <= self.max_side {
            return (w, h);
        }
        let k = self.max_side as f32 / long as f32;
        ((((w as f32 * k) as u32) & !1).max(2), (((h as f32 * k) as u32) & !1).max(2))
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
    pub path: PathBuf,
}

impl AnimJob {
    pub fn cancel(&self) {
        self.cancel.fetch_add(1, Ordering::SeqCst);
    }
}

pub fn spawn(tools: Tools, src: Arc<Source>, layers: Vec<Layer>, cfg: AnimCfg, dir: PathBuf, ctx: egui::Context) -> AnimJob {
    let ext = if cfg.format == AnimFormat::Gif { "gif" } else { "mp4" };
    let path = dir.join(format!("glitch_{}.{ext}", chrono::Local::now().format("%Y%m%d_%H%M%S")));
    let (tx, rx) = channel();
    let progress = Arc::new(AtomicUsize::new(0));
    let cancel = Arc::new(AtomicU64::new(0));
    let total = cfg.frames as usize;
    {
        let (progress, cancel, path) = (progress.clone(), cancel.clone(), path.clone());
        std::thread::spawn(move || {
            // working copies at the export resolution, made once before any frame is rendered
            let (src, layers) = scale_work(&src, layers, &cfg);
            let mut r = run(&tools, &src, &layers, &cfg, &path, &progress, &cancel, true);
            if matches!(&r, Err(e) if e.starts_with(ENC_FAILED)) && cfg.format == AnimFormat::Mp4 && hw_h264(&tools) {
                progress.store(0, Ordering::Relaxed);
                r = run(&tools, &src, &layers, &cfg, &path, &progress, &cancel, false); // hardware encoder refused: libx264
            }
            let msg = match r {
                Ok(true) => AnimMsg::Done(path),
                Ok(false) => AnimMsg::Cancelled,
                Err(e) => AnimMsg::Failed(e),
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }
    AnimJob { rx, progress, cancel, total, started: Instant::now(), path }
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
        c.args(["-encoders"]).stdin(Stdio::null()).stderr(Stdio::null());
        c.output().map(|o| String::from_utf8_lossy(&o.stdout).contains("h264_videotoolbox")).unwrap_or(false)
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
    let mut stdin = child.stdin.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stderr.read_to_end(&mut v);
        String::from_utf8_lossy(&v).into_owned()
    });

    let n_frames = cfg.frames as usize;
    let n_layers = layers.len();
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 64);
    let check = || if cancel.load(Ordering::SeqCst) != 0 { Err(RenderErr::Cancelled) } else { Ok(()) };
    let failure: Mutex<Option<String>> = Mutex::new(None);
    let stop = AtomicBool::new(false);
    let fail = |e: String| {
        failure.lock().unwrap().get_or_insert(e);
        stop.store(true, Ordering::SeqCst);
    };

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
                    let dir = match tempfile::tempdir() { Ok(d) => d, Err(e) => return fail(e.to_string()) };
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        if i >= n_layers || stop.load(Ordering::SeqCst) {
                            return;
                        }
                        let l = &layers[i];
                        if !l.visible {
                            continue;
                        }
                        // opacity never reaches 0 in the animation unless it is 0 already
                        match decode_layer(src, &LayerJob::of(l), tools, dir.path(), &check, true) {
                            Ok(v) => *slots[i].lock().unwrap() = Some(v),
                            Err(RenderErr::Cancelled) => return,
                            Err(RenderErr::Failed(e)) => return fail(e),
                        }
                    }
                });
            }
        });
        slots.into_iter().map(|m| m.into_inner().unwrap()).collect()
    };

    let plan = build_plan(layers, cfg, (w, h));
    // One flat queue of (frame, layer) tasks, frame-major: every core stays busy across frame boundaries.
    // A compositor (this thread) blends finished layers of a frame in order and feeds ffmpeg strictly in order.
    let total_tasks = n_frames * n_layers;
    let next = AtomicUsize::new(0);
    let written = AtomicUsize::new(0);
    // finished-but-unwritten layers are held in memory: cap them at about 1.5 GB
    let piece_bytes = (w as usize * h as usize * 4).max(1);
    let window = (workers * 3).max(n_layers * 2).max(8).min(1_500_000_000 / piece_bytes).max(workers).max(n_layers);
    let (ptx, prx) = channel::<(usize, usize, Option<Piece>)>();
    if !stop.load(Ordering::SeqCst) {
        std::thread::scope(|s| {
            for _ in 0..workers {
                let ptx = ptx.clone();
                let (next, written, stop, plan, shared, check, fail) = (&next, &written, &stop, &plan, &shared, &check, &fail);
                s.spawn(move || {
                    set_serial(true);
                    let dir = match tempfile::tempdir() { Ok(d) => d, Err(e) => return fail(e.to_string()) };
                    loop {
                        if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                            return;
                        }
                        let k = next.fetch_add(1, Ordering::SeqCst);
                        if k >= total_tasks {
                            return;
                        }
                        let (frame, li) = (k / n_layers, k % n_layers);
                        // bounded look-ahead keeps memory flat when the compositor is behind
                        while k >= written.load(Ordering::SeqCst) * n_layers + window {
                            if stop.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) != 0 {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(3));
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
                let Ok((frame, li, piece)) = prx.recv() else { break };
                let e = pending.entry(frame).or_insert_with(|| (0, (0..n_layers).map(|_| None).collect()));
                e.0 += 1;
                e.1[li] = piece;
                while pending.get(&at).is_some_and(|e| e.0 == n_layers) {
                    let (_, pieces) = pending.remove(&at).unwrap();
                    let mut canvas = src.full.data.clone();
                    for p in pieces.into_iter().flatten() {
                        blend(&mut canvas, &p.rgb.data, p.alpha.as_deref().map(|v| v.as_slice()), p.opacity, w as usize);
                    }
                    if stdin.write_all(&canvas).is_err() {
                        break 'outer; // ffmpeg quit early: its stderr explains why
                    }
                    at += 1;
                    written.store(at, Ordering::SeqCst);
                    progress.store(at, Ordering::Relaxed);
                }
            }
            stop.store(true, Ordering::SeqCst);
        });
    }
    let failure = failure.into_inner().unwrap();
    let cancelled = failure.is_none() && cancel.load(Ordering::SeqCst) != 0;
    drop(stdin);
    if cancelled || failure.is_some() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_thread.join().unwrap_or_default();
    if cancelled || failure.is_some() || !status.success() {
        let _ = fs::remove_file(out);
    }
    if let Some(e) = failure {
        return Err(e);
    }
    if cancelled {
        return Ok(false);
    }
    if !status.success() {
        let tail: Vec<&str> = err.lines().rev().take(4).collect();
        return Err(format!("{ENC_FAILED} {status}\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    Ok(true)
}
