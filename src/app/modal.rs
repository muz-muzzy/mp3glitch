use crate::*;

impl App {

    pub fn capture_shortcut(&mut self, ctx: &egui::Context) {
        let Some(act) = self.capturing else { return };
        let events = ctx.input(|i| i.events.clone());
        let mut result: Option<Option<Shortcut>> = None; // Some(None) = cancelled
        for e in &events {
            match e {
                egui::Event::Key { key: Key::Escape, pressed: true, modifiers, .. } if !modifiers.any() => { result = Some(None); break; }
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => {
                    result = Some(Some(Shortcut::from_event(*key, *modifiers)));
                    break;
                }
                // winit reports Cmd+C / Cmd+X as clipboard events instead of key events
                egui::Event::Copy => { result = Some(Some(Shortcut::new(Key::C, true, false, false))); break; }
                egui::Event::Cut => { result = Some(Some(Shortcut::new(Key::X, true, false, false))); break; }
                _ => {}
            }
        }
        if let Some(r) = result {
            if let Some(sc) = r {
                self.settings.bind(act, sc);
            }
            self.capturing = None;
        }
        // swallow keys so they neither close the dialog nor "click" the focused button
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Copy | egui::Event::Cut)));
    }

    pub fn settings_modal(&mut self, ctx: &egui::Context) {
        self.capture_shortcut(ctx);
        let frame = egui::Frame::new()
            .fill(pal().panel)
            .stroke(egui::Stroke::new(1.0, pal().panel_stroke))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(18));
        let max_h = (ctx.content_rect().height() - 150.0).max(240.0);
        let modal = egui::Modal::new(egui::Id::NULL.with("settings_modal")).backdrop_color(Color32::from_black_alpha(if pal().dark { 150 } else { 90 })).frame(frame).show(ctx, |ui| {
            ui.set_width(540.0);
            ui.horizontal(|ui| {
                ui.label(bold(tr(Tx::SettingsTitle)).size(18.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr(Tx::Done)).clicked() {
                        ui.close();
                    }
                });
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                card(ui, tr(Tx::CardShortcuts), |ui| {
                    ui.weak(tr(Tx::ShortcutsHelp));
                    for a in Action::ALL {
                        ui.horizontal(|ui| {
                            ui.add_sized([230.0, 22.0], egui::Label::new(a.label()).halign(egui::Align::LEFT));
                            let cap = self.capturing == Some(a);
                            let txt = if cap { tr(Tx::PressCombo).to_string() } else { self.settings.shortcut(a).label() };
                            let mut b = egui::Button::new(egui::RichText::new(txt).monospace()).min_size(Vec2::new(150.0, 22.0));
                            if cap {
                                b = b.fill(pal().accent).stroke(egui::Stroke::new(1.0, pal().accent_hover));
                            }
                            if ui.add(b).clicked() {
                                self.capturing = if cap { None } else { Some(a) };
                            }
                            if ui.small_button(tr(Tx::Reset)).on_hover_text(tr(Tx::ResetDefault)).clicked() {
                                self.settings.bind(a, a.default_shortcut());
                                self.capturing = None;
                            }
                        });
                    }
                    if ui.button(tr(Tx::ResetAllShortcuts)).clicked() {
                        self.settings.shortcuts.clear();
                        self.capturing = None;
                    }
                });
                ui.add_space(8.0);
                card(ui, tr(Tx::CardExport), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Folder));
                        if ui.button(tr(Tx::Choose)).clicked() {
                            if let Some(d) = rfd::FileDialog::new().set_directory(self.settings.save_path()).pick_folder() {
                                self.settings.save_dir = d.to_string_lossy().into_owned();
                            }
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.settings.save_dir).desired_width(f32::INFINITY));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Format));
                        ui.selectable_value(&mut self.settings.export_png, false, "JPG");
                        ui.selectable_value(&mut self.settings.export_png, true, "PNG");
                    });
                    ui.add_enabled_ui(!self.settings.export_png, |ui| {
                        param_slider(ui, None, tr(Tx::JpegQuality), &mut self.settings.jpeg_quality, 70..=100, "", opts(95.0, 1.0));
                    });
                    if ui.small_button(tr(Tx::DefaultFolder)).clicked() {
                        self.settings.save_dir = default_save_dir().to_string_lossy().into_owned();
                    }
                });
                ui.add_space(8.0);
                card(ui, tr(Tx::CardInterface), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::Language));
                        ui.selectable_value(&mut self.settings.lang, Lang::Ru, tr(Tx::LangRu));
                        ui.selectable_value(&mut self.settings.lang, Lang::En, tr(Tx::LangEn));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(Tx::ThemeLabel));
                        for m in ThemeMode::ALL {
                            ui.selectable_value(&mut self.settings.theme, m, m.label());
                        }
                    });
                    ui.horizontal(|ui| {
                        toggle_switch(ui, &mut self.settings.scroll_needs_mod).on_hover_text(tr(Tx::ScrollNeedsModTip));
                        ui.label(tr(Tx::ScrollNeedsMod)).on_hover_text(tr(Tx::ScrollNeedsModTip));
                    });
                    let mut pct = (self.settings.ui_scale * 100.0).round() as u32;
                    let (lo, hi) = ((UI_SCALE_MIN * 100.0) as u32, (UI_SCALE_MAX * 100.0) as u32);
                    if param_slider(ui, None, "UI Scale", &mut pct, lo..=hi, "%", opts(100.0, 5.0)) {
                        self.settings.ui_scale = pct as f32 / 100.0;
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("100%").clicked() {
                            self.settings.ui_scale = 1.0;
                        }
                        ui.weak(tr(Tx::UiScaleHelp));
                    });
                });
            });
        });
        if self.capturing.is_none() && modal.should_close() {
            self.settings_open = false;
            self.settings_dirty = true;
        }
    }
}

fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(pal().panel)
        .stroke(egui::Stroke::new(1.0, pal().panel_stroke))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(18))
}

fn modal_title(ui: &mut egui::Ui, title: &str) -> bool {
    let mut done = false;
    ui.horizontal(|ui| {
        ui.label(bold(title).size(18.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            done = ui.button(tr(Tx::Done)).clicked();
        });
    });
    ui.add_space(4.0);
    done
}

impl App {
    /// Randomize settings: random zones (count / shape / size) and the ranges of the Custom mode.
    pub fn rand_modal(&mut self, ctx: &egui::Context) {
        let max_h = (ctx.content_rect().height() - 150.0).max(240.0);
        let custom_mode = self.rand_mode == RandMode::Custom;
        let modal = egui::Modal::new(egui::Id::NULL.with("rand_modal"))
            .backdrop_color(Color32::from_black_alpha(if pal().dark { 150 } else { 90 }))
            .frame(modal_frame())
            .show(ctx, |ui| {
                ui.set_width(430.0);
                if modal_title(ui, tr(Tx::RandSettingsTitle)) {
                    ui.close();
                }
                let d = RandCfg::default();
                let c = &mut self.settings.rand;
                egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                    card(ui, tr(Tx::RandZones), |ui| {
                        ui.horizontal(|ui| {
                            toggle_switch(ui, &mut c.zones).on_hover_text(tr(Tx::RandZonesTip));
                            ui.label(tr(Tx::RandZonesOn)).on_hover_text(tr(Tx::RandZonesTip));
                        });
                        ui.add_enabled_ui(c.zones, |ui| {
                            param_slider(ui, None, tr(Tx::RandZoneCount), &mut c.zone_count, 1..=MAX_LAYERS as u32, "", opts(d.zone_count as f64, 1.0));
                            ui.horizontal(|ui| {
                                ui.label(tr(Tx::RandZoneShape));
                                egui::ComboBox::from_id_salt("zone_shape").selected_text(c.shape.label()).width(200.0).show_ui(ui, |ui| {
                                    for z in ZoneShape::ALL {
                                        ui.selectable_value(&mut c.shape, z, z.label());
                                    }
                                });
                            });
                            let hi = c.size_max;
                            if param_slider(ui, None, tr(Tx::RandSizeMin), &mut c.size_min, 1..=90, "%", opts(d.size_min as f64, 1.0)) {
                                c.size_max = hi.max(c.size_min + 1);
                            }
                            let lo = c.size_min;
                            if param_slider(ui, None, tr(Tx::RandSizeMax), &mut c.size_max, 2..=95, "%", opts(d.size_max as f64, 1.0)) {
                                c.size_min = lo.min(c.size_max.saturating_sub(1)).max(1);
                            }
                            ui.weak(tr(Tx::RandSizeHint));
                        });
                    });
                    ui.add_space(8.0);
                    card(ui, tr(Tx::ModeCustom), |ui| {
                        if !custom_mode {
                            ui.weak(tr(Tx::RandCustomOff));
                        }
                        ui.add_enabled_ui(custom_mode, |ui| {
                            let cu = &mut c.custom;
                            let dc = d.custom;
                            let b1 = cu.bitrate.1;
                            if param_slider(ui, None, "Bitrate min", &mut cu.bitrate.0, 6..=128, "k", opts(dc.bitrate.0 as f64, 1.0)) {
                                cu.bitrate.1 = b1.max(cu.bitrate.0);
                            }
                            let b0 = cu.bitrate.0;
                            if param_slider(ui, None, "Bitrate max", &mut cu.bitrate.1, 6..=128, "k", opts(dc.bitrate.1 as f64, 1.0)) {
                                cu.bitrate.0 = b0.min(cu.bitrate.1);
                            }
                            let r1 = cu.rate.1;
                            if param_slider(ui, None, "Rate min", &mut cu.rate.0, 6000..=48000, " Hz", opts(dc.rate.0 as f64, 100.0)) {
                                cu.rate.1 = r1.max(cu.rate.0);
                            }
                            let r0 = cu.rate.0;
                            if param_slider(ui, None, "Rate max", &mut cu.rate.1, 6000..=48000, " Hz", opts(dc.rate.1 as f64, 100.0)) {
                                cu.rate.0 = r0.min(cu.rate.1);
                            }
                            param_slider(ui, None, tr(Tx::RandShiftChance), &mut cu.shift_chance, 0..=100, "%", opts(dc.shift_chance as f64, 1.0));
                            param_slider(ui, None, "Shift max", &mut cu.shift_max, 0..=30000, "", opts(dc.shift_max as f64, 50.0));
                            param_slider(ui, None, tr(Tx::RandRgbChance), &mut cu.rgb_chance, 0..=100, "%", opts(dc.rgb_chance as f64, 1.0));
                            param_slider(ui, None, "RGB shift max", &mut cu.rgb_max, 0..=6000, "", opts(dc.rgb_max as f64, 5.0));
                            param_slider(ui, None, "Crush max", &mut cu.crush_max, 0..=4, "", opts(dc.crush_max as f64, 1.0));
                            param_slider(ui, None, tr(Tx::RandFxChance), &mut cu.fx_chance, 0..=100, "%", opts(dc.fx_chance as f64, 1.0));
                        });
                        if ui.small_button(tr(Tx::Reset)).on_hover_text(tr(Tx::ResetDefault)).clicked() {
                            c.custom = d.custom;
                            c.zones = d.zones;
                            c.zone_count = d.zone_count;
                            c.shape = d.shape;
                            c.size_min = d.size_min;
                            c.size_max = d.size_max;
                        }
                    });
                });
            });
        if modal.should_close() {
            self.rand_open = false;
            self.settings.rand.sanitize();
            self.settings_dirty = true;
        }
    }

    /// GIF / MP4 export settings and progress.
    pub fn anim_modal(&mut self, ctx: &egui::Context) {
        // title + pinned footer + frame margins stay outside the scroll area, so nothing is clipped on small windows
        let max_h = (ctx.content_rect().height() - 300.0).max(180.0);
        let running = self.anim.is_some();
        let mut start = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::NULL.with("anim_modal"))
            .backdrop_color(Color32::from_black_alpha(if pal().dark { 150 } else { 90 }))
            .frame(modal_frame())
            .show(ctx, |ui| {
                ui.set_width(430.0);
                if modal_title(ui, tr(Tx::AnimTitle)) {
                    ui.close();
                }
                let d = AnimCfg::default();
                egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    ui.add_enabled_ui(!running, |ui| {
                        let a = &mut self.settings.anim;
                        card(ui, tr(Tx::AnimFormat), |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut a.format, AnimFormat::Gif, "GIF");
                                ui.selectable_value(&mut a.format, AnimFormat::Mp4, "MP4 (H.264)");
                            });
                            ui.weak(tr(if a.format == AnimFormat::Gif { Tx::AnimGifHint } else { Tx::AnimMp4Hint }));
                        });
                        ui.add_space(8.0);
                        card(ui, tr(Tx::AnimResolution), |ui| {
                            let dims = self.src.as_ref().map(|s| (s.full.w, s.full.h));
                            ui.horizontal_wrapped(|ui| {
                                for r in RES_PRESETS {
                                    let label = if r == 0 { format!("{} (100%)", tr(Tx::ResOriginal)) } else { format!("{r} px") };
                                    ui.selectable_value(&mut a.max_side, r, label);
                                }
                            });
                            if let Some((w, h)) = dims {
                                let (ow, oh) = a.out_size(w, h);
                                ui.weak(format!("{ow} × {oh} px"));
                            }
                        });
                        ui.add_space(8.0);
                        card(ui, tr(Tx::AnimSpeed), |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut a.full, false, tr(Tx::AnimFast)).on_hover_text(tr(Tx::AnimFastTip));
                                ui.selectable_value(&mut a.full, true, tr(Tx::AnimFull)).on_hover_text(tr(Tx::AnimFullTip));
                            });
                            ui.weak(tr(if a.full { Tx::AnimFullTip } else { Tx::AnimFastTip }));
                        });
                        ui.add_space(8.0);
                        card(ui, tr(Tx::AnimMotionCard), |ui| {
                            param_slider(ui, None, tr(Tx::AnimFrames), &mut a.frames, 16..=60, "", opts(d.frames as f64, 1.0));
                            param_slider(ui, None, "FPS", &mut a.fps, 10..=30, "", opts(d.fps as f64, 1.0));
                            param_slider(ui, None, tr(Tx::AnimAmp), &mut a.amp, 0..=100, "%", opts(d.amp as f64, 1.0));
                            param_slider(ui, None, tr(Tx::AnimMaskPct), &mut a.mask_pct, 0..=100, "%", opts(d.mask_pct as f64, 1.0));
                            ui.weak(tr(Tx::AnimMaskHint));
                            ui.label(tr(Tx::AnimMaskMode));
                            ui.horizontal_wrapped(|ui| {
                                for (m, name, tip) in [
                                    (MaskEvolutionMode::Warp, Tx::MaskModeWarp, Tx::MaskModeWarpTip),
                                    (MaskEvolutionMode::Morph, Tx::MaskModeMorph, Tx::MaskModeMorphTip),
                                    (MaskEvolutionMode::Shift, Tx::MaskModeShift, Tx::MaskModeShiftTip),
                                ] {
                                    ui.selectable_value(&mut a.mask_mode, m, tr(name)).on_hover_text(tr(tip));
                                }
                            });
                            ui.weak(tr(match a.mask_mode {
                                MaskEvolutionMode::Warp => Tx::MaskModeWarpTip,
                                MaskEvolutionMode::Morph => Tx::MaskModeMorphTip,
                                MaskEvolutionMode::Shift => Tx::MaskModeShiftTip,
                            }));
                            ui.horizontal(|ui| {
                                ui.label(tr(Tx::AnimMotion));
                                ui.selectable_value(&mut a.motion, Motion::Smooth, tr(Tx::MotionSmooth));
                                ui.selectable_value(&mut a.motion, Motion::Glitch, tr(Tx::MotionGlitch));
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            toggle_switch(ui, &mut a.open_when_done);
                            ui.label(tr(Tx::AnimOpenWhenDone));
                        });
                    });
                    ui.add_space(6.0);
                    ui.weak(tr(Tx::AnimLocksHint));
                });
                // pinned footer: progress / render button / result
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                if let Some(j) = &self.anim {
                    let done = j.progress.load(Ordering::Relaxed).min(j.total);
                    let frac = done as f32 / j.total.max(1) as f32;
                    let el = j.started.elapsed().as_secs_f32();
                    let eta = if done > 0 { el / done as f32 * (j.total - done) as f32 } else { 0.0 };
                    ui.add(egui::ProgressBar::new(frac).text(trf(Tx::AnimProgress, &[&done, &j.total, &format!("{eta:.0}")])));
                    if ui.button(tr(Tx::AnimCancel)).clicked() {
                        cancel = true;
                    }
                } else {
                    if let Some((p, frames, secs)) = self.anim_done.clone() {
                        ui.label(bold(&trf(Tx::AnimDoneInfo, &[&frames, &format!("{secs:.0}")])));
                        ui.add(egui::Label::new(egui::RichText::new(pretty_path(&p)).small().color(pal().text_dim)).truncate());
                        ui.horizontal(|ui| {
                            if ui.button(tr(Tx::AnimOpen)).clicked() {
                                open_external(&p, false);
                            }
                            if ui.button(tr(Tx::AnimReveal)).clicked() {
                                open_external(&p, true);
                            }
                        });
                        ui.add_space(4.0);
                    }
                    let rb = egui::Button::new(bold(tr(Tx::AnimRender)).color(Color32::WHITE))
                        .fill(pal().accent)
                        .stroke(egui::Stroke::new(1.0, pal().accent_hover));
                    if ui.add_enabled(self.src.is_some(), rb).clicked() {
                        start = true;
                    }
                    ui.add(egui::Label::new(egui::RichText::new(pretty_path(&self.settings.save_path())).small().color(pal().text_dim)).truncate());
                }
            });
        if cancel {
            if let Some(j) = &self.anim { j.cancel(); }
        }
        if start {
            self.settings.anim.sanitize();
            self.start_anim();
        }
        if modal.should_close() {
            if let Some(j) = &self.anim { j.cancel(); }
            self.anim_open = false;
            self.settings.anim.sanitize();
            self.settings_dirty = true;
        }
    }
}
