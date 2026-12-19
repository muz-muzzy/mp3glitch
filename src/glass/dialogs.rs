//! Glass dialogs: settings (shortcuts, export, interface), randomize settings and GIF/MP4 export.
//! Keyboard capture itself is handled by the parent before this runs.

use super::controls::{card_section, opts, param_slider, switch_row};
use super::*;

use rust_glass::input::Key;
use rust_glass::text::{TextStyle, Weight};
use rust_glass::{vec2, Color, Context, Rect, Ui};

fn modal_title(ui: &mut Ui, title: &str) -> bool {
    let tc = ui.surface.text_color();
    let h = ui.ctx.theme.control_height.max(34.0);
    let st = TextStyle::new(18.0).weight(Weight::Bold);
    let l = ui.layout_text(title, &st);
    let w = ui.available_width();
    let row = ui.allocate(vec2(w, h));
    {
        let mut p = ui.painter();
        p.text(vec2(row.left(), row.center().y - l.size.y * 0.5), &l, tc);
    }
    let br = Rect {
        min: vec2(row.right() - 78.0, row.top()),
        max: row.max,
    };
    ui.row_in_rect("modal_done", br, |ui| {
        ui.add(Button::new(tr(Tx::Done)).width(78.0)).clicked()
    })
}

/// One clipped line of text; keeps the modal footers at a predictable height on small windows.
fn line_at(ui: &mut Ui, text: &str, style: TextStyle, color: Color) {
    let l = ui.layout_text(text, &style);
    let w = ui.available_width();
    let h = l.size.y;
    let r = ui.allocate(vec2(w, h));
    let mut p = ui.painter();
    p.clip = p.clip.intersect(r);
    p.text(r.min, &l, color);
}

fn line_caption(ui: &mut Ui, text: &str) {
    let surf = ui.surface;
    let st = TextStyle::new(ui.ctx.theme.caption_size);
    line_at(ui, text, st, surf.secondary_color());
}

fn line_strong(ui: &mut Ui, text: &str) {
    let surf = ui.surface;
    let st = TextStyle::new(ui.ctx.theme.body_size).weight(Weight::Semibold);
    line_at(ui, text, st, surf.text_color());
}

impl Editor {
    pub(super) fn dialogs(&mut self, ctx: &mut Context) {
        self.settings_dialog(ctx);
        self.rand_dialog(ctx);
        self.anim_dialog(ctx);
    }

