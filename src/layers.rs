//! Correction layers: every layer has its own full parameter set, visibility, opacity and a mask.
//! Masks are resolution-independent: a rect in normalized image coordinates or a binary bitmap (≤ `MASK_MAX` px).

use crate::*;

/// Longest side of a painted (lasso / brush) mask bitmap.
pub const MASK_MAX: u32 = 768;
pub const MAX_LAYERS: usize = 30;

/// Binary mask bitmap, 0 / 255 per pixel.
#[derive(Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

/// Bitmap size for an image of `w`×`h` (aspect kept, never upscaled past the image itself).
pub fn mask_dims(w: u32, h: u32) -> (u32, u32) {
    let k = (MASK_MAX as f32 / w.max(h) as f32).min(1.0);
    (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
}

impl Bitmap {
    pub fn filled(w: u32, h: u32, v: u8) -> Bitmap {
        Bitmap { w, h, data: vec![v; (w * h) as usize] }
    }

    pub fn from_rect(w: u32, h: u32, r: [f32; 4]) -> Bitmap {
        let mut b = Bitmap::filled(w, h, 0);
        for y in 0..h {
            let fy = (y as f32 + 0.5) / h as f32;
            for x in 0..w {
                let fx = (x as f32 + 0.5) / w as f32;
                if fx >= r[0] && fx < r[2] && fy >= r[1] && fy < r[3] {
                    b.data[(y * w + x) as usize] = 255;
                }
            }
        }
        b
    }

    /// Set a disc (centre / radius in bitmap pixels) to `v`.
    pub fn stamp(&mut self, cx: f32, cy: f32, r: f32, v: u8) {
        let (w, h) = (self.w as i32, self.h as i32);
        let (y0, y1) = (((cy - r).floor() as i32).max(0), ((cy + r).ceil() as i32).min(h - 1));
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            let d2 = r * r - dy * dy;
            if d2 < 0.0 {
                continue;
            }
            let half = d2.sqrt();
            let x0 = ((cx - half - 0.5).ceil() as i32).max(0);
            let x1 = ((cx + half - 0.5).floor() as i32).min(w - 1);
            if x0 <= x1 {
                self.data[(y * w + x0) as usize..=(y * w + x1) as usize].fill(v);
            }
        }
    }

    /// Copy shifted by whole pixels (what leaves the frame is lost, the rest is empty).
    pub fn shifted(&self, dx: i32, dy: i32) -> Bitmap {
        let (w, h) = (self.w as i32, self.h as i32);
        let mut out = Bitmap::filled(self.w, self.h, 0);
        let (x0, x1) = (dx.max(0), (w + dx).min(w));
        if x0 >= x1 {
            return out;
        }
        for y in 0..h {
            let sy = y - dy;
            if (0..h).contains(&sy) {
                let src = &self.data[(sy * w + x0 - dx) as usize..(sy * w + x1 - dx) as usize];
                out.data[(y * w + x0) as usize..(y * w + x1) as usize].copy_from_slice(src);
            }
        }
        out
    }

    /// Axis-aligned filled box (bitmap pixels, clipped).
    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, v: u8) {
        let (w, h) = (self.w as i32, self.h as i32);
        let (x0, x1) = (x0.max(0), x1.min(w));
        for y in y0.max(0)..y1.min(h) {
            if x0 < x1 {
                self.data[(y * w + x0) as usize..(y * w + x1) as usize].fill(v);
            }
        }
    }

    /// Stamp discs along the segment so a fast stroke stays continuous.
    pub fn stroke(&mut self, a: (f32, f32), b: (f32, f32), r: f32, v: u8) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = (len / (r * 0.4).max(0.5)).ceil().max(1.0) as usize;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.stamp(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, v);
        }
    }

    /// Even-odd polygon fill (points in bitmap pixels) → 0 / 255 coverage of the same size.
    pub fn polygon(w: u32, h: u32, pts: &[(f32, f32)]) -> Bitmap {
        let mut b = Bitmap::filled(w, h, 0);
        if pts.len() < 3 {
            return b;
        }
        let mut xs: Vec<f32> = vec![];
        for y in 0..h {
            let cy = y as f32 + 0.5;
            xs.clear();
            for i in 0..pts.len() {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                if (p.1 <= cy) != (q.1 <= cy) {
                    xs.push(p.0 + (cy - p.1) / (q.1 - p.1) * (q.0 - p.0));
                }
            }
            xs.sort_by(|a, c| a.partial_cmp(c).unwrap_or(std::cmp::Ordering::Equal));
            for pair in xs.chunks_exact(2) {
                let x0 = ((pair[0] - 0.5).ceil().max(0.0)) as u32;
                let x1 = ((pair[1] - 0.5).ceil().min(w as f32)).max(0.0) as u32;
                if x0 < x1 {
                    b.data[(y * w + x0) as usize..(y * w + x1) as usize].fill(255);
                }
            }
        }
        b
    }

    /// Run-length encoding: alternating run lengths, starting with a run of zeros.
    pub fn to_rle(&self) -> Vec<u32> {
        let mut out = vec![];
        let (mut cur, mut run) = (false, 0u32);
        for &v in &self.data {
            if (v >= 128) == cur {
                run += 1;
            } else {
                out.push(run);
                cur = !cur;
                run = 1;
            }
        }
        out.push(run);
        out
    }

    pub fn from_rle(w: u32, h: u32, rle: &[u32]) -> Option<Bitmap> {
        let n = (w as usize).checked_mul(h as usize)?;
        if w == 0 || h == 0 || n > 64_000_000 {
            return None;
        }
        let mut data = Vec::with_capacity(n);
        for (i, r) in rle.iter().enumerate() {
            if data.len() + *r as usize > n {
                return None;
            }
            data.resize(data.len() + *r as usize, if i % 2 == 1 { 255 } else { 0 });
        }
        (data.len() == n).then_some(Bitmap { w, h, data })
    }

    /// Separable box blur (edge-replicating), `passes` times.
    fn blur(&mut self, r: usize, passes: usize) {
        if r == 0 {
            return;
        }
        let (w, h) = (self.w as usize, self.h as usize);
        let d = (2 * r + 1) as i32;
        let mut tmp = vec![0u8; self.data.len()];
        for _ in 0..passes {
            // horizontal (rows in parallel)
            let src = &self.data;
            par_rows(&mut tmp, w, |y, out| {
                let row = &src[y * w..(y + 1) * w];
                let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize] as i32;
                let mut sum: i32 = (-(r as isize)..=r as isize).map(at).sum();
                for (x, o) in out.iter_mut().enumerate() {
                    *o = (sum / d) as u8;
                    sum += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
                }
            });
            // vertical: running column sums, walking row by row (cache friendly)
            let row_of = |i: isize| i.clamp(0, h as isize - 1) as usize * w;
            let mut sums = vec![0i32; w];
            for i in -(r as isize)..=r as isize {
                let o = row_of(i);
                for (s, v) in sums.iter_mut().zip(&tmp[o..o + w]) {
                    *s += *v as i32;
                }
            }
            for y in 0..h {
                for (o, s) in self.data[y * w..(y + 1) * w].iter_mut().zip(&sums) {
                    *o = (*s / d) as u8;
                }
                let (add, sub) = (row_of(y as isize + r as isize + 1), row_of(y as isize - r as isize));
                for x in 0..w {
                    sums[x] += tmp[add + x] as i32 - tmp[sub + x] as i32;
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Shape {
    /// The whole picture.
    Full,
    /// `[x0, y0, x1, y1]` in 0..1 image coordinates.
    Rect([f32; 4]),
    /// Lasso / brush result.
    Bitmap(Arc<Bitmap>),
}

#[derive(Clone, PartialEq)]
pub struct Mask {
    pub shape: Shape,
    pub invert: bool,
    /// Edge softness, percent of the shorter image side (0..=FEATHER_MAX).
    pub feather: u32,
}

pub const FEATHER_MAX: u32 = 25;

impl Default for Mask {
    fn default() -> Self {
        Mask { shape: Shape::Full, invert: false, feather: 0 }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Mask {
    pub fn is_default(&self) -> bool {
        matches!(self.shape, Shape::Full) && !self.invert && self.feather == 0
    }

    /// Covers the whole picture with full strength: no per-pixel alpha is needed.
    pub fn is_full(&self) -> bool {
        matches!(self.shape, Shape::Full) && !self.invert
    }

    /// Per-pixel strength (0..=255) at image size `w`×`h`; `None` means "everywhere".
    pub fn alpha(&self, w: usize, h: usize) -> Option<Vec<u8>> {
        if self.is_full() {
            return None;
        }
        let mut out = vec![0u8; w * h];
        let feather_px = self.feather as f32 / 100.0 * w.min(h) as f32;
        let inv = self.invert;
        match &self.shape {
            Shape::Full => out.fill(0), // inverted full
            Shape::Rect(r) => {
                let (x0, y0, x1, y1) = (r[0] * w as f32, r[1] * h as f32, r[2] * w as f32, r[3] * h as f32);
                let wd = (feather_px * 2.0).max(1.0);
                par_rows(&mut out, w, |y, row| {
                    let py = y as f32 + 0.5;
                    let dy = (py - y0).min(y1 - py);
                    for (x, o) in row.iter_mut().enumerate() {
                        let px = x as f32 + 0.5;
                        let d = (px - x0).min(x1 - px).min(dy);
                        let a = smooth(0.5 + d / wd);
                        *o = (if inv { 1.0 - a } else { a } * 255.0).round() as u8;
                    }
                });
            }
            Shape::Bitmap(b) => {
                let k = b.w as f32 / w as f32;
                let r = (feather_px * k).round() as usize;
                let blurred;
                let bm: &Bitmap = if r > 0 {
                    let mut c = (**b).clone();
                    c.blur(r, 2);
                    blurred = c;
                    &blurred
                } else {
                    b
                };
                let (bw, bh) = (bm.w as usize, bm.h as usize);
                let sharp = if self.feather == 0 { (w as f32 / bw as f32).max(1.0) } else { 1.0 };
                let (sx, sy) = (bw as f32 / w as f32, bh as f32 / h as f32);
                // per-column sample positions are the same for every row
                let cols: Vec<(usize, usize, f32)> = (0..w).map(|x| {
                    let u = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, bw as f32 - 1.0);
                    let x0 = u.floor() as usize;
                    (x0, (x0 + 1).min(bw - 1), u.fract())
                }).collect();
                par_rows(&mut out, w, |y, row| {
                    let v = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, bh as f32 - 1.0);
                    let (y0, fy) = (v.floor() as usize, v.fract());
                    let y1 = (y0 + 1).min(bh - 1);
                    let (r0, r1) = (&bm.data[y0 * bw..(y0 + 1) * bw], &bm.data[y1 * bw..(y1 + 1) * bw]);
                    for (o, &(x0, x1, fx)) in row.iter_mut().zip(&cols) {
                        let top = r0[x0] as f32 * (1.0 - fx) + r0[x1] as f32 * fx;
                        let bot = r1[x0] as f32 * (1.0 - fx) + r1[x1] as f32 * fx;
                        let val = (top * (1.0 - fy) + bot * fy) / 255.0;
                        let a = ((val - 0.5) * sharp + 0.5).clamp(0.0, 1.0);
                        *o = (if inv { 1.0 - a } else { a } * 255.0).round() as u8;
                    }
                });
            }
        }
        Some(out)
    }

    /// Effective (inverted) strength of a bitmap mask as a tinted RGBA overlay at bitmap resolution.
    pub fn overlay(&self, tint: Color32) -> Option<egui::ColorImage> {
        let Shape::Bitmap(b) = &self.shape else { return None };
        let px: Vec<Color32> = b.data.iter().map(|v| {
            let a = if self.invert { 255 - v } else { *v };
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), (a as f32 * 0.42) as u8)
        }).collect();
        Some(egui::ColorImage::new([b.w as usize, b.h as usize], px))
    }
}

#[derive(Clone)]
pub struct Layer {
    /// Stable identity (worker caches are keyed by it).
    pub id: u64,
    pub name: String,
    pub visible: bool,
    /// 0..=100 %.
    pub opacity: u32,
    pub mask: Mask,
    pub params: Params,
    pub locks: Locks,
    /// Created by Randomize zones; replaced by the next zone Randomize. Not stored in presets.
    pub auto: bool,
}

/// Locks are interface state, not part of an undo step.
impl PartialEq for Layer {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id && self.name == o.name && self.visible == o.visible && self.opacity == o.opacity
            && self.mask == o.mask && self.params == o.params && self.auto == o.auto
    }
}

