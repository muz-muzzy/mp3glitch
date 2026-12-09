use crate::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Codec {
    Mp3,
    Opus,
    Aac,
    None,
}

impl Codec {
    pub const ALL: [Codec; 4] = [Codec::Mp3, Codec::Opus, Codec::Aac, Codec::None];
    pub fn name(self) -> &'static str {
        match self { Codec::Mp3 => "mp3", Codec::Opus => "opus", Codec::Aac => "aac", Codec::None => "none" }
    }
    pub fn label(self) -> &'static str {
        match self { Codec::Mp3 => "MP3", Codec::Opus => "Opus", Codec::Aac => "AAC", Codec::None => "None" }
    }
    pub fn parse(s: &str) -> Codec {
        match s.to_lowercase().as_str() { "opus" => Codec::Opus, "aac" => Codec::Aac, "none" => Codec::None, _ => Codec::Mp3 }
    }
}

pub const FX_N: usize = 17;
/// Most parameters any single effect has (flanger).
pub const MAXP: usize = 5;

/// Rack effects. Their order in `Sox::order` is the order of arguments passed to `sox`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fx {
    Echo,
    Phaser,
    Flanger,
    Reverb,
    Overdrive,
    Chorus,
    Tremolo,
    Pitch,
    Compand,
    Allpass,
    Lowpass,
    Highpass,
    Bandreject,
    Sinc,
    Contrast,
    Downsample,
    Upsample,
}

/// One effect parameter. An empty `label` hides it from the UI and from Randomize (it keeps `def`).
pub struct P {
    pub label: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub def: f32,
    pub step: f32,
    pub unit: &'static str,
    pub int: bool,
}

const fn p(label: &'static str, lo: f32, hi: f32, def: f32, step: f32, unit: &'static str) -> P {
    P { label, lo, hi, def, step, unit, int: false }
}
const fn pi(label: &'static str, lo: f32, hi: f32, def: f32, step: f32, unit: &'static str) -> P {
    P { label, lo, hi, def, step, unit, int: true }
}

/// An effect description: the SoX argument template (`{i}` = parameter i), its parameters and the
/// chance of being switched on by Randomize in Balanced / Analog / Chaos modes.
pub struct Spec {
    pub title: &'static str,
    pub tpl: &'static str,
    pub params: &'static [P],
    pub chance: [i64; 3],
}

