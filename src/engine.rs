use crate::*;


/// One layer as the worker sees it.
#[derive(Clone)]
pub struct LayerJob {
    pub id: u64,
    pub visible: bool,
    pub opacity: u32,
    pub mask: Mask,
    pub params: Params,
}

impl LayerJob {
    pub fn of(l: &Layer) -> LayerJob {
        LayerJob { id: l.id, visible: l.visible, opacity: l.opacity, mask: l.mask.clone(), params: l.params.clone() }
    }
}

pub struct Job {
    /// Result ordering (monotonic per App).
    pub gen: u64,
    /// Stage-1 cancellation token: the job is abandoned mid-codec if `gen_id` moves past it.
    pub s1_gen: u64,
    /// Bottom → top.
    pub layers: Vec<LayerJob>,
    /// Animation export: codec runs through in-memory pipes (no temp files) and a failing `sox` keeps the stream
    /// from before it instead of failing the render.
    pub batch: bool,
}

pub enum Cmd {
    Source(Arc<Source>),
    Job(Job),
}

pub enum Msg {
    Loaded(Arc<Source>, String),
    LoadFailed(u64, String),
    WorkerFailed(String),
    Done { gen: u64, img: Arc<Rgb>, pixels: Vec<u8>, ms: u128, scope: Arc<Scope> },
    Failed { gen: u64, err: String },
}

#[derive(Debug)]
pub enum RenderErr {
    Cancelled,
    Failed(String),
}

impl From<String> for RenderErr {
    fn from(s: String) -> Self { RenderErr::Failed(s) }
}

impl From<PipeError> for RenderErr {
    fn from(e: PipeError) -> Self {
        match e {
            PipeError::Cancelled => RenderErr::Cancelled,
            PipeError::Failed(s) => RenderErr::Failed(s),
        }
    }
}

/// Stage-1 key: everything that influences the decoded byte stream (codec + sox).
/// Shifts and crush are *not* part of it, so those sliders only run the in-memory stage 2.
#[derive(PartialEq, Clone)]
pub struct DecKey {
    pub src: u64,
    pub pix_fmt: String,
    pub codec: Codec,
    pub bitrate: u32,
    pub rate: u32,
    pub out_rate: Option<u32>,
    pub fx: Vec<String>,
}

impl DecKey {
    pub fn of(src: u64, p: &Params) -> DecKey {
        DecKey {
            src,
            pix_fmt: p.pix_fmt.clone(),
            codec: p.codec,
            bitrate: if p.codec == Codec::None { 0 } else { p.bitrate },
            rate: p.rate,
            out_rate: p.out_rate.filter(|o| *o != p.rate),
            fx: p.sox.args_at(p.out_rate.unwrap_or(p.rate)),
        }
    }
}

/// Stage-1 keys of every layer (id → key); a change means a codec/SoX pass may be needed.
pub fn stage1_keys(src: u64, layers: &Layers) -> Vec<(u64, DecKey)> {
    layers.list.iter().map(|l| (l.id, DecKey::of(src, &l.params))).collect()
}

/// Stage-2 inputs of one layer.
#[derive(PartialEq, Clone, Copy)]
pub struct S2Key {
    crush: u8,
    shift: u32,
    rgb: [u32; 3],
}

impl S2Key {
    fn of(p: &Params) -> S2Key {
        S2Key { crush: p.crush, shift: p.shift, rgb: [p.r_shift, p.g_shift, p.b_shift] }
    }
}

/// Everything cached for one layer, so switching layers or moving a slider only recomputes what changed.
#[derive(Default)]
pub struct LayerCache {
    /// Stage 1: the decoded stream of the last codec/SoX pass.
    dec: Option<(DecKey, Arc<Vec<u8>>)>,
    /// Stage 2: the layer's own full-frame result.
    out: Option<(DecKey, S2Key, Arc<Rgb>)>,
    /// Mask strength for the current mask (`None` = everywhere).
    alpha: Option<(Mask, Option<Arc<Vec<u8>>>)>,
}

