use crate::*;

pub const BG: Color32 = Color32::from_rgb(14, 15, 18);
pub const PANEL: Color32 = Color32::from_rgb(21, 22, 27);
pub const PANEL_STROKE: Color32 = Color32::from_rgb(38, 41, 50);
pub const CARD: Color32 = Color32::from_rgb(27, 29, 36);
pub const CARD_STROKE: Color32 = Color32::from_rgb(44, 47, 58);
pub const HEAD: Color32 = Color32::from_rgb(135, 140, 155);
pub const ACCENT: Color32 = Color32::from_rgb(99, 102, 241);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(120, 124, 250);
pub const TEXT: Color32 = Color32::from_rgb(222, 225, 232);
pub const TEXT_DIM: Color32 = Color32::from_rgb(150, 155, 168);
pub const TRACK: Color32 = Color32::from_rgb(44, 47, 58);
pub const BTN: Color32 = Color32::from_rgb(36, 38, 48);
pub const BTN_HOVER: Color32 = Color32::from_rgb(46, 49, 62);

pub const BOLD_FAMILY: &str = "jbm-bold";

pub fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(BOLD_FAMILY.into())
}

pub fn bold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(bold_family())
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new().fill(PANEL).stroke(egui::Stroke::new(1.0, PANEL_STROKE)).inner_margin(egui::Margin::same(10))
}

pub fn apply_style(ctx: &egui::Context) {
    use egui::{CornerRadius, FontId, Stroke, TextStyle};
    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(9.0, 5.0);
    style.spacing.interact_size.y = 24.0;
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(16.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));

    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0, PANEL_STROKE);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = ACCENT_HOVER;
    let r6 = CornerRadius::same(6);
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, CARD, CARD_STROKE),
        (&mut v.widgets.inactive, BTN, CARD_STROKE),
        (&mut v.widgets.hovered, BTN_HOVER, ACCENT_HOVER),
        (&mut v.widgets.active, ACCENT, ACCENT_HOVER),
        (&mut v.widgets.open, BTN_HOVER, CARD_STROKE),
    ] {
        w.corner_radius = r6;
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    style.visuals = v;
    ctx.set_global_style(style);
}

/// JetBrains Mono (embedded) is the one UI face: Proportional, Monospace and the bold family all lead with it.
/// egui's built-in fonts stay behind it only as a fallback for glyphs JetBrains Mono lacks.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "jbm".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))),
    );
    fonts.font_data.insert(
        BOLD_FAMILY.into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"))),
    );
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().insert(0, "jbm".into());
    }
    let fallback = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let mut bold_chain = vec![BOLD_FAMILY.to_string()];
    bold_chain.extend(fallback);
    fonts.families.insert(bold_family(), bold_chain);
    ctx.set_fonts(fonts);
}