static SPECS: [Spec; FX_N] = [
    Spec { title: "Echo", tpl: "echo 0.8 0.88 {0} {1}", chance: [40, 40, 25], params: &[
        p("delay", 5.0, 150.0, 60.0, 1.0, " ms"), p("decay", 0.1, 0.7, 0.4, 0.01, "")] },
    Spec { title: "Phaser", tpl: "phaser 0.8 0.74 {0} {1} {2} -t", chance: [35, 30, 25], params: &[
        p("delay", 1.0, 5.0, 3.0, 0.05, ""), p("decay", 0.1, 0.7, 0.4, 0.01, ""), p("speed", PH_SPEED.0, PH_SPEED.1, 1.0, 0.02, " Hz")] },
    Spec { title: "Flanger", tpl: "flanger {0} {1} {2} {3} {4}", chance: [35, 40, 25], params: &[
        p("delay", 0.0, 15.0, 3.0, 0.1, ""), p("depth", 1.0, 10.0, 5.0, 0.1, ""),
        p("", 0.0, 100.0, 15.0, 1.0, ""), p("", 0.0, 100.0, 71.0, 1.0, ""), p("speed", 0.1, 5.0, 1.0, 0.05, " Hz")] },
    Spec { title: "Reverb", tpl: "reverb {0} {1} {2}", chance: [30, 30, 20], params: &[
        p("reverberance", 10.0, 90.0, 50.0, 1.0, ""), p("", 0.0, 100.0, 50.0, 1.0, ""), p("room", 10.0, 100.0, 50.0, 1.0, "")] },
    Spec { title: "Overdrive", tpl: "overdrive {0} {1}", chance: [8, 0, 15], params: &[
        p("gain", 1.0, 25.0, 10.0, 0.5, " dB"), p("colour", 0.0, 100.0, 20.0, 1.0, "")] },
    // two chorus voices: colourful doubling that splits the RGB channels apart
    Spec { title: "Chorus", tpl: "chorus 0.6 0.9 {0} {1} {2} {3} -t 60 0.32 0.4 2.3 -s", chance: [8, 15, 15], params: &[
        p("delay", 25.0, 100.0, 55.0, 1.0, " ms"), p("decay", 0.1, 0.7, 0.4, 0.01, ""),
        p("speed", 0.1, 5.0, 0.25, 0.05, " Hz"), p("depth", 1.0, 10.0, 2.0, 0.1, " ms")] },
    // amplitude modulation: waves of brightness
    Spec { title: "Tremolo", tpl: "tremolo {0} {1}", chance: [8, 15, 15], params: &[
        p("speed", 0.1, 200.0, 8.0, 0.5, " Hz"), p("depth", 1.0, 100.0, 60.0, 1.0, " %")] },
    // WSOLA pitch shift: rows drift diagonally
    Spec { title: "Pitch", tpl: "pitch {0} {1}", chance: [5, 0, 15], params: &[
        pi("shift", -1200.0, 1200.0, 150.0, 10.0, " ct"), pi("segment", 10.0, 120.0, 82.0, 1.0, " ms")] },
    // hard expander/compressor curve: abrupt contrast jumps
    Spec { title: "Compand", tpl: "compand {0},{1} 4:-90,-90,-50,-65,-30,-10,0,-5 {2}", chance: [6, 0, 15], params: &[
        p("attack", 0.01, 0.5, 0.05, 0.01, " s"), p("decay", 0.05, 1.0, 0.3, 0.01, " s"), p("gain", -12.0, 12.0, 0.0, 0.5, " dB")] },
    // phase shift: hue inversions
    Spec { title: "Allpass", tpl: "allpass {0} {1}q", chance: [8, 10, 15], params: &[
        p("freq", 100.0, 2900.0, 800.0, 10.0, " Hz"), p("q", 0.1, 5.0, 0.7, 0.05, "")] },
    // horizontal smearing
    Spec { title: "Lowpass", tpl: "lowpass {0} {1}q", chance: [8, 15, 15], params: &[
        p("freq", 100.0, 2900.0, 600.0, 10.0, " Hz"), p("q", 0.2, 3.0, 0.7, 0.05, "")] },
    // edge extraction
    Spec { title: "Highpass", tpl: "highpass {0} {1}q", chance: [8, 5, 15], params: &[
        p("freq", 100.0, 2900.0, 800.0, 10.0, " Hz"), p("q", 0.2, 3.0, 0.7, 0.05, "")] },
    // narrow notch: cuts out patterns
    Spec { title: "Bandreject", tpl: "bandreject {0} {1}q", chance: [6, 5, 15], params: &[
        p("freq", 100.0, 2900.0, 800.0, 10.0, " Hz"), p("q", 0.5, 10.0, 4.0, 0.1, "")] },
    // short windowed-sinc band-pass: ringing
    Spec { title: "Sinc", tpl: "sinc -n {0} {1}-{2}", chance: [5, 0, 15], params: &[
        pi("taps", 15.0, 401.0, 31.0, 1.0, ""), p("high-pass", 100.0, 1500.0, 400.0, 10.0, " Hz"), p("low-pass", 1600.0, 2900.0, 2000.0, 10.0, " Hz")] },
    // soft non-linear saturation
    Spec { title: "Contrast", tpl: "contrast {0}", chance: [8, 10, 15], params: &[p("amount", 0.0, 100.0, 75.0, 1.0, "")] },
    // sample dropping / zero stuffing: stepped horizontal pixelation
    Spec { title: "Downsample", tpl: "downsample {0}", chance: [4, 0, 12], params: &[pi("factor", 2.0, 16.0, 2.0, 1.0, "")] },
    Spec { title: "Upsample", tpl: "upsample {0}", chance: [4, 0, 12], params: &[pi("factor", 2.0, 16.0, 2.0, 1.0, "")] },
];

