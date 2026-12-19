use crate::*;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];
    pub fn label(self) -> &'static str {
        tr(match self { ThemeMode::Dark => Tx::ThemeDark, ThemeMode::Light => Tx::ThemeLight, ThemeMode::System => Tx::ThemeSystem })
    }
    /// Resolve to a concrete dark/light choice (`system` is what the OS reports).
    pub fn is_dark(self, system: bool) -> bool {
        match self {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Randomize,
    Undo,
    Redo,
    Copy,
    Save,
    ShowOriginal,
    ResetZoom,
    ToggleLeft,
    ToggleRight,
}

impl Action {
    pub const ALL: [Action; 9] = [
        Action::Randomize, Action::Undo, Action::Redo, Action::Copy, Action::Save, Action::ShowOriginal, Action::ResetZoom,
        Action::ToggleLeft, Action::ToggleRight,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Action::Randomize => "randomize", Action::Undo => "undo", Action::Redo => "redo", Action::Copy => "copy",
            Action::Save => "save", Action::ShowOriginal => "show_original", Action::ResetZoom => "reset_zoom",
            Action::ToggleLeft => "toggle_left", Action::ToggleRight => "toggle_right",
        }
    }
    pub fn label(self) -> &'static str {
        tr(match self {
            Action::Randomize => Tx::ActRandomize, Action::Undo => Tx::ActUndo, Action::Redo => Tx::ActRedo,
            Action::Copy => Tx::ActCopy, Action::Save => Tx::ActSave,
            Action::ShowOriginal => Tx::ActShowOriginal, Action::ResetZoom => Tx::ActResetZoom,
            Action::ToggleLeft => Tx::ActToggleLeft, Action::ToggleRight => Tx::ActToggleRight,
        })
    }
    pub fn default_shortcut(self) -> Shortcut {
        match self {
            Action::Randomize => Shortcut::new("R", true, false, false),
            Action::Undo => Shortcut::new("Z", true, false, false),
            Action::Redo => Shortcut::new("Z", true, true, false),
            Action::Copy => Shortcut::new("C", true, false, false),
            Action::Save => Shortcut::new("S", true, false, false),
            Action::ShowOriginal => Shortcut::new("Space", false, false, false),
            Action::ResetZoom => Shortcut::new("0", true, true, false),
            Action::ToggleLeft => Shortcut::new("OpenBracket", true, false, false),
            Action::ToggleRight => Shortcut::new("CloseBracket", true, false, false),
        }
    }
}

/// A key combination; an empty `key` means "unbound".
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Shortcut {
    pub key: String,
    #[serde(default)]
    pub cmd: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub ctrl: bool,
}

impl Shortcut {
    pub fn new(key: &str, cmd: bool, shift: bool, alt: bool) -> Self {
        Shortcut { key: key.to_owned(), cmd, shift, alt, ctrl: false }
    }
    pub fn unbound() -> Self {
        Shortcut { key: String::new(), cmd: false, shift: false, alt: false, ctrl: false }
    }
    pub fn label(&self) -> String {
        if self.key.is_empty() { return tr(Tx::Unbound).into() };
        let mut v = vec![];
        if self.ctrl { v.push("Ctrl".to_string()); }
        if self.alt { v.push("Alt".to_string()); }
        if self.shift { v.push("Shift".to_string()); }
        if self.cmd { v.push(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.to_string()); }
        v.push(self.key.clone());
        v.join("+")
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub shortcuts: BTreeMap<String, Shortcut>,
    pub save_dir: String,
    pub export_png: bool,
    pub jpeg_quality: u8,
    pub ui_scale: f32,
    pub lang: Lang,
    pub theme: ThemeMode,
    /// Side-panel widths (outer, including frame); dragged by the user.
    pub left_w: f32,
    pub right_w: f32,
    /// Wheel / two-finger scroll changes a slider only while Alt or Shift is held.
    pub scroll_needs_mod: bool,
    /// Right-panel scope: false = RGB histogram, true = waveform of the decoded signal.
    pub scope_wave: bool,
    pub rand: RandCfg,
    pub anim: AnimCfg,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ZoneShape {
    /// Every shape below, picked at random per zone (`lasso` is the old name of this mode).
    #[default]
    #[serde(alias = "lasso")]
    Mixed,
    Rect,
    Blob,
    Crack,
    Dust,
    Bars,
    Shards,
}

impl ZoneShape {
    pub const ALL: [ZoneShape; 7] = [
        ZoneShape::Mixed, ZoneShape::Rect, ZoneShape::Blob, ZoneShape::Crack, ZoneShape::Dust, ZoneShape::Bars, ZoneShape::Shards,
    ];
    pub fn label(self) -> &'static str {
        tr(match self {
            ZoneShape::Mixed => Tx::ShapeMixed,
            ZoneShape::Rect => Tx::ShapeRect,
            ZoneShape::Blob => Tx::ShapeBlob,
            ZoneShape::Crack => Tx::ShapeCrack,
            ZoneShape::Dust => Tx::ShapeDust,
            ZoneShape::Bars => Tx::ShapeBars,
            ZoneShape::Shards => Tx::ShapeShards,
        })
    }
}

/// Ranges used by the `Custom` Randomize mode.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct RandCustom {
    pub bitrate: (u32, u32),
    /// Input Rate range in Hz.
    pub rate: (u32, u32),
    pub shift_chance: u32,
    pub shift_max: u32,
    pub rgb_chance: u32,
    pub rgb_max: u32,
    pub crush_max: u32,
    /// Chance (%) that each SoX effect is switched on.
    pub fx_chance: u32,
}