impl Layer {
    pub fn new(id: u64, name: String, params: Params) -> Layer {
        Layer { id, name, visible: true, opacity: 100, mask: Mask::default(), params, locks: Locks::default(), auto: false }
    }
}

/// Bottom → top. Every visible layer is blended over the result of the ones below (the first over the original).
#[derive(Clone, PartialEq)]
pub struct Layers {
    pub list: Vec<Layer>,
    pub active: usize,
}

impl Layers {
    pub fn single(id: u64, params: Params) -> Layers {
        Layers { list: vec![Layer::new(id, tr(Tx::LayerBase).into(), params)], active: 0 }
    }
    pub fn cur(&self) -> &Layer { &self.list[self.active.min(self.list.len() - 1)] }
    pub fn cur_mut(&mut self) -> &mut Layer {
        let i = self.active.min(self.list.len() - 1);
        &mut self.list[i]
    }
    /// Is this just one untouched full-picture layer (nothing worth a `layers` key in a preset)?
    pub fn is_plain(&self) -> bool {
        let l = &self.list[0];
        self.list.len() == 1 && l.visible && l.opacity == 100 && l.mask.is_default()
    }
    pub fn next_name(&self) -> String {
        let n = self.list.len() + 1;
        let mut k = n;
        while self.list.iter().any(|l| l.name == format!("{} {k}", tr(Tx::LayerWord))) {
            k += 1;
        }
        format!("{} {k}", tr(Tx::LayerWord))
    }
    /// Insert above the active layer and select it.
    pub fn insert_above(&mut self, l: Layer) {
        let at = (self.active + 1).min(self.list.len());
        self.list.insert(at, l);
        self.active = at;
    }
    /// Move the layer at `from` to index `to`; the moved layer becomes active.
    pub fn move_to(&mut self, from: usize, to: usize) {
        if from < self.list.len() && to < self.list.len() && from != to {
            let l = self.list.remove(from);
            self.list.insert(to, l);
            self.active = to;
        }
    }
    pub fn delete_at(&mut self, i: usize) {
        if self.list.len() > 1 && i < self.list.len() {
            self.list.remove(i);
            self.active = if self.active > i || self.active >= self.list.len() { self.active.saturating_sub(1).min(self.list.len() - 1) } else { self.active };
        }
    }
    pub fn delete_active(&mut self) {
        if self.list.len() > 1 {
            self.list.remove(self.active);
            self.active = self.active.min(self.list.len() - 1);
        }
    }
    /// Move the active layer by `d` slots (+1 = towards the top).
    pub fn move_active(&mut self, d: isize) {
        let to = self.active as isize + d;
        if to >= 0 && (to as usize) < self.list.len() {
            self.list.swap(self.active, to as usize);
            self.active = to as usize;
        }
    }
}

