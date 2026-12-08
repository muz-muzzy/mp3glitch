use crate::*;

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
        match self {
            Action::Randomize => "Randomize", Action::Undo => "Отменить (Undo)", Action::Redo => "Повторить (Redo)",
            Action::Copy => "Копировать в буфер", Action::Save => "Сохранить файл",
            Action::ShowOriginal => "Показать оригинал (удерживать)", Action::ResetZoom => "Сбросить зум",
            Action::ToggleLeft => "Левая панель (свернуть/развернуть)", Action::ToggleRight => "Правая панель (свернуть/развернуть)",
        }
    }
    pub fn default_shortcut(self) -> Shortcut {
        match self {
            Action::Randomize => Shortcut::new(Key::R, true, false, false),
            Action::Undo => Shortcut::new(Key::Z, true, false, false),
            Action::Redo => Shortcut::new(Key::Z, true, true, false),
            Action::Copy => Shortcut::new(Key::C, true, false, false),
            Action::Save => Shortcut::new(Key::S, true, false, false),
            Action::ShowOriginal => Shortcut::new(Key::Space, false, false, false),
            Action::ResetZoom => Shortcut::new(Key::Num0, true, true, false),
            Action::ToggleLeft => Shortcut::new(Key::OpenBracket, true, false, false),
            Action::ToggleRight => Shortcut::new(Key::CloseBracket, true, false, false),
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
    pub fn new(key: Key, cmd: bool, shift: bool, alt: bool) -> Self {
        Shortcut { key: key.name().to_string(), cmd, shift, alt, ctrl: false }
    }
    pub fn unbound() -> Self {
        Shortcut { key: String::new(), cmd: false, shift: false, alt: false, ctrl: false }
    }
    pub fn from_event(key: Key, m: egui::Modifiers) -> Self {
        Shortcut { key: key.name().to_string(), cmd: m.command || m.mac_cmd, shift: m.shift, alt: m.alt, ctrl: m.ctrl && !m.command }
    }
    pub fn key(&self) -> Option<Key> {
        Key::from_name(&self.key)
    }
    pub fn modifiers(&self) -> egui::Modifiers {
        egui::Modifiers { alt: self.alt, ctrl: self.ctrl, shift: self.shift, mac_cmd: self.cmd, command: self.cmd }
    }
    pub fn mod_count(&self) -> usize {
        [self.cmd, self.shift, self.alt, self.ctrl].iter().filter(|b| **b).count()
    }
    pub fn label(&self) -> String {
        let Some(k) = self.key() else { return "не задано".into() };
        let mut v = vec![];
        if self.ctrl { v.push("Ctrl".to_string()); }
        if self.alt { v.push("Alt".to_string()); }
        if self.shift { v.push("Shift".to_string()); }
        if self.cmd { v.push("Cmd".to_string()); }
        v.push(k.name().to_string());
        v.join("+")
    }
    /// Is this (hold-type) shortcut currently held down?
    pub fn is_held(&self, i: &egui::InputState) -> bool {
        let Some(k) = self.key() else { return false };
        let m = i.modifiers;
        i.key_down(k) && m.alt == self.alt && m.shift == self.shift && (m.command || m.mac_cmd) == self.cmd && m.ctrl == self.ctrl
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
        }
    }
}

impl Settings {
    pub fn load() -> (Settings, Option<String>) {
        let Some(path) = settings_path() else { return (Settings::default(), None) };
        let Ok(text) = fs::read_to_string(&path) else { return (Settings::default(), None) };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut s) => {
                s.jpeg_quality = s.jpeg_quality.clamp(70, 100);
                s.ui_scale = if s.ui_scale.is_finite() { s.ui_scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX) } else { 1.0 };
                if s.save_dir.trim().is_empty() { s.save_dir = default_save_dir().to_string_lossy().into_owned(); }
                (s, None)
            }
            Err(e) => {
                let _ = fs::rename(&path, path.with_extension("json.bak")); // keep the broken file instead of overwriting it
                (Settings::default(), Some(format!("settings.json не разобран ({e}); сохранён как settings.json.bak")))
            }
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let path = settings_path().ok_or("нет домашней папки")?;
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())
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

// ───────────────────────────── history (undo / redo) ─────────────────────────────