impl Fx {
    pub const ALL: [Fx; FX_N] = [
        Fx::Echo, Fx::Phaser, Fx::Flanger, Fx::Reverb, Fx::Overdrive, Fx::Chorus, Fx::Tremolo, Fx::Pitch, Fx::Compand,
        Fx::Allpass, Fx::Lowpass, Fx::Highpass, Fx::Bandreject, Fx::Sinc, Fx::Contrast, Fx::Downsample, Fx::Upsample,
    ];
    pub fn idx(self) -> usize { self as usize }
    pub fn spec(self) -> &'static Spec { &SPECS[self.idx()] }
    /// SoX effect name (first template token).
    pub fn name(self) -> &'static str { self.spec().tpl.split_whitespace().next().unwrap_or("") }
}

#[derive(Clone, PartialEq)]
pub struct Sox {
    /// Rack order (UI order == sox argument order).
    pub order: [Fx; FX_N],
    /// Per effect (indexed by `Fx::idx`): enabled flag and parameter values.
    pub on: [bool; FX_N],
    pub v: [[f32; MAXP]; FX_N],
    /// Effects chain from an imported preset that the sliders can't represent; kept verbatim.
    pub raw: String,
}

impl Default for Sox {
    fn default() -> Self {
        let mut v = [[0.0; MAXP]; FX_N];
        for (row, spec) in v.iter_mut().zip(SPECS.iter()) {
            for (x, q) in row.iter_mut().zip(spec.params) {
                *x = q.def;
            }
        }
        Sox { order: Fx::ALL, on: [false; FX_N], v, raw: String::new() }
    }
}

pub fn f(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Match one template token (`"{0},{1}"`, `"{1}q"`, literal…) against an argument, storing numbers into `vals`.
fn match_tok(mut t: &str, mut a: &str, vals: &mut [f32; MAXP]) -> Option<()> {
    while !t.is_empty() {
        if let Some(r) = t.strip_prefix('{') {
            let end = r.find('}')?;
            let idx: usize = r[..end].parse().ok()?;
            t = &r[end + 1..];
            let lit = &t[..t.find('{').unwrap_or(t.len())];
            let pos = if lit.is_empty() { a.len() } else { a.get(1..)?.find(lit)? + 1 };
            *vals.get_mut(idx)? = a[..pos].parse().ok()?;
            a = &a[pos..];
        } else {
            let end = t.find('{').unwrap_or(t.len());
            a = a.strip_prefix(&t[..end])?;
            t = &t[end..];
        }
    }
    a.is_empty().then_some(())
}

impl Spec {
    fn render(&self, v: &[f32; MAXP]) -> String {
        let mut s = self.tpl.to_string();
        for (i, x) in v.iter().enumerate() {
            s = s.replace(&format!("{{{i}}}"), &f(*x));
        }
        s
    }

    /// Parameter values if `args` is exactly this effect's template with every value inside its range.
    fn parse(&self, args: &[&str]) -> Option<[f32; MAXP]> {
        let mut tt: Vec<&str> = self.tpl.split_whitespace().skip(1).collect();
        // a trailing bare flag (`-t`) may be missing in hand-written presets
        if tt.last().is_some_and(|t| t.starts_with('-') && !t.contains('{')) && args.len() + 1 == tt.len() {
            tt.pop();
        }
        if tt.len() != args.len() {
            return None;
        }
        let mut vals = [f32::NAN; MAXP];
        for (t, a) in tt.iter().zip(args) {
            match_tok(t, a, &mut vals)?;
        }
        for (x, q) in vals.iter().zip(self.params) {
            if x.is_nan() || *x < q.lo || *x > q.hi {
                return None;
            }
        }
        Some(vals)
    }
}

/// Indices of the parameters of `fx` that are frequencies (they must stay below the Nyquist limit).
fn freq_params(fx: Fx) -> &'static [usize] {
    match fx {
        Fx::Allpass | Fx::Lowpass | Fx::Highpass | Fx::Bandreject => &[0],
        Fx::Sinc => &[1, 2],
        _ => &[],
    }
}

/// Highest filter frequency SoX accepts safely at `rate` (Nyquist with a margin).
fn nyquist_limit(rate: f32) -> f32 {
    (rate * 0.45).max(20.0)
}

/// `1500`, `1.5k`, `800.5` → Hz.
fn parse_hz(t: &str) -> Option<f64> {
    let (num, mul) = match t.strip_suffix(['k', 'K']) { Some(n) => (n, 1000.0), None => (t, 1.0) };
    num.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v * mul)
}