impl Default for RandCustom {
    fn default() -> Self {
        RandCustom { bitrate: (12, 56), rate: (6000, 48000), shift_chance: 70, shift_max: 9000, rgb_chance: 40, rgb_max: 25, crush_max: 2, fx_chance: 30 }
    }
}

/// Randomize settings (gear next to the button).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct RandCfg {
    pub zones: bool,
    /// Number of zone layers, 1..=MAX_LAYERS.
    pub zone_count: u32,
    pub shape: ZoneShape,
    /// Zone area as % of the canvas.
    pub size_min: u32,
    pub size_max: u32,
    pub custom: RandCustom,
}

impl Default for RandCfg {
    fn default() -> Self {
        RandCfg { zones: false, zone_count: 3, shape: ZoneShape::Mixed, size_min: 5, size_max: 35, custom: RandCustom::default() }
    }
}

impl RandCfg {
    pub fn sanitize(&mut self) {
        self.zone_count = self.zone_count.clamp(1, MAX_LAYERS as u32);
        self.size_min = self.size_min.clamp(1, 90);
        self.size_max = self.size_max.clamp(self.size_min + 1, 95);
        let c = &mut self.custom;
        c.bitrate = (c.bitrate.0.clamp(6, 128), c.bitrate.1.clamp(6, 128));
        if c.bitrate.0 > c.bitrate.1 { c.bitrate.0 = c.bitrate.1; }
        c.rate = (c.rate.0.clamp(6000, 48000), c.rate.1.clamp(6000, 48000));
        if c.rate.0 > c.rate.1 { c.rate.0 = c.rate.1; }
        c.shift_chance = c.shift_chance.min(100);
        c.rgb_chance = c.rgb_chance.min(100);
        c.fx_chance = c.fx_chance.min(100);
        c.crush_max = c.crush_max.min(4);
        c.shift_max = c.shift_max.min(100_000);
        c.rgb_max = c.rgb_max.min(100_000);
    }
}

pub fn default_save_dir() -> PathBuf {
    dirs::picture_dir().or_else(|| dirs::home_dir().map(|h| h.join("Pictures"))).unwrap_or_else(|| PathBuf::from(".")).join("glitched")
}

pub fn settings_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".config/mp3glitch/settings.json"))
}

pub fn expand_tilde(s: &str) -> PathBuf {
    let s = s.trim();
    match (s.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(h)) => h.join(rest),
        (None, Some(h)) if s == "~" => h,
        _ => PathBuf::from(s),
    }
}

pub fn pretty_path(p: &Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(&h).ok().map(|r| r.to_path_buf())) {
        Some(r) => format!("~/{}", r.display()),
        None => p.display().to_string(),
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shortcuts: BTreeMap::new(),
            save_dir: default_save_dir().to_string_lossy().into_owned(),
            export_png: false,
            jpeg_quality: 95,
            ui_scale: 1.0,
            lang: Lang::Ru,
            theme: ThemeMode::Dark,
            left_w: LEFT_W,
            right_w: RIGHT_W,
            scroll_needs_mod: true,
            scope_wave: false,
            rand: RandCfg::default(),
            anim: AnimCfg::default(),
        }
    }
}

impl Settings {
    pub fn load() -> (Settings, Option<String>) {
        let Some(path) = settings_path() else { return (Settings::default(), None) };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => return (Settings::default(),None),
            Err(e) => return (Settings::default(),Some(format!("{}: {e}",path.display()))),
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut s) => {
                s.jpeg_quality = s.jpeg_quality.clamp(70, 100);
                s.ui_scale = if s.ui_scale.is_finite() { s.ui_scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX) } else { 1.0 };
                s.left_w = if s.left_w.is_finite() { s.left_w.clamp(LEFT_MIN, LEFT_MAX) } else { LEFT_W };
                s.right_w = if s.right_w.is_finite() { s.right_w.clamp(RIGHT_MIN, RIGHT_MAX) } else { RIGHT_W };
                s.rand.sanitize();
                s.anim.sanitize();
                if s.save_dir.trim().is_empty() { s.save_dir = default_save_dir().to_string_lossy().into_owned(); }
                (s, None)
            }
            Err(e) => {
                let _ = fs::rename(&path, path.with_extension("json.bak")); // keep the broken file instead of overwriting it
                (Settings::default(), Some(trf(Tx::SettingsParseErr, &[&e])))
            }
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let path = settings_path().ok_or_else(|| tr(Tx::NoHome).to_string())?;
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        match fs::read_to_string(&path) {
            Ok(old) => { serde_json::from_str::<Self>(&old).map_err(|e| e.to_string())?; },
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(&path, &json)
    }
    pub fn shortcut(&self, a: Action) -> Shortcut {
        self.shortcuts.get(a.id()).cloned().unwrap_or_else(|| a.default_shortcut())
    }
    /// Bind `sc` to `a`; any other action using the same combination becomes unbound.
    pub fn bind(&mut self, a: Action, sc: Shortcut) {
        for o in Action::ALL {
            if o != a && self.shortcut(o) == sc {
                self.shortcuts.insert(o.id().into(), Shortcut::unbound());
            }
        }
        self.shortcuts.insert(a.id().into(), sc);
    }
    pub fn save_path(&self) -> PathBuf {
        expand_tilde(&self.save_dir)
    }
}
