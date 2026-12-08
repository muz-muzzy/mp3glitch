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

#[derive(Clone, PartialEq)]
pub struct Sox {
    pub echo: bool, pub echo_delay: f32, pub echo_decay: f32,
    pub phaser: bool, pub ph_delay: f32, pub ph_decay: f32, pub ph_speed: f32,
    pub flanger: bool, pub fl_delay: f32, pub fl_depth: f32, pub fl_speed: f32, pub fl_regen: f32, pub fl_width: f32,
    pub reverb: bool, pub rv_rev: f32, pub rv_room: f32, pub rv_hf: f32,
    pub overdrive: bool, pub od_gain: f32, pub od_colour: f32,
    /// Effects chain from an imported preset that the sliders can't represent; kept verbatim.
    pub raw: String,
}

impl Default for Sox {
    fn default() -> Self {
        Sox {
            echo: false, echo_delay: 60.0, echo_decay: 0.4,
            phaser: false, ph_delay: 3.0, ph_decay: 0.4, ph_speed: 1.0,
            flanger: false, fl_delay: 3.0, fl_depth: 5.0, fl_speed: 1.0, fl_regen: 15.0, fl_width: 71.0,
            reverb: false, rv_rev: 50.0, rv_room: 50.0, rv_hf: 50.0,
            overdrive: false, od_gain: 10.0, od_colour: 20.0,
            raw: String::new(),
        }
    }
}

pub fn f(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn inr(v: f32, lo: f32, hi: f32) -> bool {
    v >= lo && v <= hi
}

impl Sox {
    pub fn args(&self) -> Vec<String> {
        let mut a: Vec<String> = self.raw.split_whitespace().map(String::from).collect();
        let mut add = |s: String| a.extend(s.split_whitespace().map(String::from));
        if self.echo { add(format!("echo 0.8 0.88 {} {}", f(self.echo_delay), f(self.echo_decay))); }
        if self.phaser { add(format!("phaser 0.8 0.74 {} {} {} -t", f(self.ph_delay), f(self.ph_decay), f(self.ph_speed.clamp(PH_SPEED.0, PH_SPEED.1)))); }
        if self.flanger {
            add(format!("flanger {} {} {} {} {}", f(self.fl_delay), f(self.fl_depth), f(self.fl_regen), f(self.fl_width), f(self.fl_speed)));
        }
        if self.reverb { add(format!("reverb {} {} {}", f(self.rv_rev), f(self.rv_hf), f(self.rv_room))); }
        if self.overdrive { add(format!("overdrive {} {}", f(self.od_gain), f(self.od_colour))); }
        a
    }

    /// Map a preset's sox string back to the rack; anything unrepresentable goes to `raw`.
    pub fn parse(s: &str) -> Sox {
        let raw_only = || Sox { raw: s.trim().to_string(), ..Sox::default() };
        let toks: Vec<&str> = s.split_whitespace().collect();
        let mut out = Sox::default();
        let mut i = 0;
        while i < toks.len() {
            let name = toks[i];
            let mut j = i + 1;
            while j < toks.len() && !matches!(toks[j], "echo" | "phaser" | "flanger" | "reverb" | "overdrive") {
                j += 1;
            }
            let mut args: Vec<&str> = toks[i + 1..j].to_vec();
            if name == "phaser" && args.last() == Some(&"-t") {
                args.pop();
            }
            let nums: Option<Vec<f32>> = args.iter().map(|a| a.parse().ok()).collect();
            let Some(n) = nums else { return raw_only() };
            let ok = match (name, n.len()) {
                ("echo", 4) if !out.echo && inr(n[2], 5.0, 150.0) && inr(n[3], 0.1, 0.7) => {
                    out.echo = true; out.echo_delay = n[2]; out.echo_decay = n[3]; true
                }
                ("phaser", 5) if !out.phaser && inr(n[2], 1.0, 5.0) && inr(n[3], 0.1, 0.7) && inr(n[4], PH_SPEED.0, PH_SPEED.1) => {
                    out.phaser = true; out.ph_delay = n[2]; out.ph_decay = n[3]; out.ph_speed = n[4]; true
                }
                ("flanger", 5) if !out.flanger && inr(n[0], 0.0, 15.0) && inr(n[1], 1.0, 10.0) && inr(n[4], 0.1, 5.0) => {
                    out.flanger = true; out.fl_delay = n[0]; out.fl_depth = n[1]; out.fl_regen = n[2]; out.fl_width = n[3]; out.fl_speed = n[4]; true
                }
                ("reverb", 3) if !out.reverb && inr(n[0], 10.0, 90.0) && inr(n[2], 10.0, 100.0) => {
                    out.reverb = true; out.rv_rev = n[0]; out.rv_hf = n[1]; out.rv_room = n[2]; true
                }
                ("overdrive", 2) if !out.overdrive && inr(n[0], 1.0, 25.0) && inr(n[1], 0.0, 100.0) => {
                    out.overdrive = true; out.od_gain = n[0]; out.od_colour = n[1]; true
                }
                _ => false,
            };
            if !ok {
                return raw_only();
            }
            i = j;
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
    pub echo: bool, pub phaser: bool, pub flanger: bool, pub reverb: bool, pub overdrive: bool,
}

impl Locks {
    pub fn flags(&self) -> [bool; 15] {
        [self.codec, self.bitrate, self.pix_fmt, self.rate, self.out_rate, self.shift, self.r_shift, self.g_shift,
         self.b_shift, self.crush, self.echo, self.phaser, self.flanger, self.reverb, self.overdrive]
    }
    pub fn count(&self) -> usize { self.flags().iter().filter(|b| **b).count() }
    pub fn all_sox(&self) -> bool { self.echo && self.phaser && self.flanger && self.reverb && self.overdrive }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RandMode {
    Balanced,
    Analog,
    Chaos,
}

impl RandMode {
    pub const ALL: [RandMode; 3] = [RandMode::Balanced, RandMode::Analog, RandMode::Chaos];
    pub fn label(self) -> &'static str {
        match self { RandMode::Balanced => "Balanced", RandMode::Analog => "Analog / Tape", RandMode::Chaos => "Chaos" }
    }
    pub fn hint(self) -> &'static str {
        match self {
            RandMode::Balanced => "Читаемая картинка: мягкая хроматика, Global Shift, умеренный битрейт",
            RandMode::Analog => "Плёночный / ленточный look: gray, yuv420p, gbrp, мягкий битрейт",
            RandMode::Chaos => "Полный разброс всех параметров",
        }
    }
}

fn pick<'a>(r: &mut Rng, v: &[&'a str]) -> &'a str {
    v[r.range(0, v.len() as i64 - 1) as usize]
}