fn fmt_hz(v: f64) -> String {
    format!("{v:.1}")
}

/// Final safety net for a `sox` effect chain fed with audio at `rate` Hz: tracks the running sample rate through
/// `downsample` / `upsample` / `pitch`, never lets it fall below 1000 Hz and keeps every filter frequency inside
/// `20 .. 0.45 × rate`, so `sox` cannot refuse the chain.
fn sanitize_chain(toks: Vec<String>, rate: f64) -> Vec<String> {
    let mut cur = rate.max(1000.0);
    let mut out: Vec<String> = Vec::with_capacity(toks.len());
    let mut i = 0;
    while i < toks.len() {
        // an effect = its name plus everything up to the next token that starts with a letter
        let mut j = i + 1;
        while j < toks.len() && !toks[j].starts_with(|c: char| c.is_ascii_alphabetic()) {
            j += 1;
        }
        let name = toks[i].as_str();
        let mut args: Vec<String> = toks[i + 1..j].to_vec();
        let hi = (cur * 0.45).max(30.0);
        let clamp = |v: f64| v.clamp(20.0, hi);
        // first argument that is not an option (`-q`, `-2`, …) is the frequency
        let first_pos = |a: &[String]| a.iter().position(|t| !t.starts_with('-'));
        match name {
            "downsample" => {
                let want = args.first().and_then(|t| t.parse::<f64>().ok()).unwrap_or(2.0).round().max(1.0);
                let max = (cur / 1000.0).floor().max(1.0);
                let f = want.min(max);
                if f < 2.0 {
                    i = j;
                    continue; // nothing left to downsample
                }
                args = vec![format!("{f}")];
                cur /= f;
            }
            "upsample" => {
                cur *= args.first().and_then(|t| t.parse::<f64>().ok()).unwrap_or(2.0).max(1.0);
            }
            "pitch" => {
                if let Some(c) = first_pos(&args).and_then(|k| args[k].parse::<f64>().ok()) {
                    cur *= 2.0_f64.powf(c / 1200.0);
                    cur = cur.max(1000.0);
                }
            }
            "lowpass" | "highpass" | "bandpass" | "bandreject" | "allpass" | "equalizer" => {
                if let Some(k) = first_pos(&args) {
                    if let Some(f) = parse_hz(&args[k]) {
                        args[k] = fmt_hz(clamp(f));
                    }
                }
            }
            // bass / treble: gain [frequency [width]]
            "bass" | "treble" => {
                let pos: Vec<usize> = (0..args.len()).filter(|k| !args[*k].starts_with('-')).collect();
                if let Some(&k) = pos.get(1) {
                    if let Some(f) = parse_hz(&args[k]) {
                        args[k] = fmt_hz(clamp(f));
                    }
                }
            }
            "sinc" => {
                // skip options (`-n 31`, `-t 10`, `-L`, …) up to the frequency spec (`400-2000`, `400`, `-2000`)
                let mut k = 0;
                while k < args.len() {
                    let t = args[k].as_str();
                    if matches!(t, "-n" | "-a" | "-b" | "-p" | "-t" | "-k") {
                        k += 2;
                    } else if t.starts_with('-') && !t[1..].starts_with(|c: char| c.is_ascii_digit()) {
                        k += 1;
                    } else {
                        break;
                    }
                }
                if k < args.len() {
                    let t = args[k].clone();
                    let (lo_s, hi_s) = match t.strip_prefix('-') {
                        Some(rest) => ("", rest),
                        None => match t.split_once('-') { Some((a, b)) => (a, b), None => (t.as_str(), "") },
                    };
                    let (mut lo, mut hi_f) = (parse_hz(lo_s).map(clamp), parse_hz(hi_s).map(clamp));
                    if let (Some(l), Some(h)) = (lo, hi_f) {
                        if l + 20.0 > h {
                            let nl = (h - 20.0).max(20.0);
                            lo = Some(nl);
                            hi_f = Some(h.max(nl + 20.0));
                        }
                    }
                    // a lone `400` is the high-pass edge: keep it ≥ 20 and below the limit
                    args[k] = match (lo, hi_f) {
                        (Some(l), Some(h)) => format!("{}-{}", fmt_hz(l), fmt_hz(h)),
                        (Some(l), None) if t.ends_with('-') => format!("{}-", fmt_hz(l)),
                        (Some(l), None) => fmt_hz(l),
                        (None, Some(h)) => format!("-{}", fmt_hz(h)),
                        (None, None) => t,
                    };
                }
            }
            _ => {}
        }
        out.push(toks[i].clone());
        out.extend(args);
        i = j;
    }
    out
}