/// Deterministic hash → 0..1 (used for loop-safe pseudo-random animation values).
pub fn hash01(seed: u64, k: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).wrapping_add(0x1656_67B1);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth closed "organic" contour (radial noise), normalized image coordinates.
/// `area` is the target fraction of the canvas, `img` the pixel size (to keep the shape roughly round in pixels).
fn blob_polygon(r: &mut Rng, area: f32, img: (u32, u32)) -> Vec<(f32, f32)> {
    const N: usize = 56;
    let amp: [f32; 3] = [r.fl(0.12, 0.3), r.fl(0.05, 0.18), r.fl(0.02, 0.1)];
    let ph: [f32; 3] = [r.fl(0.0, 6.28), r.fl(0.0, 6.28), r.fl(0.0, 6.28)];
    let k = 1.0 + amp.iter().map(|a| a * a / 2.0).sum::<f32>();
    let asp = r.fl(0.7, 1.4);
    let (iw, ih) = (img.0.max(1) as f32, img.1.max(1) as f32);
    let rx = (area / (std::f32::consts::PI * k) * asp * ih / iw).sqrt();
    let ry = area / (std::f32::consts::PI * k) / rx;
    let reach = 1.0 + amp.iter().sum::<f32>();
    let (mx, my) = ((rx * reach).min(0.5), (ry * reach).min(0.5));
    let (cx, cy) = (r.fl(mx, 1.0 - mx), r.fl(my, 1.0 - my));
    (0..N).map(|i| {
        let th = i as f32 / N as f32 * std::f32::consts::TAU;
        let rad = 1.0 + (0..3).map(|j| amp[j] * ((j + 1) as f32 * th + ph[j]).sin()).sum::<f32>();
        ((cx + rx * rad * th.cos()).clamp(0.0, 1.0), (cy + ry * rad * th.sin()).clamp(0.0, 1.0))
    }).collect()
}

