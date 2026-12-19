//! Mini analyzer: RGB histogram of the result / waveform of the distorted (decoded) signal.

pub const WAVE_BINS: usize = 192;

#[derive(Clone)]
pub struct Scope {
    pub hist: Box<[[u32; 256]; 3]>,
    /// Min / max byte per bin of the decoded signal.
    pub wave: Vec<(u8, u8)>,
    /// Share of channel values at 0 / 255 in the picture and in the signal (0..1).
    pub clip_px: f32,
    pub clip_wave: f32,
}

impl Scope {
    pub fn empty() -> Scope {
        Scope { hist: Box::new([[0; 256]; 3]), wave: vec![], clip_px: 0.0, clip_wave: 0.0 }
    }

    pub fn compute(rgb: &[u8], signal: Option<&[u8]>) -> Scope {
        let mut s = Scope::empty();
        let px = rgb.len() / 3;
        let step = (px / 1_000_000).max(1);
        let (mut n, mut clip) = (0u64, 0u64);
        for p in rgb.chunks_exact(3).step_by(step) {
            for c in 0..3 {
                s.hist[c][p[c] as usize] += 1;
                clip += (p[c] == 0 || p[c] == 255) as u64;
            }
            n += 3;
        }
        s.clip_px = if n > 0 { clip as f32 / n as f32 } else { 0.0 };
        if let Some(d) = signal.filter(|d| !d.is_empty()) {
            let per = d.len().div_ceil(WAVE_BINS);
            s.wave = d.chunks(per).map(|c| (*c.iter().min().unwrap(), *c.iter().max().unwrap())).collect();
            let st = (d.len() / 500_000).max(1);
            let (mut k, mut cl) = (0u64, 0u64);
            for b in d.iter().step_by(st) {
                k += 1;
                cl += (*b == 0 || *b == 255) as u64;
            }
            s.clip_wave = cl as f32 / k.max(1) as f32;
        }
        s
    }
}