impl Sox {
    /// Rack arguments exactly as stored (presets keep the unclamped values).
    pub fn args(&self) -> Vec<String> {
        self.build(None).0
    }

    /// Arguments for `sox` fed with audio at `rate` Hz: filter frequencies are clamped below
    /// `0.45 × effective rate`, where the effective rate drops with every `downsample`.
    pub fn args_at(&self, rate: u32) -> Vec<String> {
        self.build(Some(rate)).0
    }

    /// Clamp (in place) the frequencies of every unlocked effect to what `rate` allows, but never below the
    /// slider's own minimum (the real clamp still happens in `args_at`).
    pub fn clamp_freqs(&mut self, rate: u32, locked: &[bool; FX_N]) {
        let v = self.build(Some(rate)).1;
        for fx in Fx::ALL {
            let i = fx.idx();
            if locked[i] {
                continue;
            }
            for &k in freq_params(fx) {
                let lo = fx.spec().params[k].lo;
                self.v[i][k] = self.v[i][k].min(v[i][k].max(lo));
            }
        }
    }

    fn build(&self, rate: Option<u32>) -> (Vec<String>, [[f32; MAXP]; FX_N]) {
        let mut a: Vec<String> = self.raw.split_whitespace().map(String::from).collect();
        let mut eff = rate.map(|r| r as f32);
        if let Some(e) = &mut eff {
            // a `downsample` inside the verbatim chain lowers the rate for everything after it
            for w in a.windows(2) {
                if w[0] == "downsample" {
                    *e /= w[1].parse::<f32>().unwrap_or(1.0).max(1.0);
                }
            }
        }
        let mut vals = self.v;
        for fx in self.order {
            let i = fx.idx();
            if !self.on[i] {
                continue;
            }
            if let Some(e) = eff {
                let lim = nyquist_limit(e);
                for &k in freq_params(fx) {
                    vals[i][k] = vals[i][k].min(lim);
                }
                if fx == Fx::Sinc && vals[i][1] >= vals[i][2] {
                    vals[i][1] = (vals[i][2] * 0.5).max(1.0);
                }
            }
            a.extend(fx.spec().render(&vals[i]).split_whitespace().map(String::from));
            if let (Some(e), Fx::Downsample) = (&mut eff, fx) {
                *e /= vals[i][0].max(1.0);
            }
        }
        if let Some(r) = rate {
            a = sanitize_chain(a, r as f64);
        }
        (a, vals)
    }

    /// Move the effect in slot `from` to slot `to`, shifting the ones in between.
    pub fn move_fx(&mut self, from: usize, to: usize) {
        if from < to {
            self.order[from..=to].rotate_left(1);
        } else if to < from {
            self.order[to..=from].rotate_right(1);
        }
    }

    /// Map a preset's sox string back to the rack; anything unrepresentable goes to `raw`.
    pub fn parse(s: &str) -> Sox {
        let raw_only = || Sox { raw: s.trim().to_string(), ..Sox::default() };
        let toks: Vec<&str> = s.split_whitespace().collect();
        let mut out = Sox::default();
        let mut seen: Vec<Fx> = vec![];
        let mut i = 0;
        while i < toks.len() {
            let Some(fx) = Fx::ALL.into_iter().find(|x| x.name() == toks[i]) else { return raw_only() };
            let mut j = i + 1;
            while j < toks.len() && !Fx::ALL.iter().any(|x| x.name() == toks[j]) {
                j += 1;
            }
            let k = fx.idx();
            match fx.spec().parse(&toks[i + 1..j]) {
                Some(vals) if !out.on[k] => {
                    out.on[k] = true;
                    for (dst, src) in out.v[k].iter_mut().zip(vals) {
                        if !src.is_nan() { *dst = src; }
                    }
                }
                _ => return raw_only(),
            }
            seen.push(fx);
            i = j;
        }
        // effects as they appear in the string first, the rest keep their default relative order
        let rest = Fx::ALL.into_iter().filter(|x| !seen.contains(x));
        for (slot, fx) in out.order.iter_mut().zip(seen.iter().copied().chain(rest)) {
            *slot = fx;
        }
        out
    }
}

