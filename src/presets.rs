use crate::*;

/// The processing parameters of one layer, as stored in presets.json.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct PresetParams {
    pub bitrate: String,
    pub pix_fmt: String,
    pub rate: u32,
    #[serde(default)]
    pub sox: String,
    #[serde(default = "d_codec")]
    pub codec: String,
    #[serde(default)]
    pub shift: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub r_shift: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub g_shift: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub b_shift: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crush: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_rate: Option<u32>,
}

/// Mask of a stored layer: `shape` is "full", "rect" (`rect` = [x0,y0,x1,y1], 0..1) or "bitmap" (`w`,`h`,`rle`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct MaskSpec {
    #[serde(default)]
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub w: u32,
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub h: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rle: Vec<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub feather: u32,
}

/// One layer of a multi-layer preset (bottom → top).
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct PresetLayer {
    #[serde(default)]
    pub name: String,
    #[serde(default = "d_true", skip_serializing_if = "is_true")]
    pub visible: bool,
    #[serde(default = "d_100", skip_serializing_if = "is_100")]
    pub opacity: u32,
    #[serde(default, skip_serializing_if = "MaskSpec::is_default")]
    pub mask: MaskSpec,
    #[serde(flatten)]
    pub p: PresetParams,
}

/// `name` + the base layer's parameters (flat, as in older versions) + optional `layers` (the full stack) + unknown keys.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    #[serde(flatten)]
    pub p: PresetParams,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<PresetLayer>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

pub fn d_codec() -> String { "mp3".into() }
pub fn is_zero(v: &usize) -> bool { *v == 0 }
fn is_zero32(v: &u32) -> bool { *v == 0 }
fn is_false(v: &bool) -> bool { !*v }
fn d_true() -> bool { true }
fn is_true(v: &bool) -> bool { *v }
fn d_100() -> u32 { 100 }
fn is_100(v: &u32) -> bool { *v == 100 }

impl MaskSpec {
    fn is_default(&self) -> bool {
        self.rect.is_none() && self.rle.is_empty() && !self.invert && self.feather == 0
    }
    fn from_mask(m: &Mask) -> MaskSpec {
        let mut s = MaskSpec { shape: "full".into(), invert: m.invert, feather: m.feather, ..Default::default() };
        match &m.shape {
            Shape::Full => {}
            Shape::Rect(r) => { s.shape = "rect".into(); s.rect = Some(*r); }
            Shape::Bitmap(b) => { s.shape = "bitmap".into(); s.w = b.w; s.h = b.h; s.rle = b.to_rle(); }
        }
        s
    }
    fn to_mask(&self) -> Mask {
        let shape = match self.shape.as_str() {
            "rect" => match self.rect {
                Some(r) if r.iter().all(|v| v.is_finite()) => {
                    let c = |v: f32| v.clamp(0.0, 1.0);
                    Shape::Rect([c(r[0].min(r[2])), c(r[1].min(r[3])), c(r[0].max(r[2])), c(r[1].max(r[3]))])
                }
                _ => Shape::Full,
            },
            "bitmap" => Bitmap::from_rle(self.w, self.h, &self.rle).map(|b| Shape::Bitmap(Arc::new(b))).unwrap_or(Shape::Full),
            _ => Shape::Full,
        };
        Mask { shape, invert: self.invert, feather: self.feather.min(FEATHER_MAX) }
    }
}

impl PresetParams {
    pub fn from_params(p: &Params) -> PresetParams {
        PresetParams {
            bitrate: format!("{}k", p.bitrate),
            pix_fmt: p.pix_fmt.clone(),
            rate: p.rate,
            sox: p.sox.args().join(" "),
            codec: p.codec.name().into(),
            shift: p.shift as usize,
            r_shift: p.r_shift as usize,
            g_shift: p.g_shift as usize,
            b_shift: p.b_shift as usize,
            crush: p.crush as usize,
            out_rate: p.out_rate,
        }
    }
    pub fn to_params(&self) -> Params {
        Params {
            codec: Codec::parse(&self.codec),
            bitrate: self.bitrate.trim().trim_end_matches('k').parse().unwrap_or(24u32).clamp(6, 128),
            pix_fmt: self.pix_fmt.clone(),
            rate: self.rate.clamp(6000, 48000),
            out_rate: self.out_rate.map(|r| r.clamp(6000, 48000)),
            shift: self.shift.min(50000) as u32,
            r_shift: self.r_shift.min(50000) as u32,
            g_shift: self.g_shift.min(50000) as u32,
            b_shift: self.b_shift.min(50000) as u32,
            crush: self.crush.min(6) as u8,
            sox: Sox::parse(&self.sox),
        }
    }
}

