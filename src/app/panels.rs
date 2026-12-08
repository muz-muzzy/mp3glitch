use crate::*;

enum PresetAct {
    Overwrite(usize),
    Rename(usize, String),
    Duplicate(usize),
    CopyJson(usize),
    Delete(usize),
}

impl App {

    pub fn left_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut ch = false;
        let d = Params::default();
        let sd = Sox::default();
        let mode = &mut self.rand_mode;
        let p = &mut self.params;
        let l = &mut self.locks;
        ui.horizontal(|ui| {
            let rb = egui::Button::new(bold("Randomize").color(Color32::WHITE))
                .fill(ACCENT)
                .stroke(egui::Stroke::new(1.0, ACCENT_HOVER));
            if ui.add(rb).clicked() {
                randomize(p, *l, &mut self.rng, *mode);
                ch = true;
            }
            egui::ComboBox::from_id_salt("rand_mode").selected_text(mode.label()).width(110.0).show_ui(ui, |ui| {
                for m in RandMode::ALL {
                    ui.selectable_value(mode, m, m.label()).on_hover_text(m.hint());
                }
            }).response.on_hover_text(mode.hint());
        });
        ui.horizontal(|ui| {
            let n = l.count();
            let txt = if n > 0 { format!("Сбросить замки ({n})") } else { "Сбросить замки".to_string() };
            if ui.add_enabled(n > 0, egui::Button::new(txt)).clicked() {
                *l = Locks::default();
            }
            if ui.button("Clear").on_hover_text("Сбросить все параметры (Undo — Cmd+Z)").clicked() {
                *p = Params::default();
                ch = true;
            }
        });
        ui.add_space(2.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card(ui, "КОДЕК И ПОТОК", |ui| {
                ui.horizontal(|ui| {
                    lock_button(ui, &mut l.codec);
                    ui.label("Codec");
                });
                ui.horizontal(|ui| {
                    for c in Codec::ALL {
                        ch |= ui.selectable_value(&mut p.codec, c, c.label()).changed();
                    }
                });
                ch |= param_slider(ui, Some(&mut l.bitrate), "Bitrate", &mut p.bitrate, 6..=128, "k", opts(d.bitrate as f64, 1.0));
                ui.horizontal(|ui| {
                    lock_button(ui, &mut l.pix_fmt);
                    ui.label("pix_fmt");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("pix_fmt").selected_text(p.pix_fmt.clone()).show_ui(ui, |ui| {
                            for f in PIX_FMTS {
                                ch |= ui.selectable_value(&mut p.pix_fmt, f.to_string(), f).changed();
                            }
                            if !PIX_FMTS.contains(&p.pix_fmt.as_str()) {
                                let cur = p.pix_fmt.clone();
                                ui.selectable_value(&mut p.pix_fmt, cur.clone(), cur);
                            }
                        });
                    });
                });
                let rate_before = p.rate;
                if param_slider(ui, Some(&mut l.rate), "Input Rate", &mut p.rate, 6000..=48000, " Hz", opts(d.rate as f64, 100.0)) {
                    ch = true;
                    // keep the same tilt offset when Input Rate moves
                    if let Some(o) = &mut p.out_rate {
                        let off = (*o as i64 - rate_before as i64).clamp(-OUT_RATE_SPAN, OUT_RATE_SPAN);
                        *o = (p.rate as i64 + off).clamp(6000, 48000) as u32;
                    }
                }
                let rate_now = p.rate as f64;
                let mut on = p.out_rate.is_some();
                ui.horizontal(|ui| {
                    lock_button(ui, &mut l.out_rate);
                    if toggle_switch(ui, &mut on).changed() {
                        p.out_rate = on.then_some(p.rate);
                        ch = true;
                    }
                    ui.label("Output Rate").on_hover_text("Наклон строк: Input Rate ± 150 Hz. Randomize его не трогает.");
                });
                if let Some(o) = &mut p.out_rate {
                    let lo = (p.rate as i64 - OUT_RATE_SPAN).max(6000) as u32;
                    let hi = (p.rate as i64 + OUT_RATE_SPAN).min(48000) as u32;
                    let clamped = (*o).clamp(lo, hi);
                    if clamped != *o {
                        *o = clamped;
                        ch = true;
                    }
                    ch |= param_slider(ui, None, "Output Rate", o, lo..=hi, " Hz", opts(rate_now, 1.0));
                }
            });
            ui.add_space(8.0);
            card(ui, "ГЕОМЕТРИЯ И БАЙТЫ", |ui| {
                ch |= param_slider(ui, Some(&mut l.shift), "Global Shift", &mut p.shift, 0..=50000, "", opts(0.0, 1.0));
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    if ui.small_button("−10").clicked() { p.shift = p.shift.saturating_sub(10); ch = true; }
                    if ui.small_button("+10").clicked() { p.shift = (p.shift + 10).min(50000); ch = true; }
                });
                ch |= param_slider(ui, Some(&mut l.r_shift), "R Shift", &mut p.r_shift, 0..=50000, "", opts(0.0, 1.0));
                ch |= param_slider(ui, Some(&mut l.g_shift), "G Shift", &mut p.g_shift, 0..=50000, "", opts(0.0, 1.0));
                ch |= param_slider(ui, Some(&mut l.b_shift), "B Shift", &mut p.b_shift, 0..=50000, "", opts(0.0, 1.0));
                ch |= param_slider(ui, Some(&mut l.crush), "Byte Crush", &mut p.crush, 0..=6, "", opts(0.0, 1.0));
            });
            ui.add_space(8.0);
            card(ui, "SOX РЭК", |ui| {
                let s = &mut p.sox;
                let fx_head = |ui: &mut egui::Ui, lock: &mut bool, on: &mut bool, name: &str| -> bool {
                    let mut c = false;
                    ui.horizontal(|ui| {
                        lock_button(ui, lock);
                        c = toggle_switch(ui, on).changed();
                        ui.label(bold(name));
                    });
                    c
                };
                ch |= fx_head(ui, &mut l.echo, &mut s.echo, "Echo");
                if s.echo {
                    ch |= param_slider(ui, None, "delay", &mut s.echo_delay, 5.0..=150.0, " ms", opts(sd.echo_delay as f64, 1.0));
                    ch |= param_slider(ui, None, "decay", &mut s.echo_decay, 0.1..=0.7, "", opts(sd.echo_decay as f64, 0.01));
                }
                ch |= fx_head(ui, &mut l.phaser, &mut s.phaser, "Phaser");
                if s.phaser {
                    ch |= param_slider(ui, None, "delay", &mut s.ph_delay, 1.0..=5.0, "", opts(sd.ph_delay as f64, 0.05));
                    ch |= param_slider(ui, None, "decay", &mut s.ph_decay, 0.1..=0.7, "", opts(sd.ph_decay as f64, 0.01));
                    ch |= param_slider(ui, None, "speed", &mut s.ph_speed, PH_SPEED.0..=PH_SPEED.1, " Hz", opts(sd.ph_speed as f64, 0.02));
                }
                ch |= fx_head(ui, &mut l.flanger, &mut s.flanger, "Flanger");
                if s.flanger {
                    ch |= param_slider(ui, None, "delay", &mut s.fl_delay, 0.0..=15.0, "", opts(sd.fl_delay as f64, 0.1));
                    ch |= param_slider(ui, None, "depth", &mut s.fl_depth, 1.0..=10.0, "", opts(sd.fl_depth as f64, 0.1));
                    ch |= param_slider(ui, None, "speed", &mut s.fl_speed, 0.1..=5.0, " Hz", opts(sd.fl_speed as f64, 0.05));
                }
                ch |= fx_head(ui, &mut l.reverb, &mut s.reverb, "Reverb");
                if s.reverb {
                    ch |= param_slider(ui, None, "reverberance", &mut s.rv_rev, 10.0..=90.0, "", opts(sd.rv_rev as f64, 1.0));
                    ch |= param_slider(ui, None, "room", &mut s.rv_room, 10.0..=100.0, "", opts(sd.rv_room as f64, 1.0));
                }
                ch |= fx_head(ui, &mut l.overdrive, &mut s.overdrive, "Overdrive");
                if s.overdrive {
                    ch |= param_slider(ui, None, "gain", &mut s.od_gain, 1.0..=25.0, " dB", opts(sd.od_gain as f64, 0.5));
                    ch |= param_slider(ui, None, "colour", &mut s.od_colour, 0.0..=100.0, "", opts(sd.od_colour as f64, 1.0));
                }
                if !s.raw.is_empty() {
                    ui.label("Цепочка из пресета (как есть):");
                    ch |= ui.text_edit_singleline(&mut s.raw).changed();
                }
            });
        });
        ch
    }

    /// Run `f` over a copy of the preset list, write presets.json, then record one undo step.
    fn mutate_presets(&mut self, f: impl FnOnce(&mut Vec<Preset>, &Params)) -> Result<(), String> {
        if self.hist_dirty { self.commit_history(); }
        let mut np = self.presets.clone();
        f(&mut np, &self.params);
        write_presets(&np)?;
        self.presets = np;
        self.commit_history();
        Ok(())
    }

    fn apply_preset_act(&mut self, act: PresetAct) {
        let res = match act {
            PresetAct::Overwrite(i) => {
                let name = self.presets[i].name.clone();
                self.preset_name = name.clone();
                self.mutate_presets(|all, p| {
                    let mut n = Preset::from_params(&name, p);
                    n.extra = std::mem::take(&mut all[i].extra);
                    all[i] = n;
                }).map(|_| format!("Пресет «{name}» перезаписан"))
            }
            PresetAct::Rename(i, new) => {
                let new = new.trim().to_string();
                let old = self.presets[i].name.clone();
                if new.is_empty() || new == old {
                    return;
                }
                if self.presets.iter().any(|p| p.name == new) {
                    return self.error(format!("Пресет «{new}» уже существует"));
                }
                if self.preset_name == old { self.preset_name = new.clone(); }
                let n2 = new.clone();
                self.mutate_presets(|all, _| all[i].name = n2).map(|_| format!("Переименован: «{old}» → «{new}»"))
            }
            PresetAct::Duplicate(i) => {
                let mut c = self.presets[i].clone();
                c.name = unique_name(&self.presets, &format!("{} (copy)", c.name));
                let name = c.name.clone();
                self.mutate_presets(|all, _| all.insert(i + 1, c)).map(|_| format!("Создан пресет «{name}»"))
            }
            PresetAct::CopyJson(i) => {
                let json = serde_json::to_string_pretty(&self.presets[i]).unwrap_or_default();
                arboard::Clipboard::new().and_then(|mut c| c.set_text(json)).map(|_| "JSON пресета скопирован".to_string()).map_err(|e| format!("Буфер обмена: {e}"))
            }
            PresetAct::Delete(i) => {
                let name = self.presets[i].name.clone();
                self.mutate_presets(|all, _| { all.remove(i); }).map(|_| format!("Пресет «{name}» удалён (Undo вернёт)"))
            }
        };
        match res {
            Ok(m) => self.info(m),
            Err(e) => self.error(format!("Пресет: {e}")),
        }
    }

    fn import_preset(&mut self) -> bool {
        let text = match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(t) => t,
            Err(e) => { self.error(format!("Буфер обмена: {e}")); return false; }
        };
        let mut pr: Preset = match serde_json::from_str(text.trim()) {
            Ok(p) => p,
            Err(e) => { self.error(format!("В буфере нет JSON пресета: {e}")); return false; }
        };
        if pr.name.trim().is_empty() { pr.name = "Imported".into(); }
        pr.name = unique_name(&self.presets, pr.name.trim());
        if self.hist_dirty { self.commit_history(); }
        let mut np = self.presets.clone();
        np.push(pr.clone());
        if let Err(e) = write_presets(&np) {
            self.error(format!("Пресет не сохранён: {e}"));
            return false;
        }
        self.presets = np;
        self.params = pr.to_params();
        self.preset_name = pr.name.clone();
        self.commit_history();
        self.info(format!("Импортирован пресет «{}»", pr.name));
        true
    }

    pub fn right_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut ch = false;
        let copy_lbl = self.settings.shortcut(Action::Copy).label();
        let save_lbl = self.settings.shortcut(Action::Save).label();
        let dir_lbl = pretty_path(&self.settings.save_path());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card(ui, "ПРЕСЕТЫ", |ui| {
                let mut picked = None;
                let mut act: Option<PresetAct> = None;
                egui::ScrollArea::vertical().id_salt("presets").max_height(260.0).show(ui, |ui| {
                    for i in 0..self.presets.len() {
                        if matches!(&self.renaming, Some((ri, _)) if *ri == i) {
                            let buf = &mut self.renaming.as_mut().unwrap().1;
                            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
                            let text = buf.clone();
                            if self.rename_focus {
                                r.request_focus();
                                self.rename_focus = false;
                                ui.ctx().request_repaint();
                            } else if r.lost_focus() {
                                // Enter confirms; Esc or a click elsewhere cancels
                                if ui.input(|inp| inp.key_pressed(Key::Enter)) {
                                    act = Some(PresetAct::Rename(i, text));
                                }
                                self.renaming = None;
                            }
                            continue;
                        }
                        let pr = &self.presets[i];
                        let selected = pr.name == self.preset_name && pr.to_params() == self.params;
                        let mut b = egui::Button::new(egui::RichText::new(&pr.name).color(if selected { Color32::WHITE } else { TEXT }))
                            .wrap()
                            .min_size(Vec2::new(ui.available_width(), 0.0));
                        if selected {
                            b = b.fill(ACCENT).stroke(egui::Stroke::new(1.0, ACCENT_HOVER));
                        }
                        let name = pr.name.clone();
                        let r = ui.add(b);
                        if r.clicked() {
                            picked = Some(i);
                        }
                        r.context_menu(|ui| {
                            if ui.button("Перезаписать текущими настройками").clicked() {
                                act = Some(PresetAct::Overwrite(i));
                                ui.close();
                            }
                            if ui.button("Переименовать").clicked() {
                                self.renaming = Some((i, name.clone()));
                                self.rename_focus = true;
                                ui.close();
                            }
                            if ui.button("Дублировать").clicked() {
                                act = Some(PresetAct::Duplicate(i));
                                ui.close();
                            }
                            if ui.button("Скопировать JSON пресета").clicked() {
                                act = Some(PresetAct::CopyJson(i));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(egui::RichText::new("Удалить").color(Color32::from_rgb(240, 110, 110))).clicked() {
                                act = Some(PresetAct::Delete(i));
                                ui.close();
                            }
                        });
                    }
                });
                if let Some(a) = act {
                    self.apply_preset_act(a);
                }
                if let Some(i) = picked.filter(|i| *i < self.presets.len()) {
                    self.params = self.presets[i].to_params();
                    self.preset_name = self.presets[i].name.clone();
                    ch = true;
                }
                if self.presets.is_empty() {
                    ui.weak("Нет пресетов в ~/.config/mp3glitch/presets.json");
                } else {
                    ui.weak("ПКМ / два пальца — меню пресета");
                }
            });
            ui.add_space(8.0);
            card(ui, "СОХРАНИТЬ ПРЕСЕТ", |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.preset_name).hint_text("Название").desired_width(f32::INFINITY));
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.preset_name.trim().is_empty(), egui::Button::new("Сохранить пресет")).clicked() {
                        let name = self.preset_name.trim().to_string();
                        match self.mutate_presets(|all, p| upsert_preset(all, &name, p)) {
                            Ok(()) => self.info(format!("Пресет «{name}» сохранён")),
                            Err(e) => self.error(format!("Пресет не сохранён: {e}")),
                        }
                    }
                    if ui.button("Импорт из буфера").on_hover_text("JSON пресета из буфера обмена: сохранить и применить").clicked() {
                        ch |= self.import_preset();
                    }
                });
            });
            ui.add_space(8.0);
            card(ui, "ЭКСПОРТ", |ui| {
                if ui.add(egui::Button::new("Копировать").min_size(Vec2::new(ui.available_width(), 0.0))).on_hover_text(format!("В буфер обмена ({copy_lbl})")).clicked() {
                    self.copy_result();
                }
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.settings.export_png, false, "JPG");
                    ui.selectable_value(&mut self.settings.export_png, true, "PNG");
                    if !self.settings.export_png {
                        ui.weak(format!("q{}", self.settings.jpeg_quality));
                    }
                });
                if ui.add(egui::Button::new("Сохранить").min_size(Vec2::new(ui.available_width(), 0.0))).on_hover_text(format!("{dir_lbl} ({save_lbl})")).clicked() {
                    self.save_result();
                }
                ui.add(egui::Label::new(egui::RichText::new(&dir_lbl).small().color(TEXT_DIM)).truncate());
            });
        });
        ch
    }

}
