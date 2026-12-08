use crate::*;


pub struct Job {
    /// Result ordering (monotonic per App).
    pub gen: u64,
    /// Stage-1 cancellation token: the job is abandoned mid-codec if `gen_id` moves past it.
    pub s1_gen: u64,
    pub params: Params,
}

pub enum Cmd {
    Source(Arc<Source>),
    Job(Job),
}

pub enum Msg {
    Loaded(Arc<Source>, String),
    LoadFailed(String),
    Done { gen: u64, img: Arc<Rgb>, ms: u128 },
    Failed { gen: u64, err: String },
}

pub enum RenderErr {
    Cancelled,
    Failed(String),
}

impl From<String> for RenderErr {
    fn from(s: String) -> Self { RenderErr::Failed(s) }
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
            fx: p.sox.args(),
        }
    }
}

/// Stage-1 cache: the decoded stream of the last codec/SoX pass.
pub type Cache = Option<(DecKey, Vec<u8>)>;

/// raw u8 "audio" -> lossy codec -> raw u8 "audio" (encode at `rate`, decode resampled to Output Rate).
pub fn encode_decode(tools: &Tools, work: &Path, p: &Params, raw: &[u8]) -> Result<Vec<u8>, String> {
    let rate = p.rate.to_string();
    let dec_rate = p.out_rate.unwrap_or(p.rate).to_string();
    let snap = |allowed: &[u32]| allowed.iter().copied().min_by_key(|a| a.abs_diff(p.rate)).unwrap().to_string();
    let std_rates = STD_RATES;
    let ext = match p.codec { Codec::Aac => "m4a", Codec::Opus => "opus", _ => "mp3" };
    let enc_path = work.join(format!("enc.{ext}"));
    let mut c = tools.ffmpeg()?;
    c.args(["-f", "u8", "-ar", &rate, "-ac", "1", "-i", "pipe:0"]);
    let br = match p.codec {
        Codec::Mp3 => format!("{}k", p.bitrate.max(8)),
        _ => format!("{}k", p.bitrate),
    };
    match p.codec {
        Codec::Aac => { c.args(["-c:a", "aac", "-b:a", &br, "-ar", &snap(&std_rates)]); }
        Codec::Opus => { c.args(["-c:a", "libopus", "-b:a", &br, "-ar", &snap(&[8000, 12000, 16000, 24000, 48000])]); }
        _ => { c.args(["-c:a", "libmp3lame", "-b:a", &br, "-ar", &snap(&std_rates)]); }
    }
    c.arg(&enc_path);
    pipe(c, raw, "encode audio")?;
    let mut d = tools.ffmpeg()?;
    d.arg("-i").arg(&enc_path).args(["-f", "u8", "-ar", &dec_rate, "-ac", "1", "pipe:1"]);
    let out = pipe(d, &[], "decode audio");
    let _ = fs::remove_file(&enc_path);
    out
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
) -> Result<Vec<u8>, RenderErr> {
    let (w, h) = (img.w as usize, img.h as usize);
    let raw = match fmt {
        Some(f) => rgb_to_raw(f, &img.data, w, h),
        None => ffmpeg_to_raw(tools, &img.data, w, h, &p.pix_fmt)?,
    };
    let frame_len = raw.len();
    check()?;

    let dec_rate_n = p.out_rate.unwrap_or(p.rate);
    let dec_rate = dec_rate_n.to_string();
    let mut data = match p.codec {
        Codec::None => resample_u8(&raw, p.rate, dec_rate_n),
        _ => {
            let out = encode_decode(tools, work, p, &raw)?;
            check()?;
            out
        }
    };
    check()?;

    if !fx.is_empty() {
        let mut c = tools.sox()?;
        let sfmt = ["-t", "raw", "-r", &dec_rate, "-e", "unsigned-integer", "-b", "8", "-c", "1"];
        c.arg("-q").args(sfmt).arg("-").args(sfmt).arg("-").args(fx);
        data = pipe(c, &data, &format!("sox {}", fx.join(" ")))?;
        check()?;
    }
    data.resize(frame_len, 128);
    Ok(data)
}

/// Stage 2: byte crush, global shift, raw -> RGB, per-channel shift. Pure in-memory math.
pub fn stage2(dec: &[u8], p: &Params, fmt: Option<PixFmt>, tools: &Tools, w: usize, h: usize) -> Result<Rgb, RenderErr> {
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
        None => ffmpeg_to_rgb(tools, data, w, h, &p.pix_fmt)?,
    };
    if rgb.len() != w * h * 3 {
        return Err(RenderErr::Failed(format!("неожиданный размер кадра: {} байт", rgb.len())));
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

pub fn render(
    src: &Source,
    job: &Job,
    tools: &Tools,
    work: &Path,
    gen_id: &AtomicU64,
    cache: &mut Cache,
) -> Result<Rgb, RenderErr> {
    let check = || if gen_id.load(Ordering::Relaxed) != job.s1_gen { Err(RenderErr::Cancelled) } else { Ok(()) };
    let p = &job.params;
    let img = &src.full;
    let fmt = PixFmt::parse(&p.pix_fmt);
    check()?;
    let key = DecKey::of(src.id, p);
    if !matches!(cache, Some((k, _)) if *k == key) {
        let d = decode_stage(img, fmt, p, &key.fx, tools, work, &check)?;
        *cache = Some((key, d));
    }
    let dec: &[u8] = &cache.as_ref().unwrap().1;
    stage2(dec, p, fmt, tools, img.w as usize, img.h as usize)
}

pub fn worker(rx: Receiver<Cmd>, tx: Sender<Msg>, ctx: egui::Context, gen_id: Arc<AtomicU64>, tools: Tools) {
    let work = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(Msg::LoadFailed(format!("tempdir: {e}")));
            return;
        }
    };
    let mut src: Option<Arc<Source>> = None;
    let mut cache: Cache = None;
    while let Ok(first) = rx.recv() {
        // coalesce everything queued: keep the newest source and the newest job
        let mut job = None;
        for cmd in std::iter::once(first).chain(rx.try_iter()) {
            match cmd {
                Cmd::Source(s) => { src = Some(s); job = None; cache = None; }
                Cmd::Job(j) => job = Some(j),
            }
        }
        let (Some(job), Some(s)) = (job, src.as_ref()) else { continue };
        let t = Instant::now();
        let msg = match render(s, &job, &tools, work.path(), &gen_id, &mut cache) {
            Ok(img) => Msg::Done { gen: job.gen, img: Arc::new(img), ms: t.elapsed().as_millis() },
            Err(RenderErr::Cancelled) => continue,
            Err(RenderErr::Failed(err)) => Msg::Failed { gen: job.gen, err },
        };
        let _ = tx.send(msg);
        ctx.request_repaint();
    }
}