#[derive(Clone, PartialEq)]
pub struct Params {
    pub codec: Codec,
    pub bitrate: u32,
    pub pix_fmt: String,
    pub rate: u32,
    pub out_rate: Option<u32>,
    pub shift: u32,
    pub r_shift: u32,
    pub g_shift: u32,
    pub b_shift: u32,
    pub crush: u8,
    pub sox: Sox,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            codec: Codec::Mp3, bitrate: 24, pix_fmt: "yuv444p".into(), rate: 17000, out_rate: None,
            shift: 0, r_shift: 0, g_shift: 0, b_shift: 0, crush: 0, sox: Sox::default(),
        }
    }
}

// ───────────────────────────── randomizer ─────────────────────────────

pub struct Rng(pub u64);

impl Rng {
    pub fn new() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Rng(t | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    pub fn fl(&mut self, lo: f32, hi: f32) -> f32 {
        let r = (self.next() % 10_000) as f32 / 10_000.0;
        ((lo + (hi - lo) * r) * 100.0).round() / 100.0
    }
    pub fn chance(&mut self, pct: i64) -> bool {
        self.range(0, 99) < pct
    }
}

/// Per-parameter locks: a locked parameter is left untouched by Randomize.
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Locks {
    pub codec: bool, pub bitrate: bool, pub pix_fmt: bool, pub rate: bool, pub out_rate: bool,
    pub shift: bool, pub r_shift: bool, pub g_shift: bool, pub b_shift: bool, pub crush: bool,
    /// Rack effects, indexed by `Fx::idx`. A locked effect keeps its values, on/off state and slot.
    pub fx: [bool; FX_N],
}

impl Locks {
    pub fn count(&self) -> usize {
        [self.codec, self.bitrate, self.pix_fmt, self.rate, self.out_rate, self.shift, self.r_shift, self.g_shift,
         self.b_shift, self.crush].iter().chain(self.fx.iter()).filter(|b| **b).count()
    }
    pub fn all_sox(&self) -> bool { self.fx.iter().all(|b| *b) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RandMode {
    Balanced,
    Analog,
    Chaos,
    Custom,
}

impl RandMode {
    pub const ALL: [RandMode; 4] = [RandMode::Balanced, RandMode::Analog, RandMode::Chaos, RandMode::Custom];
    pub fn label(self) -> &'static str {
        tr(match self { RandMode::Balanced => Tx::ModeBalanced, RandMode::Analog => Tx::ModeAnalog, RandMode::Chaos => Tx::ModeChaos, RandMode::Custom => Tx::ModeCustom })
    }
    pub fn hint(self) -> &'static str {
        tr(match self { RandMode::Balanced => Tx::HintBalanced, RandMode::Analog => Tx::HintAnalog, RandMode::Chaos => Tx::HintChaos, RandMode::Custom => Tx::HintCustom })
    }
}

fn pick<'a>(r: &mut Rng, v: &[&'a str]) -> &'a str {
    v[r.range(0, v.len() as i64 - 1) as usize]
}