/// Jagged lightning / crack lines with side branches, painted as thick strokes. Coverage ≈ `area`.
fn crack_bitmap(r: &mut Rng, area: f32, bw: u32, bh: u32) -> Bitmap {
    let mut b = Bitmap::filled(bw, bh, 0);
    let (fw, fh) = (bw as f32, bh as f32);
    let bolts = r.range(1, 3) as usize;
    let mut segs: Vec<((f32, f32), (f32, f32))> = vec![];
    let mut total = 0.0f32;
    for _ in 0..bolts {
        let horizontal = r.chance(50);
        let (mut p, dir) = if horizontal {
            ((r.fl(0.0, 0.2) * fw, r.fl(0.15, 0.85) * fh), (1.0f32, r.fl(-0.3, 0.3)))
        } else {
            ((r.fl(0.15, 0.85) * fw, r.fl(0.0, 0.2) * fh), (r.fl(-0.3, 0.3), 1.0f32))
        };
        let reach = r.fl(0.5, 1.0) * if horizontal { fw } else { fh };
        let step = reach / r.range(8, 22) as f32;
        let mut walked = 0.0;
        let mut forks = vec![];
        while walked < reach {
            let jag = r.fl(-1.0, 1.0) * step * 1.1;
            let q = if horizontal { (p.0 + step, p.1 + jag + dir.1 * step) } else { (p.0 + jag + dir.0 * step, p.1 + step) };
            let q = (q.0.clamp(0.0, fw), q.1.clamp(0.0, fh));
            segs.push((p, q));
            total += ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt();
            if r.chance(22) {
                forks.push(q);
            }
            p = q;
            walked += step;
        }
        for f in forks {
            let mut p = f;
            let ang = r.fl(-1.2, 1.2) + if horizontal { 0.0 } else { std::f32::consts::FRAC_PI_2 };
            let sgn = if r.chance(50) { 1.0 } else { -1.0 };
            let (dx, dy) = (ang.cos() * sgn, ang.sin() * sgn);
            for _ in 0..r.range(2, 6) {
                let l = step * r.fl(0.5, 1.2);
                let q = ((p.0 + dx * l + r.fl(-0.6, 0.6) * l).clamp(0.0, fw), (p.1 + dy * l + r.fl(-0.6, 0.6) * l).clamp(0.0, fh));
                segs.push((p, q));
                total += ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt();
                p = q;
            }
        }
    }
    let rad = (area * fw * fh / total.max(1.0) / 2.0).clamp(1.0, fw.min(fh) * 0.08);
    for (p, q) in segs {
        b.stroke(p, q, rad, 255);
    }
    b
}