impl LayerCache {
    /// A cache that already holds the stage-1 stream for `key` (shared between frames of a Fast export).
    pub fn with_dec(key: DecKey, dec: Arc<Vec<u8>>) -> LayerCache {
        LayerCache { dec: Some((key, dec)), ..LayerCache::default() }
    }
}

pub type Cache = BTreeMap<u64, LayerCache>;

/// raw u8 "audio" -> lossy codec -> raw u8 "audio" (encode at `rate`, decode resampled to Output Rate).
/// `mem`: the coded stream travels through memory (stdout → stdin) instead of a temp file.
pub fn encode_decode(tools: &Tools, work: &Path, p: &Params, raw: &[u8], mem: bool) -> Result<Vec<u8>, String> {
    encode_decode_with(tools, work, p, raw, mem, None).map_err(|e| e.to_string())
}

fn encode_decode_with(
    tools: &Tools,
    work: &Path,
    p: &Params,
    raw: &[u8],
    mem: bool,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Vec<u8>, PipeError> {
    let rate = p.rate.to_string();
    let dec_rate = p.out_rate.unwrap_or(p.rate).to_string();
    let snap = |allowed: &[u32]| allowed.iter().copied().min_by_key(|a| a.abs_diff(p.rate)).unwrap();
    let std_rates = STD_RATES;
    let ext = match p.codec { Codec::Aac => "m4a", Codec::Opus => "opus", _ => "mp3" };
    let enc_path = work.join(format!("enc.{ext}"));
    let mut c = tools.ffmpeg().map_err(PipeError::Failed)?;
    c.args(["-f", "u8", "-ar", &rate, "-ac", "1", "-i", "pipe:0"]);
    let br = match p.codec {
        Codec::Mp3 => format!("{}k", p.bitrate.max(8)),
        _ => format!("{}k", p.bitrate),
    };
    // priming samples a seekable file hides through its header (Xing / edit list); a bare stream does not, so
    // the in-memory path trims them to give the very same signal
    let (enc_rate, skip, fmt) = match p.codec {
        Codec::Aac => (snap(&std_rates), 1024, "adts"),
        Codec::Opus => (snap(&[8000, 12000, 16000, 24000, 48000]), 0, "ogg"),
        _ => {
            let r = snap(&std_rates);
            (r, if r >= 32000 { 1105 } else { 576 }, "mp3")
        }
    };
    let codec = match p.codec { Codec::Aac => "aac", Codec::Opus => "libopus", _ => "libmp3lame" };
    c.args(["-c:a", codec, "-b:a", &br, "-ar", &enc_rate.to_string()]);
    if mem {
        c.args(["-f", fmt, "pipe:1"]);
        let enc = pipe_with(c, raw, "encode audio", cancel, PIPE_TIMEOUT)?;
        let mut d = tools.ffmpeg().map_err(PipeError::Failed)?;
        d.args(["-i", "pipe:0"]);
        if skip > 0 {
            d.args(["-af", &format!("atrim=start_sample={skip}")]);
        }
        d.args(["-f", "u8", "-ar", &dec_rate, "-ac", "1", "pipe:1"]);
        return pipe_with(d, &enc, "decode audio", cancel, PIPE_TIMEOUT);
    }
    c.arg(&enc_path);
    if let Err(e) = pipe_with(c, raw, "encode audio", cancel, PIPE_TIMEOUT) {
        let _ = fs::remove_file(&enc_path);
        return Err(e);
    }
    let dec = tools.ffmpeg().map_err(PipeError::Failed).and_then(|mut d| {
        d.arg("-i").arg(&enc_path).args(["-f", "u8", "-ar", &dec_rate, "-ac", "1", "pipe:1"]);
        pipe_with(d, &[], "decode audio", cancel, PIPE_TIMEOUT)
    });
    let _ = fs::remove_file(&enc_path);
    dec
}

/// Stage 1: image -> raw -> codec -> [sox] -> raw bytes of exactly the frame size (the expensive, cacheable part).
#[allow(clippy::too_many_arguments)]
pub fn decode_stage(
    img: &Rgb,
    fmt: Option<PixFmt>,
    p: &Params,
    fx: &[String],
    tools: &Tools,
    work: &Path,
    check: &dyn Fn() -> Result<(), RenderErr>,
    batch: bool,
) -> Result<Vec<u8>, RenderErr> {
    let (w, h) = (img.w as usize, img.h as usize);
    let cancelled = || check().is_err();
    let raw = match fmt {
        Some(f) => rgb_to_raw(f, &img.data, w, h),
        None => ffmpeg_to_raw_with(tools, &img.data, w, h, &p.pix_fmt, Some(&cancelled))?,
    };
    let frame_len = raw.len();
    check()?;

    let dec_rate_n = p.out_rate.unwrap_or(p.rate);
    let dec_rate = dec_rate_n.to_string();
    let mut data = match p.codec {
        Codec::None => resample_u8(&raw, p.rate, dec_rate_n),
        _ => {
            let out = encode_decode_with(tools, work, p, &raw, batch, Some(&cancelled))?;
            check()?;
            out
        }
    };
    check()?;

    if !fx.is_empty() {
        let mut c = tools.sox()?;
        let sfmt = ["-t", "raw", "-r", &dec_rate, "-e", "unsigned-integer", "-b", "8", "-c", "1"];
        c.arg("-q").args(sfmt).arg("-").args(sfmt).arg("-").args(fx);
        match pipe_with(c, &data, &format!("sox {}", fx.join(" ")), Some(&cancelled), PIPE_TIMEOUT) {
            Ok(d) => data = d,
            Err(PipeError::Cancelled) => return Err(RenderErr::Cancelled),
            Err(PipeError::Failed(_)) if batch => {}
            Err(e) => return Err(e.into()),
        }
        check()?;
    }
    data.resize(frame_len, 128);
    Ok(data)
}

/// Stage 2: byte crush, global shift, raw -> RGB, per-channel shift. Pure in-memory math.
pub fn stage2(dec: &[u8], p: &Params, fmt: Option<PixFmt>, tools: &Tools, w: usize, h: usize) -> Result<Rgb, RenderErr> {
    stage2_with_cancel(dec, p, fmt, tools, w, h, None)
}

pub fn stage2_with_cancel(
    dec: &[u8],
    p: &Params,
    fmt: Option<PixFmt>,
    tools: &Tools,
    w: usize,
    h: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Rgb, RenderErr> {
    let mut tmp: Vec<u8>;
    let data: &[u8] = if p.crush > 0 || p.shift != 0 {
        tmp = dec.to_vec();
        if p.crush > 0 {
            let mask = !((1u16 << p.crush) - 1) as u8;
            tmp.iter_mut().for_each(|b| *b &= mask);
        }
        if p.shift != 0 && !tmp.is_empty() {
            let n = p.shift as usize % tmp.len();
            tmp.rotate_left(n);
        }
        &tmp
    } else {
        dec
    };

    let mut rgb = match fmt {
        Some(f) => raw_to_rgb(f, data, w, h),
        None => ffmpeg_to_rgb_with(tools, data, w, h, &p.pix_fmt, cancel)?,
    };
    if rgb.len() != w * h * 3 {
        return Err(RenderErr::Failed(trf(Tx::BadFrameSize, &[&rgb.len()])));
    }
    let len = w * h;
    let n: [usize; 3] = [p.r_shift, p.g_shift, p.b_shift].map(|s| s as usize % len.max(1));
    if n.iter().any(|v| *v != 0) {
        let src_px = std::mem::take(&mut rgb);
        rgb = vec![0u8; src_px.len()];
        par_rows(&mut rgb, w * 3, |y, row| {
            for x in 0..w {
                let i = y * w + x;
                for c in 0..3 {
                    let mut j = i + n[c];
                    if j >= len { j -= len; }
                    row[x * 3 + c] = src_px[j * 3 + c];
                }
            }
        });
    }
    Ok(Rgb { w: w as u32, h: h as u32, data: rgb })
}

/// Blend `layer` over `canvas` (both RGB, `w`×`h`) with per-pixel strength `alpha` × `opacity` %.
pub fn blend(canvas: &mut [u8], layer: &[u8], alpha: Option<&[u8]>, opacity: u32, w: usize) {
    let op = opacity.min(100);
    par_rows(canvas, w * 3, |y, row| {
        let lrow = &layer[y * w * 3..(y + 1) * w * 3];
        for x in 0..w {
            let a = match alpha {
                Some(al) => al[y * w + x] as u32 * op / 100,
                None => 255 * op / 100,
            };
            if a == 0 { continue; }
            let o = x * 3;
            if a >= 255 {
                row[o..o + 3].copy_from_slice(&lrow[o..o + 3]);
            } else {
                for c in 0..3 {
                    row[o + c] = ((row[o + c] as u32 * (255 - a) + lrow[o + c] as u32 * a + 127) / 255) as u8;
                }
            }
        }
    });
}

pub fn render(
    src: &Source,
    job: &Job,
    tools: &Tools,
    work: &Path,
    gen_id: &AtomicU64,
    cache: &mut Cache,
) -> Result<(Rgb, Scope), RenderErr> {
    let (img, top) = render_image(src, job, tools, work, gen_id, cache)?;
    let signal = top.and_then(|id| cache.get(&id)).and_then(|e| e.dec.as_ref()).map(|(_, d)| d.as_slice());
    let scope = Scope::compute(&img.data, signal);
    Ok((img, scope))
}

/// The composite only (no scope); also returns the id of the topmost drawn layer.
/// One layer: stage 1 (cached in `e`), stage 2 and its mask strength, both full-frame.
pub fn render_layer(
    src: &Source,
    l: &LayerJob,
    tools: &Tools,
    work: &Path,
    check: &dyn Fn() -> Result<(), RenderErr>,
    e: &mut LayerCache,
    batch: bool,
) -> Result<(Arc<Rgb>, Option<Arc<Vec<u8>>>), RenderErr> {
    let img = &src.full;
    let (w, h) = (img.w as usize, img.h as usize);
    let p = &l.params;
    let fmt = PixFmt::parse(&p.pix_fmt);
    let key = DecKey::of(src.id, p);
    if !matches!(&e.dec, Some((k, _)) if *k == key) {
        let d = decode_stage(img, fmt, p, &key.fx, tools, work, check, batch)?;
        e.dec = Some((key.clone(), Arc::new(d)));
        e.out = None;
    }
    let s2 = S2Key::of(p);
    if !matches!(&e.out, Some((k, q, _)) if *k == key && *q == s2) {
        let dec = e.dec.as_ref().unwrap().1.clone();
        let cancelled = || check().is_err();
        e.out = Some((key, s2, Arc::new(stage2_with_cancel(&dec, p, fmt, tools, w, h, Some(&cancelled))?)));
    }
    if !matches!(&e.alpha, Some((m, _)) if *m == l.mask) {
        e.alpha = Some((l.mask.clone(), l.mask.alpha(w, h).map(Arc::new)));
    }
    Ok((e.out.as_ref().unwrap().2.clone(), e.alpha.as_ref().and_then(|(_, a)| a.clone())))
}

/// Stage 1 only: the decoded stream of a layer and its key.
pub fn decode_layer(
    src: &Source,
    l: &LayerJob,
    tools: &Tools,
    work: &Path,
    check: &dyn Fn() -> Result<(), RenderErr>,
    batch: bool,
) -> Result<(DecKey, Arc<Vec<u8>>), RenderErr> {
    let p = &l.params;
    let key = DecKey::of(src.id, p);
    let d = decode_stage(&src.full, PixFmt::parse(&p.pix_fmt), p, &key.fx, tools, work, check, batch)?;
    Ok((key, Arc::new(d)))
}

pub fn render_image(
    src: &Source,
    job: &Job,
    tools: &Tools,
    work: &Path,
    gen_id: &AtomicU64,
    cache: &mut Cache,
) -> Result<(Rgb, Option<u64>), RenderErr> {
    let check = || if gen_id.load(Ordering::Relaxed) != job.s1_gen { Err(RenderErr::Cancelled) } else { Ok(()) };
    let img = &src.full;
    let (w, h) = (img.w as usize, img.h as usize);
    check()?;
    // Bound resident preview data on very large originals. Each cached layer
    // carries one RGB frame, a raw stream and optionally a full-size alpha.
    // Keep the topmost slots stable, avoiding an eviction cascade on every drag.
    let capacity = (1_500_000_000usize / (w*h*7).max(1)).max(1);
    let keep: Vec<_> = job.layers.iter().rev().filter(|l| l.visible && l.opacity>0).take(capacity).map(|l|l.id).collect();
    cache.retain(|id,_|keep.contains(id));
    let mut canvas = img.data.clone();
    let mut top: Option<u64> = None;
    for l in job.layers.iter().filter(|l| l.visible && l.opacity > 0) {
        check()?;
        let mut transient = LayerCache::default();
        let e = if keep.contains(&l.id) {cache.entry(l.id).or_default()} else {&mut transient};
        let (out, alpha) = render_layer(src, l, tools, work, &check, e, job.batch)?;
        blend(&mut canvas, &out.data, alpha.as_deref().map(|v| v.as_slice()), l.opacity, w);
        top = Some(l.id);
    }
    Ok((Rgb { w: w as u32, h: h as u32, data: canvas }, top))
}

pub fn worker(rx: Receiver<Cmd>, tx: Sender<Msg>, wake: Wake, gen_id: Arc<AtomicU64>, tools: Tools) {
    let work = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(Msg::WorkerFailed(format!("tempdir: {e}")));
            wake();
            return;
        }
    };
    let mut src: Option<Arc<Source>> = None;
    let mut cache: Cache = Cache::new();
    while let Ok(first) = rx.recv() {
        // coalesce everything queued: keep the newest source and the newest job
        let mut job = None;
        for cmd in std::iter::once(first).chain(rx.try_iter()) {
            match cmd {
                Cmd::Source(s) => { src = Some(s); job = None; cache.clear(); }
                Cmd::Job(j) => job = Some(j),
            }
        }
        let (Some(job), Some(s)) = (job, src.as_ref()) else { continue };
        let t = Instant::now();
        let msg = match render(s, &job, &tools, work.path(), &gen_id, &mut cache) {
            Ok((img, sc)) => {
                let pixels = crate::rgba(&img);
                Msg::Done { gen: job.gen, img: Arc::new(img), pixels, ms: t.elapsed().as_millis(), scope: Arc::new(sc) }
            }
            Err(RenderErr::Cancelled) => continue,
            Err(RenderErr::Failed(err)) => Msg::Failed { gen: job.gen, err },
        };
        let _ = tx.send(msg);
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_tools() -> Tools {
        Tools { ffmpeg: None, sox: None, path_env: Default::default() }
    }

    #[test]
    fn stage2_handles_tiny_frames_and_shifts() {
        let mut p = Params::default();
        p.pix_fmt = "rgb24".into();
        p.r_shift = 1;
        p.g_shift = 2;
        p.b_shift = 3;
        p.shift = 1;
        let dec = vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        let out = stage2(&dec, &p, Some(PixFmt::Rgb24), &no_tools(), 2, 2).unwrap();
        assert_eq!((out.w, out.h, out.data.len()), (2, 2, 12));
    }

    #[test]
    fn stage2_handles_one_pixel_yuv420() {
        let rgb = [90u8, 120, 150];
        let dec = rgb_to_raw(PixFmt::Yuv420, &rgb, 1, 1);
        let mut p = Params::default();
        p.pix_fmt = "yuv420p".into();
        let out = stage2(&dec, &p, Some(PixFmt::Yuv420), &no_tools(), 1, 1).unwrap();
        assert_eq!((out.w, out.h, out.data.len()), (1, 1, 3));
    }

    #[test]
    fn pipe_error_maps_cancellation() {
        assert!(matches!(RenderErr::from(PipeError::Cancelled), RenderErr::Cancelled));
        assert!(matches!(RenderErr::from(PipeError::Failed("x".into())), RenderErr::Failed(e) if e == "x"));
    }
}