pub fn randomize(p: &mut Params, l: Locks, r: &mut Rng, mode: RandMode) {
    let chaos = mode == RandMode::Chaos;
    if !l.codec { p.codec = [Codec::Mp3, Codec::Opus, Codec::Aac][r.range(0, 2) as usize]; }
    if !l.bitrate {
        p.bitrate = match mode {
            RandMode::Balanced => r.range(12, 56),
            RandMode::Analog => r.range(16, 48),
            RandMode::Chaos => r.range(6, 48),
        } as u32;
    }
    if !l.pix_fmt {
        let f = match mode {
            RandMode::Chaos => PIX_FMTS[r.range(0, 5) as usize],
            RandMode::Balanced if r.chance(85) => pick(r, &["yuv444p", "yuv420p", "gbrp", "gray"]),
            RandMode::Balanced => pick(r, &["rgb24", "bgr24"]),
            RandMode::Analog => pick(r, &["gray", "gray", "yuv420p", "yuv420p", "gbrp"]),
        };
        p.pix_fmt = f.into();
    }
    if !l.rate { p.rate = (r.range(60, 480) * 100) as u32; }
    // Output Rate never participates in Randomize: it turns the photo into noise. Off = equal to Input Rate.
    if !l.out_rate { p.out_rate = None; }
    if !l.shift {
        p.shift = match mode {
            RandMode::Balanced => if r.chance(80) { r.range(0, 9000) as u32 } else { 0 },
            RandMode::Analog => if r.chance(50) { r.range(0, 4000) as u32 } else { 0 },
            RandMode::Chaos => if r.chance(60) { r.range(0, 9000) as u32 } else { 0 },
        };
    }
    for (c, locked) in [(&mut p.r_shift, l.r_shift), (&mut p.g_shift, l.g_shift), (&mut p.b_shift, l.b_shift)] {
        if !locked {
            *c = match mode {
                RandMode::Balanced => if r.chance(40) { r.range(0, 25) as u32 } else { 0 },
                RandMode::Analog => if r.chance(20) { r.range(0, 25) as u32 } else { 0 },
                RandMode::Chaos => if r.chance(35) { r.range(0, 6000) as u32 } else { 0 },
            };
        }
    }
    if !l.crush {
        p.crush = match mode {
            RandMode::Balanced => if r.chance(20) { r.range(1, 2) as u8 } else { 0 },
            RandMode::Analog => 0,
            RandMode::Chaos => if r.chance(30) { r.range(1, 4) as u8 } else { 0 },
        };
    }

    let s = &mut p.sox;
    if !l.all_sox() { s.raw.clear(); }
    let (pe, pp, pf, pr, po) = match mode {
        RandMode::Chaos => (25, 25, 25, 20, 15),
        RandMode::Balanced => (40, 35, 35, 30, 8),
        RandMode::Analog => (40, 30, 40, 30, 0),
    };
    if !l.echo { s.echo = r.chance(pe); s.echo_delay = r.fl(5.0, 150.0); s.echo_decay = r.fl(0.1, 0.7); }
    if !l.phaser { s.phaser = r.chance(pp); s.ph_delay = r.fl(1.0, 5.0); s.ph_decay = r.fl(0.1, 0.7); s.ph_speed = r.fl(PH_SPEED.0, PH_SPEED.1); }
    if !l.flanger { s.flanger = r.chance(pf); s.fl_delay = r.fl(0.0, 15.0); s.fl_depth = r.fl(1.0, 10.0); s.fl_speed = r.fl(0.1, 5.0); }
    if !l.reverb { s.reverb = r.chance(pr); s.rv_rev = r.fl(10.0, 90.0); s.rv_room = r.fl(10.0, 100.0); }
    if !l.overdrive { s.overdrive = r.chance(po); s.od_gain = r.fl(1.0, 25.0); s.od_colour = r.fl(0.0, 100.0); }
    // non-chaos modes always carry at least one modulation effect (when any of them is unlocked)
    if !chaos && !(s.echo || s.phaser || s.flanger || s.reverb) {
        let mut open: Vec<u8> = vec![];
        for (i, locked) in [l.echo, l.phaser, l.flanger, l.reverb].into_iter().enumerate() {
            if !locked { open.push(i as u8); }
        }
        if !open.is_empty() {
            match open[r.range(0, open.len() as i64 - 1) as usize] {
                0 => s.echo = true,
                1 => s.phaser = true,
                2 => s.flanger = true,
                _ => s.reverb = true,
            }
        }
    }
}