/// Scattered clusters of small "dead pixel" blocks. Coverage ≈ `area`.
fn dust_bitmap(r: &mut Rng, area: f32, bw: u32, bh: u32) -> Bitmap {
    let mut b = Bitmap::filled(bw, bh, 0);
    let (fw, fh) = (bw as f32, bh as f32);
    let clusters = r.range(3, 9);
    let side = (fw.min(fh) * r.fl(0.01, 0.035)).max(2.0);
    let per = ((area * fw * fh) / (side * side) / clusters as f32 * 0.8).max(3.0) as i64;
    for _ in 0..clusters {
        let (cx, cy) = (r.fl(0.05, 0.95) * fw, r.fl(0.05, 0.95) * fh);
        let spread = fw.min(fh) * r.fl(0.05, 0.22);
        for _ in 0..per {
            let (x, y) = (cx + r.fl(-1.0, 1.0) * spread, cy + r.fl(-1.0, 1.0) * spread * r.fl(0.4, 1.0));
            let k = side * r.fl(0.5, 1.8);
            let kw = if r.chance(25) { k * r.fl(2.0, 5.0) } else { k };
            b.fill_rect(x as i32, y as i32, (x + kw) as i32, (y + k) as i32, 255);
        }
    }
    b
}

/// Horizontal / vertical displaced glitch bars of different lengths. Coverage ≈ `area`.
fn bars_bitmap(r: &mut Rng, area: f32, bw: u32, bh: u32) -> Bitmap {
    let mut b = Bitmap::filled(bw, bh, 0);
    let (fw, fh) = (bw as f32, bh as f32);
    let vertical = r.chance(25);
    let (len_all, thick_all) = if vertical { (fh, fw) } else { (fw, fh) };
    let n = r.range(5, 18);
    let mut budget = area * fw * fh;
    let mean = budget / n as f32;
    let band = r.fl(0.25, 1.0) * thick_all;
    let band0 = r.fl(0.0, 1.0) * (thick_all - band);
    for _ in 0..n {
        if budget <= 0.0 {
            break;
        }
        let len = (len_all * r.fl(0.08, 0.9)).max(2.0);
        let th = (mean * r.fl(0.4, 1.6) / len).clamp(1.0, thick_all * 0.2);
        let (a0, p0) = (r.fl(0.0, 1.0) * (len_all - len).max(0.0), band0 + r.fl(0.0, 1.0) * band);
        let (x0, y0, x1, y1) = if vertical { (p0, a0, p0 + th, a0 + len) } else { (a0, p0, a0 + len, p0 + th) };
        b.fill_rect(x0 as i32, y0 as i32, x1.ceil() as i32, y1.ceil() as i32, 255);
        budget -= len * th;
    }
    b
}