pub fn presets_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".config/mp3glitch/presets.json"))
}

pub fn load_presets() -> Result<Vec<Preset>, String> {
    let Some(path) = presets_path() else { return Ok(vec![]) };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parameters equal as far as a preset can store them (the order of disabled effects is not kept).
fn same_params(a: &Params, b: &Params) -> bool {
    let mut a2 = a.clone();
    a2.sox = b.sox.clone();
    a2 == *b && a.sox.args() == b.sox.args()
}

impl Preset {
    pub fn from_layers(name: &str, ls: &Layers) -> Preset {
        let layers = if ls.is_plain() {
            vec![]
        } else {
            ls.list.iter().map(|l| PresetLayer {
                name: l.name.clone(),
                visible: l.visible,
                opacity: l.opacity,
                mask: MaskSpec::from_mask(&l.mask),
                p: PresetParams::from_params(&l.params),
            }).collect()
        };
        Preset { name: name.into(), p: PresetParams::from_params(&ls.list[0].params), layers, extra: BTreeMap::new() }
    }

    /// The layer stack of this preset; `next_id` hands out fresh layer ids.
    pub fn to_layers(&self, next_id: &mut u64) -> Layers {
        let mut fresh = || { let i = *next_id; *next_id += 1; i };
        if self.layers.is_empty() {
            return Layers::single(fresh(), self.p.to_params());
        }
        let list: Vec<Layer> = self.layers.iter().take(MAX_LAYERS).map(|pl| {
            let mut l = Layer::new(fresh(), pl.name.clone(), pl.p.to_params());
            l.visible = pl.visible;
            l.opacity = pl.opacity.min(100);
            l.mask = pl.mask.to_mask();
            l
        }).collect();
        Layers { list, active: 0 }
    }

    /// Is this a one-layer preset (applied to the active layer only)?
    pub fn is_single(&self) -> bool { self.layers.is_empty() }

    /// Highlight test: a one-layer preset is compared with the active layer, a stack with the whole stack.
    pub fn matches_active(&self, ls: &Layers) -> bool {
        if self.is_single() { same_params(&self.p.to_params(), &ls.cur().params) } else { self.matches(ls) }
    }

    /// Does `ls` hold exactly this preset (names, locks and layer ids aside)?
    pub fn matches(&self, ls: &Layers) -> bool {
        let q = self.to_layers(&mut 0);
        q.list.len() == ls.list.len() && q.list.iter().zip(&ls.list).all(|(a, b)| {
            a.visible == b.visible && a.opacity == b.opacity && a.mask == b.mask && same_params(&a.params, &b.params)
        })
    }
}

/// Write the whole preset list; refuses to overwrite an existing file that does not parse.
pub fn write_presets(all: &[Preset]) -> Result<(), String> {
    let path = presets_path().ok_or_else(|| tr(Tx::NoHome).to_string())?;
    load_presets()?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(all).map_err(|e| e.to_string())?;
    atomic_write(&path, &json)
}

/// Add `p` under `name`, replacing a preset of the same name in place (unknown keys are kept).
pub fn upsert_preset(all: &mut Vec<Preset>, name: &str, ls: &Layers) {
    let mut np = Preset::from_layers(name, ls);
    match all.iter_mut().find(|u| u.name == name) {
        Some(old) => { np.extra = std::mem::take(&mut old.extra); *old = np; }
        None => all.push(np),
    }
}

/// `base` if free, otherwise `base copy`, `base copy 2`…
pub fn unique_name(all: &[Preset], base: &str) -> String {
    if !all.iter().any(|p| p.name == base) {
        return base.to_string();
    }
    copy_name(&|n| all.iter().any(|p| p.name == n), base)
}
