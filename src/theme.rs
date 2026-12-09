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
    pub fn is_dark(self, system: Option<egui::Theme>) -> bool {
        match self {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system != Some(egui::Theme::Light),
        }
    }
}

/// Colour palette; `pal()` returns the active one.
pub struct Pal {
    pub dark: bool,
    /// Canvas background.
    pub bg: Color32,
    pub panel: Color32,
    pub panel_stroke: Color32,
    pub card: Color32,
    pub card_stroke: Color32,
    pub head: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub track: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    /// Idle lock / panel-toggle icons.
    pub icon_off: Color32,
    pub error: Color32,
    pub banner: Color32,
}

const DARK: Pal = Pal {
    dark: true,
    bg: Color32::from_rgb(14, 15, 18),
    panel: Color32::from_rgb(21, 22, 27),
    panel_stroke: Color32::from_rgb(38, 41, 50),
    card: Color32::from_rgb(27, 29, 36),
    card_stroke: Color32::from_rgb(44, 47, 58),
    head: Color32::from_rgb(150, 155, 172),
    accent: Color32::from_rgb(99, 102, 241),
    accent_hover: Color32::from_rgb(120, 124, 250),
    text: Color32::from_rgb(222, 225, 232),
    text_dim: Color32::from_rgb(160, 165, 180),
    track: Color32::from_rgb(44, 47, 58),
    btn: Color32::from_rgb(36, 38, 48),
    btn_hover: Color32::from_rgb(46, 49, 62),
    icon_off: Color32::from_rgb(104, 109, 126),
    error: Color32::from_rgb(240, 120, 120),
    banner: Color32::from_rgb(92, 40, 40),
};

const LIGHT: Pal = Pal {
    dark: false,
    bg: Color32::from_rgb(203, 207, 217),
    panel: Color32::from_rgb(244, 245, 249),
    panel_stroke: Color32::from_rgb(205, 209, 220),
    card: Color32::from_rgb(255, 255, 255),
    card_stroke: Color32::from_rgb(208, 212, 223),
    head: Color32::from_rgb(74, 80, 100),
    accent: Color32::from_rgb(79, 70, 229),
    accent_hover: Color32::from_rgb(99, 91, 245),
    text: Color32::from_rgb(26, 29, 38),
    text_dim: Color32::from_rgb(80, 86, 104),
    track: Color32::from_rgb(210, 214, 226),
    btn: Color32::from_rgb(234, 236, 243),
    btn_hover: Color32::from_rgb(222, 225, 236),
    icon_off: Color32::from_rgb(120, 126, 144),
    error: Color32::from_rgb(190, 40, 48),
    banner: Color32::from_rgb(178, 52, 52),
};

static IS_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn pal() -> &'static Pal {
    if IS_DARK.load(Ordering::Relaxed) { &DARK } else { &LIGHT }
}

pub const BOLD_FAMILY: &str = "ui-bold";

pub fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(BOLD_FAMILY.into())
}

pub fn bold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(bold_family())
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new().fill(pal().panel).stroke(egui::Stroke::new(1.0, pal().panel_stroke)).inner_margin(egui::Margin::same(10))
}

/// Activate the dark or light palette and rebuild the egui style from it.
pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    IS_DARK.store(dark, Ordering::Relaxed);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    apply_style(ctx);
}

fn apply_style(ctx: &egui::Context) {
    let p = pal();
    use egui::{CornerRadius, FontId, Stroke, TextStyle};
    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(9.0, 5.0);
    style.spacing.interact_size.y = 24.0;
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(16.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
    style.drag_value_text_style = TextStyle::Monospace;

    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.panel_stroke);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = if p.dark { p.bg } else { p.card };
    v.faint_bg_color = p.card;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = p.accent_hover;
    let r6 = CornerRadius::same(6);
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, p.card, p.card_stroke),
        (&mut v.widgets.inactive, p.btn, p.card_stroke),
        (&mut v.widgets.hovered, p.btn_hover, p.accent_hover),
        (&mut v.widgets.active, p.accent, p.accent_hover),
        (&mut v.widgets.open, p.btn_hover, p.card_stroke),
    ] {
        w.corner_radius = r6;
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, if p.dark { Color32::WHITE } else { p.text });
    v.override_text_color = None;
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    style.visuals = v;
    ctx.set_global_style(style);
}

fn first_font(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|p| fs::read(p).ok())
}

/// Proportional UI text uses a clean system sans (Arial / Segoe UI / DejaVu / Noto) when one is found, otherwise
/// egui's built-in sans. JetBrains Mono (embedded) is the Monospace family: numbers, timings, technical codes.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "jbm".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "jbm-bold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"))),
    );
    let regular = first_font(&[
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    ]);
    let bold_data = first_font(&[
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
    ]);
    let base_prop = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = base_prop.clone();
    if let Some(d) = regular {
        fonts.font_data.insert("sys-sans".into(), Arc::new(egui::FontData::from_owned(d)));
        prop.insert(0, "sys-sans".into());
    }
    let mut bold_chain = vec![];
    match bold_data {
        Some(d) => {
            fonts.font_data.insert("sys-sans-bold".into(), Arc::new(egui::FontData::from_owned(d)));
            bold_chain.push("sys-sans-bold".to_string());
        }
        None => bold_chain.push("jbm-bold".to_string()),
    }
    bold_chain.extend(prop.clone());
    fonts.families.insert(egui::FontFamily::Proportional, prop.clone());
    let mut mono = vec!["jbm".to_string()];
    mono.extend(prop);
    fonts.families.insert(egui::FontFamily::Monospace, mono);
    fonts.families.insert(bold_family(), bold_chain);
    ctx.set_fonts(fonts);
}
