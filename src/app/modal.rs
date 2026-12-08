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
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(18));
        let max_h = (ctx.content_rect().height() - 150.0).max(240.0);
        let modal = egui::Modal::new(egui::Id::NULL.with("settings_modal")).backdrop_color(Color32::from_black_alpha(150)).frame(frame).show(ctx, |ui| {
            ui.set_width(540.0);
            ui.horizontal(|ui| {
                ui.label(bold("Настройки").size(18.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Готово").clicked() {
                        ui.close();
                    }
                });
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                card(ui, "ГОРЯЧИЕ КЛАВИШИ", |ui| {
                    ui.weak("Кликни по полю и нажми комбинацию. Esc — отмена. Cmd+Y всегда работает как Redo.");
                    for a in Action::ALL {
                        ui.horizontal(|ui| {
                            ui.add_sized([230.0, 22.0], egui::Label::new(a.label()).halign(egui::Align::LEFT));
                            let cap = self.capturing == Some(a);
                            let txt = if cap { "Нажми комбинацию…".to_string() } else { self.settings.shortcut(a).label() };
                            let mut b = egui::Button::new(egui::RichText::new(txt).monospace()).min_size(Vec2::new(150.0, 22.0));
                            if cap {
                                b = b.fill(ACCENT).stroke(egui::Stroke::new(1.0, ACCENT_HOVER));
                            }
                            if ui.add(b).clicked() {
                                self.capturing = if cap { None } else { Some(a) };
                            }
                            if ui.small_button("Сброс").on_hover_text("Вернуть по умолчанию").clicked() {
                                self.settings.bind(a, a.default_shortcut());
                                self.capturing = None;
                            }
                        });
                    }
                    if ui.button("Сбросить все шорткаты").clicked() {
                        self.settings.shortcuts.clear();
                        self.capturing = None;
                    }
                });
                ui.add_space(8.0);
                card(ui, "ЭКСПОРТ", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Папка");
                        if ui.button("Выбрать…").clicked() {
                            if let Some(d) = rfd::FileDialog::new().set_directory(self.settings.save_path()).pick_folder() {
                                self.settings.save_dir = d.to_string_lossy().into_owned();
                            }
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.settings.save_dir).desired_width(f32::INFINITY));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Формат");
                        ui.selectable_value(&mut self.settings.export_png, false, "JPG");
                        ui.selectable_value(&mut self.settings.export_png, true, "PNG");
                    });
                    ui.add_enabled_ui(!self.settings.export_png, |ui| {
                        param_slider(ui, None, "Качество JPEG", &mut self.settings.jpeg_quality, 70..=100, "", opts(95.0, 1.0));
                    });
                    if ui.small_button("Папка по умолчанию").clicked() {
                        self.settings.save_dir = default_save_dir().to_string_lossy().into_owned();
                    }
                });
                ui.add_space(8.0);
                card(ui, "ИНТЕРФЕЙС", |ui| {
                    let mut pct = (self.settings.ui_scale * 100.0).round() as u32;
                    let (lo, hi) = ((UI_SCALE_MIN * 100.0) as u32, (UI_SCALE_MAX * 100.0) as u32);
                    if param_slider(ui, None, "UI Scale", &mut pct, lo..=hi, "%", opts(100.0, 5.0)) {
                        self.settings.ui_scale = pct as f32 / 100.0;
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("100%").clicked() {
                            self.settings.ui_scale = 1.0;
                        }
                        ui.weak("Cmd +/= — крупнее, Cmd − — мельче, Cmd 0 — 100%");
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