/// Asymmetric torn contour: uneven radii with sharp spikes and notches.
fn ragged_polygon(r: &mut Rng, area: f32, img: (u32, u32)) -> Vec<(f32, f32)> {
    let n = r.range(14, 40) as usize;
    let (iw, ih) = (img.0.max(1) as f32, img.1.max(1) as f32);
    let rad: Vec<f32> = (0..n).map(|_| if r.chance(30) { r.fl(1.2, 2.2) } else { r.fl(0.35, 1.0) }).collect();
    let mean_sq = rad.iter().map(|v| v * v).sum::<f32>() / n as f32;
    let asp = r.fl(0.5, 1.8);
    let rx = (area / (std::f32::consts::PI * mean_sq) * asp * ih / iw).sqrt();
    let ry = area / (std::f32::consts::PI * mean_sq) / rx;
    let (cx, cy) = (r.fl(0.1, 0.9), r.fl(0.1, 0.9));
    let skew = r.fl(-0.4, 0.4);
    let mut th = r.fl(0.0, 6.28);
    (0..n).map(|i| {
        th += std::f32::consts::TAU / n as f32 * r.fl(0.4, 1.6);
        let (c, s) = (th.cos() * rad[i], th.sin() * rad[i]);
        ((cx + rx * (c + skew * s)).clamp(0.0, 1.0), (cy + ry * s).clamp(0.0, 1.0))
    }).collect()
}

/// A random non-rectangular mask of the given preset (`Mixed` / `Rect` pick one of the five geometries).
fn random_bitmap(r: &mut Rng, kind: ZoneShape, area: f32, img: (u32, u32)) -> Bitmap {
    let (bw, bh) = mask_dims(img.0, img.1);
    let poly = |pts: Vec<(f32, f32)>| {
        let pts: Vec<(f32, f32)> = pts.into_iter().map(|(x, y)| (x * bw as f32, y * bh as f32)).collect();
        Bitmap::polygon(bw, bh, &pts)
    };
    let kind = match kind {
        ZoneShape::Mixed | ZoneShape::Rect => [ZoneShape::Blob, ZoneShape::Crack, ZoneShape::Dust, ZoneShape::Bars, ZoneShape::Shards][r.range(0, 4) as usize],
        k => k,
    };
    match kind {
        ZoneShape::Crack => crack_bitmap(r, area, bw, bh),
        ZoneShape::Dust => dust_bitmap(r, area, bw, bh),
        ZoneShape::Bars => bars_bitmap(r, area, bw, bh),
        ZoneShape::Shards => poly(ragged_polygon(r, area, img)),
        _ => poly(blob_polygon(r, area, img)),
    }
}

/// Zones for Randomize: `cfg.zone_count` layers with random rectangular and/or organic (lasso-like) masks
/// and their own random settings.
pub fn random_zones(r: &mut Rng, mode: RandMode, cfg: &RandCfg, img: (u32, u32), next_id: &mut u64, base_name: &dyn Fn(usize) -> String) -> Vec<Layer> {
    let (iw, ih) = (img.0.max(1) as f32, img.1.max(1) as f32);
    (0..cfg.zone_count.clamp(1, MAX_LAYERS as u32) as usize).map(|i| {
        let mut p = Params::default();
        randomize(&mut p, Locks::default(), r, mode, &cfg.custom);
        let area = r.fl(cfg.size_min as f32, cfg.size_max.max(cfg.size_min) as f32) / 100.0;
        // Mixed: every geometry (the rectangle included) equally likely
        let lasso = match cfg.shape {
            ZoneShape::Rect => false,
            ZoneShape::Mixed => r.range(0, 5) != 0,
            _ => true,
        };
        let feather = if r.chance(40) { r.range(1, 6) as u32 } else { 0 };
        let shape = if lasso {
            Shape::Bitmap(Arc::new(random_bitmap(r, cfg.shape, area, img)))
        } else {
            let asp = r.fl(0.5, 2.0);
            let rw = (area * asp * ih / iw).sqrt().min(0.95);
            let rh = (area / rw).min(0.95);
            let (x0, y0) = (r.fl(0.0, 1.0 - rw).max(0.0), r.fl(0.0, 1.0 - rh).max(0.0));
            Shape::Rect([x0, y0, x0 + rw, y0 + rh])
        };
        let id = *next_id;
        *next_id += 1;
        let mut l = Layer::new(id, base_name(i + 1), p);
        l.mask = Mask { shape, invert: false, feather };
        l.opacity = if r.chance(60) { 100 } else { r.range(60, 95) as u32 };
        l.auto = true;
        l
    }).collect()
}

