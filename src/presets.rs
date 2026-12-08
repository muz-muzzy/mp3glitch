use crate::*;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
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
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

pub fn d_codec() -> String { "mp3".into() }
pub fn is_zero(v: &usize) -> bool { *v == 0 }

pub fn presets_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".config/mp3glitch/presets.json"))
}

pub fn load_presets() -> Result<Vec<Preset>, String> {
    let Some(path) = presets_path() else { return Ok(vec![]) };
    let Ok(text) = fs::read_to_string(&path) else { return Ok(vec![]) };
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

impl Preset {
    pub fn from_params(name: &str, p: &Params) -> Preset {
        Preset {
            name: name.into(),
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
            extra: BTreeMap::new(),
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

/// Write the whole preset list; refuses to overwrite an existing file that does not parse.
pub fn write_presets(all: &[Preset]) -> Result<(), String> {
    let path = presets_path().ok_or("нет домашней папки")?;
    load_presets()?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(all).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Add `p` under `name`, replacing a preset of the same name in place (unknown keys are kept).
pub fn upsert_preset(all: &mut Vec<Preset>, name: &str, p: &Params) {
    let mut np = Preset::from_params(name, p);
    match all.iter_mut().find(|u| u.name == name) {
        Some(old) => { np.extra = std::mem::take(&mut old.extra); *old = np; }
        None => all.push(np),
    }
}

/// `base`, or `base (copy)`, `base (copy) (copy)`… until the name is free.
pub fn unique_name(all: &[Preset], base: &str) -> String {
    let mut n = base.to_string();
    while all.iter().any(|p| p.name == n) {
        n.push_str(" (copy)");
    }
    n
}
