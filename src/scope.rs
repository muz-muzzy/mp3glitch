//! Mini analyzer: RGB histogram of the result / waveform of the distorted (decoded) signal.

use crate::*;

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

/// Draw the scope into a ~56 px tall strip. `wave` selects the oscilloscope view.
pub fn draw_scope(ui: &mut egui::Ui, s: Option<&Scope>, wave: bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, if pal().dark { Color32::from_rgb(10, 11, 14) } else { Color32::from_rgb(236, 238, 243) });
    p.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, pal().card_stroke), egui::StrokeKind::Inside);
    let Some(s) = s else { return };
    let inner = rect.shrink2(Vec2::new(3.0, 3.0));
    let red = pal().error;
    let clip = if wave { s.clip_wave } else { s.clip_px };
    if wave {
        if s.wave.is_empty() {
            return;
        }
        let n = s.wave.len() as f32;
        let mid = inner.center().y;
        p.line_segment([Pos2::new(inner.min.x, mid), Pos2::new(inner.max.x, mid)], egui::Stroke::new(1.0, pal().card_stroke));
        let col = pal().accent_hover;
        for (i, (lo, hi)) in s.wave.iter().enumerate() {
            let x = inner.min.x + (i as f32 + 0.5) / n * inner.width();
            let y = |v: u8| inner.max.y - v as f32 / 255.0 * inner.height();
            p.line_segment([Pos2::new(x, y(*hi)), Pos2::new(x, y(*lo).max(y(*hi) + 1.0))], egui::Stroke::new((inner.width() / n).max(1.0), col));
            if *hi == 255 {
                p.circle_filled(Pos2::new(x, inner.min.y), 1.2, red);
            }
            if *lo == 0 {
                p.circle_filled(Pos2::new(x, inner.max.y), 1.2, red);
            }
        }
    } else {
        const COLS: usize = 128;
        let peak = (0..3).flat_map(|c| (0..COLS).map(move |i| (c, i))).map(|(c, i)| {
            // skip the two clipping bins when scaling, so a few black pixels do not flatten the rest
            (i * 2..i * 2 + 2).filter(|b| *b != 0 && *b != 255).map(|b| s.hist[c][b]).sum::<u32>()
        }).max().unwrap_or(1).max(1) as f32;
        let tint = [Color32::from_rgb(235, 70, 70), Color32::from_rgb(70, 200, 90), Color32::from_rgb(80, 130, 245)];
        for (c, col) in tint.iter().enumerate() {
            let col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), if pal().dark { 120 } else { 150 });
            for i in 0..COLS {
                let v: u32 = (i * 2..i * 2 + 2).map(|b| s.hist[c][b]).sum();
                let h = (v as f32 / peak).min(1.0).sqrt() * inner.height();
                if h < 0.5 {
                    continue;
                }
                let x0 = inner.min.x + i as f32 / COLS as f32 * inner.width();
                let x1 = inner.min.x + (i + 1) as f32 / COLS as f32 * inner.width();
                p.rect_filled(Rect::from_min_max(Pos2::new(x0, inner.max.y - h), Pos2::new(x1, inner.max.y)), 0.0, col);
            }
        }
    }
    if clip > 0.01 {
        let t = format!("clip {:.0}%", clip * 100.0);
        p.text(Pos2::new(rect.max.x - 5.0, rect.min.y + 3.0), egui::Align2::RIGHT_TOP, t, egui::FontId::monospace(9.5), red);
    }
    resp.on_hover_text(tr(Tx::ScopeTip));
}