impl Bitmap {
    /// Resampled copy: shifted by (`dx`,`dy`), scaled about its centroid and bent by a low-frequency wave.
    /// All amounts are fractions of the bitmap size.
    pub fn warped(&self, dx: f32, dy: f32, scale: f32, amp: f32, phase: f32) -> Bitmap {
        let (w, h) = (self.w as usize, self.h as usize);
        let (mut sx, mut sy, mut n) = (0.0f64, 0.0f64, 0u64);
        for y in 0..h {
            for x in 0..w {
                if self.data[y * w + x] >= 128 {
                    sx += x as f64;
                    sy += y as f64;
                    n += 1;
                }
            }
        }
        if n == 0 {
            return self.clone();
        }
        let (cx, cy) = (sx as f32 / n as f32 / w as f32, sy as f32 / n as f32 / h as f32);
        let scale = scale.max(0.2);
        let mut out = Bitmap::filled(self.w, self.h, 0);
        let tau = std::f32::consts::TAU;
        // the wave offsets depend on one axis each
        let wu: Vec<f32> = (0..h).map(|y| amp * (tau * ((y as f32 + 0.5) / h as f32 * 1.5) + phase).sin()).collect();
        let wv: Vec<f32> = (0..w).map(|x| amp * (tau * ((x as f32 + 0.5) / w as f32 * 1.5) + phase * 1.3).sin()).collect();
        let src = &self.data;
        par_rows(&mut out.data, w, |y, row| {
            let v = (y as f32 + 0.5) / h as f32;
            for (x, o) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) / w as f32;
                let su = cx + (u - cx - dx) / scale + wu[y];
                let sv = cy + (v - cy - dy) / scale + wv[x];
                let (fx, fy) = (su * w as f32 - 0.5, sv * h as f32 - 0.5);
                if fx < -0.5 || fy < -0.5 || fx > w as f32 - 0.5 || fy > h as f32 - 0.5 {
                    continue;
                }
                let (x0, y0) = (fx.floor().max(0.0) as usize, fy.floor().max(0.0) as usize);
                let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                let g = |a: usize, b: usize| src[b * w + a] as f32;
                let val = (g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx) * (1.0 - ty) + (g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx) * ty;
                *o = if val >= 128.0 { 255 } else { 0 };
            }
        });
        out
    }
}

impl Mask {
    /// The mask deformed for animation. `amount` (0..1) is the current deformation strength, `t` the loop position
    /// (0..1), `seed` makes every layer move differently. `amount == 0` returns the mask untouched.
    pub fn evolved(&self, amount: f32, t: f32, seed: u64) -> Mask {
        if amount <= 0.0 || matches!(self.shape, Shape::Full) {
            return self.clone();
        }
        let tau = std::f32::consts::TAU;
        let ph = |k: u64| hash01(seed, k) * tau;
        let (s1, s2, s3, s4) = ((tau * t + ph(1)).sin(), (tau * t + ph(2)).sin(), (tau * t + ph(3)).sin(), (tau * t + ph(4)).sin());
        let (dx, dy) = (0.25 * amount * s3, 0.25 * amount * s4);
        let shape = match &self.shape {
            Shape::Rect(r) => {
                let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                let (w, h) = (r[2] - r[0], r[3] - r[1]);
                let sc = 1.0 + 0.4 * amount * s1;
                let asp = 1.0 + 0.3 * amount * s2;
                let (nw, nh) = ((w * sc * asp).clamp(0.01, 1.0), (h * sc / asp).clamp(0.01, 1.0));
                let (ncx, ncy) = ((cx + dx).clamp(nw / 2.0, 1.0 - nw / 2.0), (cy + dy).clamp(nh / 2.0, 1.0 - nh / 2.0));
                Shape::Rect([ncx - nw / 2.0, ncy - nh / 2.0, ncx + nw / 2.0, ncy + nh / 2.0])
            }
            Shape::Bitmap(b) => Shape::Bitmap(Arc::new(b.warped(dx, dy, 1.0 + 0.4 * amount * s1, 0.08 * amount, ph(5) + tau * t))),
            Shape::Full => Shape::Full,
        };
        Mask { shape, invert: self.invert, feather: self.feather }
    }
}