    fn settings_dialog(&mut self, ctx: &mut Context) {
        let was_open = self.settings_open;
        let mut open = was_open;
        let mut close = false;
        let mut changed = false;
        // While capturing a shortcut, Esc belongs to the capture (the parent consumes it first);
        // make sure it never closes the dialog in the same frame either.
        if was_open && self.capturing.is_some() {
            ctx.input.take_key(Key::Escape);
        }
        let head = ctx.theme.control_height.max(34.0);
        let max_h = (ctx.screen.height() - head - 88.0).max(24.0).min(520.0);
        let width = (ctx.screen.width() - 24.0).min(580.0);
        modal(ctx, Id::new("settings_modal"), &mut open, width, |ui| {
            ui.spacing = 4.0;
            if modal_title(ui, tr(Tx::SettingsTitle)) {
                close = true;
            }
            ui.space(4.0);
            ScrollArea::new().id("settings_scroll").height(max_h).show(ui, |ui| {
                card_section(ui, tr(Tx::CardShortcuts), |ui| {
                    ui.caption(tr(Tx::ShortcutsHelp));
                    let narrow = ui.available_width() < 430.0;
                    for a in Action::ALL {
                        let cap = self.capturing == Some(a);
                        let txt = if cap {
                            tr(Tx::PressCombo).to_string()
                        } else {
                            self.settings.shortcut(a).label()
                        };
                        if narrow {
                            ui.label(a.label());
                            ui.horizontal(|ui| {
                                let reset_w = 68.0;
                                let bw = (ui.available_width() - reset_w - ui.spacing).max(80.0);
                                if ui.add(Button::new(&txt).width(bw).selected(cap)).clicked() {
                                    self.capturing = if cap { None } else { Some(a) };
                                }
                                let reset = ui.add(Button::new(tr(Tx::Reset)).small().width(reset_w));
                                let reset = reset.on_hover_text(ui, tr(Tx::ResetDefault));
                                if reset.clicked() {
                                    self.settings.bind(a, a.default_shortcut());
                                    self.capturing = None;
                                    changed = true;
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                ui.vertical(230.0, |ui| {
                                    ui.label(a.label());
                                });
                                if ui.add(Button::new(&txt).min_width(150.0).selected(cap)).clicked() {
                                    self.capturing = if cap { None } else { Some(a) };
                                }
                                let reset = ui.add(Button::new(tr(Tx::Reset)).small());
                                let reset = reset.on_hover_text(ui, tr(Tx::ResetDefault));
                                if reset.clicked() {
                                    self.settings.bind(a, a.default_shortcut());
                                    self.capturing = None;
                                    changed = true;
                                }
                            });
                        }
                    }
                    if ui.button(tr(Tx::ResetAllShortcuts)).clicked() {
                        self.settings.shortcuts.clear();
                        self.capturing = None;
                        changed = true;
                    }
                });
                ui.space(8.0);
                card_section(ui, tr(Tx::CardExport), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Folder));
                        if ui.add(Button::new(tr(Tx::Choose)).small()).clicked() {
                            let start = self.settings.save_path();
                            if let Some(d) = rfd::FileDialog::new().set_directory(start).pick_folder() {
                                self.settings.save_dir = d.to_string_lossy().into_owned();
                                changed = true;
                            }
                        }
                        let w = (ui.available_width() - ui.spacing).max(60.0);
                        let te = ui.add(TextEdit::new(&mut self.settings.save_dir).width(w));
                        changed |= te.changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Format));
                        let mut fi = if self.settings.export_png { 1 } else { 0 };
                        if ui.add(Segmented::new(&mut fi, &["JPG", "PNG"]).width(130.0)).changed() {
                            self.settings.export_png = fi == 1;
                            changed = true;
                        }
                    });
                    let png = self.settings.export_png;
                    changed |= ui.add_enabled(!png, |ui| {
                        param_slider(
                            ui,
                            None,
                            tr(Tx::JpegQuality),
                            &mut self.settings.jpeg_quality,
                            70..=100,
                            "",
                            opts(95.0, 1.0),
                        )
                    });
                    if ui.add(Button::new(tr(Tx::DefaultFolder)).small()).clicked() {
                        self.settings.save_dir = default_save_dir().to_string_lossy().into_owned();
                        changed = true;
                    }
                });
                ui.space(8.0);
                card_section(ui, tr(Tx::CardInterface), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Language));
                        let labels = [tr(Tx::LangRu), tr(Tx::LangEn)];
                        let mut li = if self.settings.lang == Lang::Ru { 0 } else { 1 };
                        let w = (ui.available_width() - ui.spacing).min(190.0).max(100.0);
                        if ui.add(Segmented::new(&mut li, &labels).width(w)).changed() {
                            let nl = if li == 0 { Lang::Ru } else { Lang::En };
                            if nl != self.settings.lang {
                                self.settings.lang = nl;
                                set_lang(nl);
                                changed = true;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::ThemeLabel));
                        let labels = [
                            ThemeMode::Dark.label(),
                            ThemeMode::Light.label(),
                            ThemeMode::System.label(),
                        ];
                        let mut ti = ThemeMode::ALL
                            .iter()
                            .position(|m| *m == self.settings.theme)
                            .unwrap_or(0);
                        let w = (ui.available_width() - ui.spacing).min(300.0).max(140.0);
                        if ui.add(Segmented::new(&mut ti, &labels).width(w)).changed() {
                            self.settings.theme = ThemeMode::ALL[ti];
                            changed = true;
                        }
                    });
                    if switch_row(
                        ui,
                        &mut self.settings.scroll_needs_mod,
                        tr(Tx::ScrollNeedsMod),
                        tr(Tx::ScrollNeedsModTip),
                    ) {
                        changed = true;
                    }
                    let mut pct = (self.settings.ui_scale * 100.0).round() as u32;
                    let (lo, hi) = ((UI_SCALE_MIN * 100.0) as u32, (UI_SCALE_MAX * 100.0) as u32);
                    if param_slider(ui, None, "UI Scale", &mut pct, lo..=hi, "%", opts(100.0, 5.0)) {
                        self.settings.ui_scale = pct as f32 / 100.0;
                        changed = true;
                    }
                    if ui.available_width() < 430.0 {
                        ui.horizontal(|ui| {
                            if ui.add(Button::new("100%").small()).clicked() {
                                self.settings.ui_scale = 1.0;
                                changed = true;
                            }
                        });
                        ui.caption(tr(Tx::UiScaleHelp));
                    } else {
                        ui.horizontal(|ui| {
                            if ui.add(Button::new("100%").small()).clicked() {
                                self.settings.ui_scale = 1.0;
                                changed = true;
                            }
                            ui.caption(tr(Tx::UiScaleHelp));
                        });
                    }
                });
            });
        });
        if changed {
            self.settings_dirty = true;
        }
        if was_open && (!open || close) {
            self.settings_open = false;
            self.capturing = None;
            self.settings_dirty = true;
            ctx.set_focus(None);
        } else {
            self.settings_open = open;
        }
    }

    fn rand_dialog(&mut self, ctx: &mut Context) {
        let was_open = self.rand_open;
        let mut open = was_open;
        let mut close = false;
        let mut changed = false;
        let custom_mode = self.rand_mode == RandMode::Custom;
        let head = ctx.theme.control_height.max(34.0);
        let max_h = (ctx.screen.height() - head - 88.0).max(24.0).min(520.0);
        let width = (ctx.screen.width() - 24.0).min(470.0);
        let d = RandCfg::default();
        modal(ctx, Id::new("rand_modal"), &mut open, width, |ui| {
            ui.spacing = 4.0;
            if modal_title(ui, tr(Tx::RandSettingsTitle)) {
                close = true;
            }
            ui.space(4.0);
            ScrollArea::new().id("rand_scroll").height(max_h).show(ui, |ui| {
                let c = &mut self.settings.rand;
                card_section(ui, tr(Tx::RandZones), |ui| {
                    if switch_row(ui, &mut c.zones, tr(Tx::RandZonesOn), tr(Tx::RandZonesTip)) {
                        changed = true;
                    }
                    let zones = c.zones;
                    changed |= ui.add_enabled(zones, |ui| {
                        let mut zc = false;
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandZoneCount),
                            &mut c.zone_count,
                            1..=MAX_LAYERS as u32,
                            "",
                            opts(d.zone_count as f64, 1.0),
                        ) {
                            zc = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label(tr(Tx::RandZoneShape));
                            let shapes = ZoneShape::ALL;
                            let mut si = shapes.iter().position(|s| *s == c.shape).unwrap_or(0);
                            let labels: Vec<&str> = shapes.iter().map(|s| s.label()).collect();
                            let cw = (ui.available_width() - ui.spacing).min(200.0).max(110.0);
                            if ComboBox::new(&mut si, &labels).width(cw).show(ui) {
                                c.shape = shapes[si];
                                zc = true;
                            }
                        });
                        let hi = c.size_max;
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandSizeMin),
                            &mut c.size_min,
                            1..=90,
                            "%",
                            opts(d.size_min as f64, 1.0),
                        ) {
                            c.size_max = hi.max(c.size_min + 1);
                            zc = true;
                        }
                        let lo = c.size_min;
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandSizeMax),
                            &mut c.size_max,
                            2..=95,
                            "%",
                            opts(d.size_max as f64, 1.0),
                        ) {
                            c.size_min = lo.min(c.size_max.saturating_sub(1)).max(1);
                            zc = true;
                        }
                        ui.caption(tr(Tx::RandSizeHint));
                        zc
                    });
                });
                ui.space(8.0);
                card_section(ui, tr(Tx::ModeCustom), |ui| {
                    if !custom_mode {
                        ui.caption(tr(Tx::RandCustomOff));
                    }
                    let cu_changed = ui.add_enabled(custom_mode, |ui| {
                        let cu = &mut c.custom;
                        let dc = d.custom;
                        let mut zc = false;
                        let b1 = cu.bitrate.1;
                        if param_slider(
                            ui,
                            None,
                            "Bitrate min",
                            &mut cu.bitrate.0,
                            6..=128,
                            "k",
                            opts(dc.bitrate.0 as f64, 1.0),
                        ) {
                            cu.bitrate.1 = b1.max(cu.bitrate.0);
                            zc = true;
                        }
                        let b0 = cu.bitrate.0;
                        if param_slider(
                            ui,
                            None,
                            "Bitrate max",
                            &mut cu.bitrate.1,
                            6..=128,
                            "k",
                            opts(dc.bitrate.1 as f64, 1.0),
                        ) {
                            cu.bitrate.0 = b0.min(cu.bitrate.1);
                            zc = true;
                        }
                        let r1 = cu.rate.1;
                        if param_slider(
                            ui,
                            None,
                            "Rate min",
                            &mut cu.rate.0,
                            6000..=48000,
                            " Hz",
                            opts(dc.rate.0 as f64, 100.0),
                        ) {
                            cu.rate.1 = r1.max(cu.rate.0);
                            zc = true;
                        }
                        let r0 = cu.rate.0;
                        if param_slider(
                            ui,
                            None,
                            "Rate max",
                            &mut cu.rate.1,
                            6000..=48000,
                            " Hz",
                            opts(dc.rate.1 as f64, 100.0),
                        ) {
                            cu.rate.0 = r0.min(cu.rate.1);
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandShiftChance),
                            &mut cu.shift_chance,
                            0..=100,
                            "%",
                            opts(dc.shift_chance as f64, 1.0),
                        ) {
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            "Shift max",
                            &mut cu.shift_max,
                            0..=30000,
                            "",
                            opts(dc.shift_max as f64, 50.0),
                        ) {
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandRgbChance),
                            &mut cu.rgb_chance,
                            0..=100,
                            "%",
                            opts(dc.rgb_chance as f64, 1.0),
                        ) {
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            "RGB shift max",
                            &mut cu.rgb_max,
                            0..=6000,
                            "",
                            opts(dc.rgb_max as f64, 5.0),
                        ) {
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            "Crush max",
                            &mut cu.crush_max,
                            0..=4,
                            "",
                            opts(dc.crush_max as f64, 1.0),
                        ) {
                            zc = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::RandFxChance),
                            &mut cu.fx_chance,
                            0..=100,
                            "%",
                            opts(dc.fx_chance as f64, 1.0),
                        ) {
                            zc = true;
                        }
                        zc
                    });
                    changed |= cu_changed;
                    let reset = ui.add(Button::new(tr(Tx::Reset)).small());
                    let reset = reset.on_hover_text(ui, tr(Tx::ResetDefault));
                    if reset.clicked() {
                        c.custom = d.custom;
                        c.zones = d.zones;
                        c.zone_count = d.zone_count;
                        c.shape = d.shape;
                        c.size_min = d.size_min;
                        c.size_max = d.size_max;
                        changed = true;
                    }
                });
            });
        });
        if changed {
            self.settings_dirty = true;
        }
        if was_open && (!open || close) {
            self.rand_open = false;
            self.settings.rand.sanitize();
            self.settings_dirty = true;
            ctx.set_focus(None);
        } else {
            self.rand_open = open;
        }
    }

    fn anim_dialog(&mut self, ctx: &mut Context) {
        let was_open = self.anim_open;
        let mut open = was_open;
        let mut close = false;
        let mut start = false;
        let mut cancel = false;
        let mut changed = false;
        // Keep header + scroll + pinned footer inside the window even at 450×280 logical points.
        let head = ctx.theme.control_height.max(34.0);
        let cap = ctx.theme.caption_size * 1.3;
        let body_line = ctx.theme.body_size * 1.3;
        let btn = ctx.theme.control_height * 0.8;
        let footer_h = if self.anim.is_some() {
            8.0 + 4.0 + cap + 4.0 + btn
        } else if self.anim_done.is_some() {
            body_line + 4.0 + cap + 4.0 + btn + 4.0 + btn + 4.0 + cap
        } else {
            btn + 4.0 + cap
        };
        let max_h = (ctx.screen.height() - head - 103.0 - footer_h).max(12.0).min(500.0);
        let width = (ctx.screen.width() - 24.0).min(470.0);
        let dims = self.src.as_ref().map(|s| (s.full.w, s.full.h));
        modal(ctx, Id::new("anim_modal"), &mut open, width, |ui| {
            ui.spacing = 4.0;
            if modal_title(ui, tr(Tx::AnimTitle)) {
                close = true;
            }
            ui.space(4.0);
            let running = self.anim.is_some();
            ScrollArea::new().id("anim_scroll").height(max_h).show(ui, |ui| {
                let d = AnimCfg::default();
                let body_changed = ui.add_enabled(!running, |ui| {
                    let mut c = false;
                    let a = &mut self.settings.anim;
                    card_section(ui, tr(Tx::AnimFormat), |ui| {
                        let mut fi = if a.format == AnimFormat::Mp4 { 1 } else { 0 };
                        let w = ui.available_width();
                        if ui
                            .add(Segmented::new(&mut fi, &["GIF", "MP4 (H.264)"]).width(w))
                            .changed()
                        {
                            a.format = if fi == 0 { AnimFormat::Gif } else { AnimFormat::Mp4 };
                            c = true;
                        }
                        ui.caption(tr(if a.format == AnimFormat::Gif {
                            Tx::AnimGifHint
                        } else {
                            Tx::AnimMp4Hint
                        }));
                    });
                    ui.space(8.0);
                    card_section(ui, tr(Tx::AnimResolution), |ui| {
                        let labels: Vec<String> = RES_PRESETS
                            .iter()
                            .map(|r| {
                                if *r == 0 {
                                    format!("{} (100%)", tr(Tx::ResOriginal))
                                } else {
                                    format!("{r} px")
                                }
                            })
                            .collect();
                        let avail = ui.available_width();
                        let cols = if avail < 360.0 { 2 } else { RES_PRESETS.len() };
                        let gap = ui.spacing;
                        let cell_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(64.0);
                        let mut i = 0;
                        while i < RES_PRESETS.len() {
                            ui.horizontal(|ui| {
                                for k in i..(i + cols).min(RES_PRESETS.len()) {
                                    let r = RES_PRESETS[k];
                                    let sel = a.max_side == r;
                                    if ui
                                        .add(Button::new(&labels[k]).selected(sel).small().width(cell_w))
                                        .clicked()
                                    {
                                        a.max_side = r;
                                        c = true;
                                    }
                                }
                            });
                            i += cols;
                        }
                        if let Some((iw, ih)) = dims {
                            let (ow, oh) = a.out_size(iw, ih);
                            ui.caption(&format!("{ow} × {oh} px"));
                        }
                    });
                    ui.space(8.0);
                    card_section(ui, tr(Tx::AnimSpeed), |ui| {
                        let labels = [tr(Tx::AnimFast), tr(Tx::AnimFull)];
                        let mut fi = if a.full { 1 } else { 0 };
                        let w = ui.available_width();
                        let r = ui.add(Segmented::new(&mut fi, &labels).width(w));
                        if r.changed() {
                            a.full = fi == 1;
                            c = true;
                        }
                        let tip = tr(if a.full { Tx::AnimFullTip } else { Tx::AnimFastTip });
                        let _ = r.on_hover_text(ui, tip);
                        ui.caption(tip);
                    });
                    ui.space(8.0);
                    card_section(ui, tr(Tx::AnimMotionCard), |ui| {
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::AnimFrames),
                            &mut a.frames,
                            16..=60,
                            "",
                            opts(d.frames as f64, 1.0),
                        ) {
                            c = true;
                        }
                        if param_slider(ui, None, "FPS", &mut a.fps, 10..=30, "", opts(d.fps as f64, 1.0)) {
                            c = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::AnimAmp),
                            &mut a.amp,
                            0..=100,
                            "%",
                            opts(d.amp as f64, 1.0),
                        ) {
                            c = true;
                        }
                        if param_slider(
                            ui,
                            None,
                            tr(Tx::AnimMaskPct),
                            &mut a.mask_pct,
                            0..=100,
                            "%",
                            opts(d.mask_pct as f64, 1.0),
                        ) {
                            c = true;
                        }
                        ui.caption(tr(Tx::AnimMaskHint));
                        ui.label(tr(Tx::AnimMaskMode));
                        let labels = [tr(Tx::MaskModeWarp), tr(Tx::MaskModeMorph), tr(Tx::MaskModeShift)];
                        let mut mi = match a.mask_mode {
                            MaskEvolutionMode::Warp => 0,
                            MaskEvolutionMode::Morph => 1,
                            MaskEvolutionMode::Shift => 2,
                        };
                        let w = ui.available_width();
                        let r = ui.add(Segmented::new(&mut mi, &labels).width(w).scale(0.85));
                        if r.changed() {
                            a.mask_mode = match mi {
                                0 => MaskEvolutionMode::Warp,
                                1 => MaskEvolutionMode::Morph,
                                _ => MaskEvolutionMode::Shift,
                            };
                            c = true;
                        }
                        let tip = tr(match a.mask_mode {
                            MaskEvolutionMode::Warp => Tx::MaskModeWarpTip,
                            MaskEvolutionMode::Morph => Tx::MaskModeMorphTip,
                            MaskEvolutionMode::Shift => Tx::MaskModeShiftTip,
                        });
                        let _ = r.on_hover_text(ui, tip);
                        ui.caption(tip);
                        ui.label(tr(Tx::AnimMotion));
                        let labels = [tr(Tx::MotionSmooth), tr(Tx::MotionGlitch)];
                        let mut q = if a.motion == Motion::Glitch { 1 } else { 0 };
                        let w = ui.available_width();
                        let r = ui.add(Segmented::new(&mut q, &labels).width(w).scale(0.85));
                        if r.changed() {
                            a.motion = if q == 0 { Motion::Smooth } else { Motion::Glitch };
                            c = true;
                        }
                    });
                    ui.space(8.0);
                    if switch_row(ui, &mut a.open_when_done, tr(Tx::AnimOpenWhenDone), "") {
                        c = true;
                    }
                    c
                });
                changed |= body_changed;
                ui.space(6.0);
                ui.caption(tr(Tx::AnimLocksHint));
            });
            // Pinned footer: progress / render button / result.
            ui.space(4.0);
            ui.separator();
            ui.space(2.0);
            if let Some(j) = &self.anim {
                let done = j.progress.load(std::sync::atomic::Ordering::Relaxed).min(j.total);
                let frac = done as f32 / j.total.max(1) as f32;
                let el = j.started.elapsed().as_secs_f32();
                let eta = if done > 0 {
                    el / done as f32 * (j.total - done) as f32
                } else {
                    0.0
                };
                let eta_s = format!("{eta:.0}");
                let txt = trf(Tx::AnimProgress, &[&done, &j.total, &eta_s]);
                ui.add(ProgressBar::new(frac).height(8.0));
                line_caption(ui, &txt);
                if ui.add(Button::new(tr(Tx::AnimCancel)).small()).clicked() {
                    cancel = true;
                }
            } else {
                if let Some((p, frames, secs)) = self.anim_done.clone() {
                    let secs_s = format!("{secs:.0}");
                    let info = trf(Tx::AnimDoneInfo, &[&frames, &secs_s]);
                    line_strong(ui, &info);
                    let pp = pretty_path(&p);
                    line_caption(ui, &pp);
                    ui.horizontal(|ui| {
                        if ui.add(Button::new(tr(Tx::AnimOpen)).small()).clicked() {
                            open_external(&p, false);
                        }
                        if ui.add(Button::new(tr(Tx::AnimReveal)).small()).clicked() {
                            open_external(&p, true);
                        }
                    });
                }
                let has_src = self.src.is_some();
                if ui
                    .add_enabled(has_src, |ui| {
                        ui.add(Button::new(tr(Tx::AnimRender)).prominent().small())
                    })
                    .clicked()
                {
                    start = true;
                }
                let dir = pretty_path(&self.settings.save_path());
                line_caption(ui, &dir);
            }
        });
        if changed {
            self.settings_dirty = true;
        }
        if cancel {
            if let Some(j) = &self.anim {
                j.cancel();
            }
        }
        if start {
            self.settings.anim.sanitize();
            self.start_anim();
            self.settings_dirty = true;
        }
        if was_open && (!open || close) {
            if let Some(j) = &self.anim {
                j.cancel();
            }
            self.anim_open = false;
            self.settings.anim.sanitize();
            self.settings_dirty = true;
            ctx.set_focus(None);
        } else {
            self.anim_open = open;
        }
    }
}