pub fn randomize(p: &mut Params, l: Locks, r: &mut Rng, mode: RandMode, cu: &RandCustom) {
    let chaos = matches!(mode, RandMode::Chaos | RandMode::Custom);
    if !l.codec { p.codec = [Codec::Mp3, Codec::Opus, Codec::Aac][r.range(0, 2) as usize]; }
    if !l.bitrate {
        p.bitrate = match mode {
            RandMode::Balanced => r.range(12, 56),
            RandMode::Analog => r.range(16, 48),
            RandMode::Chaos => r.range(6, 48),
            RandMode::Custom => r.range(cu.bitrate.0 as i64, cu.bitrate.1 as i64),
        } as u32;
    }
    if !l.pix_fmt {
        let f = match mode {
            RandMode::Chaos | RandMode::Custom => PIX_FMTS[r.range(0, 5) as usize],
            RandMode::Balanced if r.chance(85) => pick(r, &["yuv444p", "yuv420p", "gbrp", "gray"]),
            RandMode::Balanced => pick(r, &["rgb24", "bgr24"]),
            RandMode::Analog => pick(r, &["gray", "gray", "yuv420p", "yuv420p", "gbrp"]),
        };
        p.pix_fmt = f.into();
    }
    if !l.rate {
        p.rate = if mode == RandMode::Custom { (r.range(cu.rate.0 as i64, cu.rate.1 as i64) / 100 * 100).max(6000) as u32 } else { (r.range(60, 480) * 100) as u32 };
    }
    // Output Rate never participates in Randomize: it turns the photo into noise. Off = equal to Input Rate.
    if !l.out_rate { p.out_rate = None; }
    if !l.shift {
        p.shift = match mode {
            RandMode::Balanced => if r.chance(80) { r.range(0, 9000) as u32 } else { 0 },
            RandMode::Analog => if r.chance(50) { r.range(0, 4000) as u32 } else { 0 },
            RandMode::Chaos => if r.chance(60) { r.range(0, 9000) as u32 } else { 0 },
            RandMode::Custom => if r.chance(cu.shift_chance as i64) { r.range(0, cu.shift_max as i64) as u32 } else { 0 },
        };
    }
    for (c, locked) in [(&mut p.r_shift, l.r_shift), (&mut p.g_shift, l.g_shift), (&mut p.b_shift, l.b_shift)] {
        if !locked {
            *c = match mode {
                RandMode::Balanced => if r.chance(40) { r.range(0, 25) as u32 } else { 0 },
                RandMode::Analog => if r.chance(20) { r.range(0, 25) as u32 } else { 0 },
                RandMode::Chaos => if r.chance(35) { r.range(0, 6000) as u32 } else { 0 },
                RandMode::Custom => if r.chance(cu.rgb_chance as i64) { r.range(0, cu.rgb_max as i64) as u32 } else { 0 },
            };
        }
    }
    if !l.crush {
        p.crush = match mode {
            RandMode::Balanced => if r.chance(20) { r.range(1, 2) as u8 } else { 0 },
            RandMode::Analog => 0,
            RandMode::Chaos => if r.chance(30) { r.range(1, 4) as u8 } else { 0 },
            RandMode::Custom => if cu.crush_max > 0 && r.chance(50) { r.range(1, cu.crush_max as i64) as u8 } else { 0 },
        };
    }

    let s = &mut p.sox;
    if !l.all_sox() { s.raw.clear(); }
    let mi = match mode { RandMode::Balanced => 0, RandMode::Analog => 1, RandMode::Chaos | RandMode::Custom => 2 };
    for fx in Fx::ALL {
        let i = fx.idx();
        if l.fx[i] { continue; }
        let spec = fx.spec();
        s.on[i] = if mode == RandMode::Custom { r.chance(cu.fx_chance as i64) } else { r.chance(spec.chance[mi]) };
        for (k, q) in spec.params.iter().enumerate().filter(|(_, q)| !q.label.is_empty()) {
            s.v[i][k] = if q.int { r.range(q.lo as i64, q.hi as i64) as f32 } else { r.fl(q.lo, q.hi) };
        }
    }
    // non-chaos modes always carry at least one modulation effect (Echo..Reverb), when any of them is unlocked
    if !chaos && !(0..4).any(|i| s.on[i]) {
        let open: Vec<usize> = (0..4).filter(|i| !l.fx[*i]).collect();
        if !open.is_empty() {
            s.on[open[r.range(0, open.len() as i64 - 1) as usize]] = true;
        }
    }
    // shuffle the rack order: locked effects keep their slots, the others trade places
    let slots: Vec<usize> = (0..FX_N).filter(|i| !l.fx[s.order[*i].idx()]).collect();
    let mut free: Vec<Fx> = slots.iter().map(|i| s.order[*i]).collect();
    for i in (1..free.len()).rev() {
        free.swap(i, r.range(0, i as i64) as usize);
    }
    for (slot, fx) in slots.into_iter().zip(free) {
        s.order[slot] = fx;
    }
    // filter frequencies stay below Nyquist of the rate sox actually sees (after the final order is known)
    s.clamp_freqs(p.out_rate.unwrap_or(p.rate), &l.fx);
}