/// `Zone 1` → `Zone 1 copy` → `Zone 1 copy 2`…: the first name `taken` does not claim.
pub fn copy_name(taken: &dyn Fn(&str) -> bool, base: &str) -> String {
    let word = tr(Tx::CopyWord);
    let mut root = base.trim();
    // strip an existing " copy" / " copy N" suffix (either language)
    for w in ["copy", "копия"] {
        if let Some(i) = root.rfind(&format!(" {w}")) {
            let tail = root[i + w.len() + 1..].trim();
            if tail.is_empty() || tail.parse::<u32>().is_ok() {
                root = root[..i].trim_end();
                break;
            }
        }
    }
    let first = format!("{root} {word}");
    if !taken(&first) {
        return first;
    }
    (2u32..).map(|n| format!("{first} {n}")).find(|n| !taken(n)).unwrap()
}

impl Bitmap {
    /// Nearest-neighbour resample (used to fit masks to a smaller export resolution).
    pub fn resized(&self, nw: u32, nh: u32) -> Bitmap {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut out = Bitmap::filled(nw, nh, 0);
        let src = &self.data;
        par_rows(&mut out.data, nw as usize, |y, row| {
            let sy = ((y * h) / nh as usize).min(h - 1);
            for (x, o) in row.iter_mut().enumerate() {
                *o = src[sy * w + ((x * w) / nw as usize).min(w - 1)];
            }
        });
        out
    }

    /// Fraction of the bitmap that is set.
    pub fn coverage(&self) -> f32 {
        self.data.iter().filter(|v| **v >= 128).count() as f32 / self.data.len().max(1) as f32
    }

    /// Signed distance field in pixels (chamfer approximation): positive inside the shape, negative outside.
    pub fn sdf(&self) -> Vec<f32> {
        let (w, h) = (self.w as usize, self.h as usize);
        let dist_to = |seed: &dyn Fn(u8) -> bool| -> Vec<f32> {
            const BIG: f32 = 1e9;
            const D: f32 = std::f32::consts::SQRT_2;
            let mut d: Vec<f32> = self.data.iter().map(|v| if seed(*v) { 0.0 } else { BIG }).collect();
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let mut m = d[i];
                    if x > 0 { m = m.min(d[i - 1] + 1.0); }
                    if y > 0 {
                        m = m.min(d[i - w] + 1.0);
                        if x > 0 { m = m.min(d[i - w - 1] + D); }
                        if x + 1 < w { m = m.min(d[i - w + 1] + D); }
                    }
                    d[i] = m;
                }
            }
            for y in (0..h).rev() {
                for x in (0..w).rev() {
                    let i = y * w + x;
                    let mut m = d[i];
                    if x + 1 < w { m = m.min(d[i + 1] + 1.0); }
                    if y + 1 < h {
                        m = m.min(d[i + w] + 1.0);
                        if x + 1 < w { m = m.min(d[i + w + 1] + D); }
                        if x > 0 { m = m.min(d[i + w - 1] + D); }
                    }
                    d[i] = m;
                }
            }
            d
        };
        let to_inside = dist_to(&|v| v >= 128); // for outside pixels
        let to_outside = dist_to(&|v| v < 128); // for inside pixels
        // all-empty / all-full bitmaps get a large constant instead of 1e9
        let cap = (w + h) as f32;
        to_inside.iter().zip(&to_outside).map(|(a, b)| if *a == 0.0 { b.min(cap) } else { -a.min(cap) }).collect()
    }

    pub fn from_sdf(w: u32, h: u32, sdf: &[f32]) -> Bitmap {
        Bitmap { w, h, data: sdf.iter().map(|v| if *v >= 0.0 { 255 } else { 0 }).collect() }
    }
}

/// Precomputed distance fields of a mask and the random shape it morphs into (animation export).
pub struct MorphPlan {
    w: u32,
    h: u32,
    a: Vec<f32>,
    b: Vec<f32>,
}

impl MorphPlan {
    /// Target: a freshly generated random geometry of about the same area, seeded by `seed`.
    pub fn new(src: &Bitmap, seed: u64, img: (u32, u32)) -> MorphPlan {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let area = src.coverage().clamp(0.03, 0.5);
        // random_bitmap sizes for the full image; fit the result to the source bitmap's grid
        let target = random_bitmap(&mut r, ZoneShape::Mixed, area, img);
        let target = if (target.w, target.h) == (src.w, src.h) { target } else { target.resized(src.w, src.h) };
        MorphPlan { w: src.w, h: src.h, a: src.sdf(), b: target.sdf() }
    }

    /// Shape at morph position `k` (0 = source, 1 = target).
    pub fn at(&self, k: f32) -> Bitmap {
        let k = k.clamp(0.0, 1.0);
        let mix: Vec<f32> = self.a.iter().zip(&self.b).map(|(a, b)| a + (b - a) * k).collect();
        Bitmap::from_sdf(self.w, self.h, &mix)
    }
}
