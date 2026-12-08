use crate::*;

mod canvas;
mod modal;
mod panels;

pub struct App {
    pub ctx: egui::Context,
    pub tools: Tools,
    pub params: Params,
    pub locks: Locks,
    pub history: History,
    pub hist_dirty: bool,
    pub rng: Rng,
    pub gen_id: Arc<AtomicU64>,
    pub cmd_tx: Sender<Cmd>,
    pub msg_tx: Sender<Msg>,
    pub msg_rx: Receiver<Msg>,
    pub next_source_id: u64,

    pub src: Option<Arc<Source>>,
    pub src_name: String,
    pub orig_tex: Option<TextureHandle>,
    pub tex: Option<TextureHandle>,
    pub shown_gen: u64,
    /// Newest rendered frame and the job generation it belongs to.
    pub result: Option<(u64, Arc<Rgb>)>,
    pub last_ms: u128,
    pub busy: bool,
    /// Job generation counter (result ordering).
    pub job_gen: u64,
    /// Stage-1 key of the last job sent to the worker.
    pub sent_key: Option<DecKey>,
    /// When set, a stage-1 change is waiting for the debounce to elapse before being sent.
    pub debounce: Option<Instant>,
    pub last_edit: Instant,
    pub rand_mode: RandMode,
    pub renaming: Option<(usize, String)>,
    pub rename_focus: bool,
    pub nearest: bool,
    pub show_left: bool,
    pub show_right: bool,

    pub zoom: f32,
    pub offset: Vec2,
    pub fit: bool,

    pub presets: Vec<Preset>,
    pub preset_name: String,
    pub settings: Settings,
    pub settings_open: bool,
    pub settings_dirty: bool,
    pub capturing: Option<Action>,
    pub status: String,
    pub is_error: bool,
}

pub fn rgb_to_color(img: &Rgb) -> egui::ColorImage {
    egui::ColorImage::from_rgb([img.w as usize, img.h as usize], &img.data)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let (settings, serr) = Settings::load();
        apply_style(&cc.egui_ctx);

        let tools = Tools::detect();
        let gen_id = Arc::new(AtomicU64::new(0));
        let (cmd_tx, cmd_rx) = channel();
        let (msg_tx, msg_rx) = channel();
        {
            let (tx, ctx, g, t) = (msg_tx.clone(), cc.egui_ctx.clone(), gen_id.clone(), tools.clone());
            std::thread::spawn(move || worker(cmd_rx, tx, ctx, g, t));
        }
        let missing = tools.missing();
        let (presets, perr) = match load_presets() {
            Ok(p) => (p, None),
            Err(e) => (vec![], Some(e)),
        };
        let params = Params::default();
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false); // Cmd +/-/0 are handled here (5% steps, saved)
        cc.egui_ctx.set_zoom_factor(settings.ui_scale);
        let mut app = App {
            ctx: cc.egui_ctx.clone(), tools, history: History::new(&params, &presets), hist_dirty: false, params, locks: Locks::default(), rng: Rng::new(), gen_id,
            cmd_tx, msg_tx, msg_rx, next_source_id: 1, src: None, src_name: String::new(), orig_tex: None, tex: None,
            shown_gen: 0, result: None, last_ms: 0, busy: false, job_gen: 0, sent_key: None, debounce: None,
            last_edit: Instant::now(), rand_mode: RandMode::Balanced, renaming: None, rename_focus: false, nearest: false, show_left: true, show_right: true,
            zoom: 1.0, offset: Vec2::ZERO, fit: true, presets, preset_name: String::new(), settings, settings_open: false,
            settings_dirty: false, capturing: None,
            status: "Перетащи картинку в окно, Cmd+V или «Открыть…»".into(), is_error: false,
        };
        if app.tools.ffmpeg.is_some() && !missing.is_empty() {
            app.error(format!("Не найдены: {} ({})", missing.join(", "), install_hint()));
        } else if let Some(e) = perr {
            app.error(format!("presets.json не разобран: {e}"));
        } else if let Some(e) = serr {
            app.error(e);
        }
        app
    }

    pub fn info(&mut self, s: impl Into<String>) { self.status = s.into(); self.is_error = false; }
    pub fn error(&mut self, s: impl Into<String>) { self.status = s.into(); self.is_error = true; }

    /// A parameter changed. Shift/crush-only edits go to the worker at once (stage 2, in-memory);
    /// codec/SoX edits wait `DEBOUNCE_MS` after the last change (stage 1: ffmpeg/sox).
    pub fn schedule(&mut self) {
        let Some(src) = &self.src else { return };
        self.last_edit = Instant::now();
        let key = DecKey::of(src.id, &self.params);
        if self.sent_key.as_ref() != Some(&key) {
            self.debounce = Some(Instant::now() + std::time::Duration::from_millis(DEBOUNCE_MS));
            self.busy = true;
        } else if self.debounce.is_none() {
            self.dispatch();
        }
    }

    pub fn dispatch(&mut self) {
        let Some(src) = &self.src else { return };
        let key = DecKey::of(src.id, &self.params);
        if self.sent_key.as_ref() != Some(&key) {
            self.gen_id.fetch_add(1, Ordering::SeqCst); // abandon an in-flight stage 1 for older settings
            self.sent_key = Some(key);
        }
        self.debounce = None;
        self.job_gen += 1;
        self.busy = true;
        let s1_gen = self.gen_id.load(Ordering::SeqCst);
        let _ = self.cmd_tx.send(Cmd::Job(Job { gen: self.job_gen, s1_gen, params: self.params.clone() }));
    }

    // ── history ──

    pub fn commit_history(&mut self) {
        self.history.commit(&self.params, &self.presets);
        self.hist_dirty = false;
    }

    fn apply_snap(&mut self, snap: Snap) {
        self.params = snap.params;
        if snap.presets != self.presets {
            self.presets = snap.presets;
            if let Err(e) = write_presets(&self.presets) {
                self.error(format!("presets.json не сохранён: {e}"));
            }
            self.renaming = None;
        }
    }

    pub fn undo(&mut self) -> bool {
        if self.hist_dirty { self.commit_history(); }
        match self.history.undo() {
            Some(sn) => { self.apply_snap(sn); true }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.hist_dirty { self.commit_history(); }
        match self.history.redo() {
            Some(sn) => { self.apply_snap(sn); true }
            None => false,
        }
    }

    pub fn open_path(&mut self, path: PathBuf) {
        let id = self.next_source_id;
        self.next_source_id += 1;
        let (tools, tx) = (self.tools.clone(), self.msg_tx.clone());
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.info(format!("Загружаю {name}…"));
        std::thread::spawn(move || {
            let _ = match load_source(id, &path, &tools) {
                Ok(s) => tx.send(Msg::Loaded(Arc::new(s), name)),
                Err(e) => tx.send(Msg::LoadFailed(e)),
            };
        });
    }

    /// Cmd+V / «Вставить». A file copied in Finder/Telegram puts a *file reference* on the pasteboard and only a
    /// generic icon as its "image", so look for a file first and read the pixel image only when there is none.
    /// Runs on a worker thread (osascript + decoding are slow).
    pub fn paste_from_clipboard(&mut self) {
        let id = self.next_source_id;
        self.next_source_id += 1;
        let (tools, tx) = (self.tools.clone(), self.msg_tx.clone());
        let ctx = self.ctx.clone();
        self.info("Читаю буфер обмена…");
        std::thread::spawn(move || {
            let msg = match clipboard_file() {
                Some(path) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    match load_source(id, &path, &tools) {
                        Ok(s) => Msg::Loaded(Arc::new(s), name),
                        Err(e) => Msg::LoadFailed(e),
                    }
                }
                None => match clipboard_image() {
                    Some(img) => Msg::Loaded(Arc::new(make_source(id, img)), "буфер обмена".into()),
                    None => Msg::LoadFailed("В буфере обмена нет изображения или файла".into()),
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn texture_opts(&self) -> TextureOptions {
        if self.nearest { TextureOptions::NEAREST } else { TextureOptions::LINEAR }
    }

    pub fn upload(&mut self, ctx: &egui::Context) {
        let o = self.texture_opts();
        if let Some(s) = &self.src {
            let img = rgb_to_color(&s.full);
            match &mut self.orig_tex {
                Some(t) => t.set(img, o),
                None => self.orig_tex = Some(ctx.load_texture("orig", img, o)),
            }
        }
        if let Some((_, r)) = &self.result {
            let img = rgb_to_color(r);
            if let Some(t) = &mut self.tex { t.set(img, o); }
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.msg_rx.try_recv() {
            match m {
                Msg::Loaded(s, name) => {
                    self.gen_id.fetch_add(1, Ordering::SeqCst);
                    self.src_name = name;
                    self.src = Some(s.clone());
                    self.result = None;
                    self.tex = None;
                    self.sent_key = None;
                    self.debounce = None;
                    self.job_gen += 1;
                    self.shown_gen = self.job_gen; // results of the previous image are older than this
                    self.fit = true;
                    let o = self.texture_opts();
                    self.orig_tex = Some(ctx.load_texture("orig", rgb_to_color(&s.full), o));
                    let _ = self.cmd_tx.send(Cmd::Source(s));
                    self.info(format!("{}: {}×{}", self.src_name, self.src.as_ref().unwrap().full.w, self.src.as_ref().unwrap().full.h));
                    self.dispatch();
                }
                Msg::LoadFailed(e) => self.error(e),
                Msg::Done { gen, img, ms } => {
                    if gen < self.shown_gen { continue; }
                    let o = self.texture_opts();
                    let ci = rgb_to_color(&img);
                    match &mut self.tex {
                        Some(t) => t.set(ci, o),
                        None => self.tex = Some(ctx.load_texture("glitch", ci, o)),
                    }
                    self.shown_gen = gen;
                    self.last_ms = ms;
                    self.result = Some((gen, img));
                    if gen == self.job_gen && self.debounce.is_none() {
                        self.busy = false;
                        if self.is_error { self.status.clear(); self.is_error = false; }
                    }
                }
                Msg::Failed { gen, err } => {
                    if gen == self.job_gen && self.debounce.is_none() {
                        self.busy = false;
                        self.error(err);
                    }
                }
            }
        }
    }

    pub fn current_full(&self) -> Option<Arc<Rgb>> {
        let (g, r) = self.result.as_ref()?;
        (*g == self.job_gen && self.debounce.is_none()).then(|| r.clone())
    }

    pub fn copy_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error("Результат ещё рендерится — подожди секунду");
        };
        let rgba: Vec<u8> = r.data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let res = arboard::Clipboard::new().and_then(|mut c| {
            c.set_image(arboard::ImageData { width: r.w as usize, height: r.h as usize, bytes: rgba.into() })
        });
        match res {
            Ok(()) => self.info("Скопировано в буфер обмена"),
            Err(e) => self.error(format!("Буфер обмена: {e}")),
        }
    }

    pub fn save_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error("Результат ещё рендерится — подожди секунду");
        };
        let dir = self.settings.save_path();
        let png = self.settings.export_png;
        let quality = self.settings.jpeg_quality.clamp(70, 100);
        let ext = if png { "png" } else { "jpg" };
        let path = dir.join(format!("glitch_{}.{ext}", chrono::Local::now().format("%Y%m%d_%H%M%S")));
        let res = fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| {
            if png {
                image::save_buffer(&path, &r.data, r.w, r.h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())
            } else {
                let file = fs::File::create(&path).map_err(|e| e.to_string())?;
                image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), quality)
                    .encode(&r.data, r.w, r.h, image::ExtendedColorType::Rgb8)
                    .map_err(|e| e.to_string())
            }
        });
        match res {
            Ok(()) => self.info(format!("Сохранено: {}", path.display())),
            Err(e) => self.error(format!("Не удалось сохранить: {e}")),
        }
    }

    pub fn handle_events(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let (dropped, events) = ctx.input(|i| (i.raw.dropped_files.clone(), i.events.clone()));
        if self.settings_open {
            return;
        }
        if let Some(p) = dropped.iter().next().map(|d| d.path().to_path_buf()) {
            self.open_path(p);
        }
        let typing = ctx.egui_wants_keyboard_input();
        let mut pasted = false;
        let copy_is_cmd_c = self.settings.shortcut(Action::Copy) == Shortcut::new(Key::C, true, false, false);
        for e in events {
            match e {
                // egui hands us either text or an image for Cmd+V; for a copied *file* that image is just the file's
                // icon, so ignore the payload and let `paste_from_clipboard` look at the real clipboard (once).
                egui::Event::PasteImage(_) | egui::Event::Paste(_) if !typing && !pasted => {
                    pasted = true;
                    self.paste_from_clipboard();
                }
                // winit turns Cmd+C into Event::Copy (no key event), so the default Copy binding arrives here
                egui::Event::Copy if !typing && copy_is_cmd_c => actions.push(Action::Copy),
                _ => {}
            }
        }
    }

    /// Configurable keyboard shortcuts (hold-type `ShowOriginal` is handled by the canvas).
    pub fn shortcut_actions(&self, ctx: &egui::Context) -> Vec<Action> {
        if self.settings_open || ctx.egui_wants_keyboard_input() {
            return vec![];
        }
        let mut list: Vec<(Action, Shortcut)> = Action::ALL
            .iter()
            .filter(|a| **a != Action::ShowOriginal)
            .map(|a| (*a, self.settings.shortcut(*a)))
            .filter(|(_, s)| s.key().is_some())
            .collect();
        // most specific combination first, so Cmd+Shift+Z is not eaten by Cmd+Z
        list.sort_by_key(|(_, s)| std::cmp::Reverse(s.mod_count()));
        ctx.input_mut(|i| {
            let mut out = vec![];
            for (a, s) in list {
                if i.consume_shortcut(&egui::KeyboardShortcut::new(s.modifiers(), s.key().unwrap())) {
                    out.push(a);
                }
            }
            if i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Y)) {
                out.push(Action::Redo); // Cmd+Y always works as an extra Redo
            }
            out
        })
    }

    /// Cmd +/= (+5%), Cmd - (-5%), Cmd 0 (100%): interface scale.
    pub fn handle_scale_keys(&mut self, ctx: &egui::Context) {
        let cmd = egui::Modifiers::COMMAND;
        let (up, down, reset) = ctx.input_mut(|i| {
            let up = i.consume_key(cmd, Key::Equals) | i.consume_key(cmd, Key::Plus);
            let down = i.consume_key(cmd, Key::Minus);
            let reset = i.consume_key(cmd, Key::Num0);
            (up, down, reset)
        });
        let cur = self.settings.ui_scale;
        let step = |d: f32| (((cur + d) * 100.0).round() / 100.0).clamp(UI_SCALE_MIN, UI_SCALE_MAX);
        let new = if reset { 1.0 } else if up { step(UI_SCALE_STEP) } else if down { step(-UI_SCALE_STEP) } else { return };
        self.settings.ui_scale = new;
        self.info(format!("Масштаб интерфейса: {:.0}%", new * 100.0));
    }

    pub fn run_action(&mut self, a: Action, changed: &mut bool) {
        match a {
            Action::Randomize => {
                randomize(&mut self.params, self.locks, &mut self.rng, self.rand_mode);
                *changed = true;
            }
            Action::Undo => *changed |= self.undo(),
            Action::Redo => *changed |= self.redo(),
            Action::Copy => self.copy_result(),
            Action::Save => self.save_result(),
            Action::ResetZoom => self.fit = true,
            Action::ToggleLeft => self.show_left = !self.show_left,
            Action::ToggleRight => self.show_right = !self.show_right,
            Action::ShowOriginal => {}
        }
    }

}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [14.0 / 255.0, 15.0 / 255.0, 18.0 / 255.0, 1.0] // opaque graphite
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let settings_before = self.settings.clone();
        self.poll(&ctx);
        let mut changed = false;
        let mut actions = self.shortcut_actions(&ctx);
        self.handle_events(&ctx, &mut actions);
        for a in actions {
            self.run_action(a, &mut changed);
        }
        self.handle_scale_keys(&ctx);

        let top_pad = if cfg!(target_os = "macos") { 80 } else { 10 }; // room for the traffic lights
        egui::Panel::top("top")
            .frame(panel_frame().inner_margin(egui::Margin { left: top_pad, right: 12, top: 8, bottom: 8 }))
            .show(ui, |ui| {
                // empty bar area drags the window (the title bar is transparent)
                let bar = ui.max_rect().expand2(Vec2::new(90.0, 10.0));
                let drag = ui.interact(bar, egui::Id::NULL.with("bar_drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
                ui.horizontal(|ui| {
                    if ui.button("Открыть…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Изображения", &["png", "jpg", "jpeg", "webp", "heic", "bmp", "gif", "tif", "tiff"])
                            .pick_file()
                        {
                            self.open_path(p);
                        }
                    }
                    if ui.button("Вставить").on_hover_text("Cmd+V").clicked() {
                        self.paste_from_clipboard();
                    }
                    ui.separator();
                    let (cu, cr) = (self.history.can_undo(), self.history.can_redo());
                    let ul = self.settings.shortcut(Action::Undo).label();
                    let rl = self.settings.shortcut(Action::Redo).label();
                    if ui.add_enabled(cu, egui::Button::new("<").min_size(Vec2::new(26.0, 0.0))).on_hover_text(format!("Отменить ({ul})")).clicked() {
                        changed |= self.undo();
                    }
                    ui.label(egui::RichText::new(format!("{}/{}", self.history.idx + 1, self.history.stack.len())).color(TEXT_DIM));
                    if ui.add_enabled(cr, egui::Button::new(">").min_size(Vec2::new(26.0, 0.0))).on_hover_text(format!("Повторить ({rl}, Cmd+Y)")).clicked() {
                        changed |= self.redo();
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if toggle_switch(ui, &mut self.nearest).changed() {
                            self.upload(&ctx);
                        }
                        ui.label("Pixel");
                    });
                    if ui.button("Fit").clicked() {
                        self.fit = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // right-to-left: the right panel's button sits at the far edge
                        let tip = format!("Правая панель ({})", self.settings.shortcut(Action::ToggleRight).label());
                        if panel_toggle(ui, false, self.show_right, &tip).clicked() {
                            self.show_right = !self.show_right;
                        }
                        let tip = format!("Левая панель ({})", self.settings.shortcut(Action::ToggleLeft).label());
                        if panel_toggle(ui, true, self.show_left, &tip).clicked() {
                            self.show_left = !self.show_left;
                        }
                        if ui.button("Настройки").clicked() {
                            self.settings_open = true;
                        }
                        ui.add(egui::Label::new(egui::RichText::new(format!("{} — оригинал", self.settings.shortcut(Action::ShowOriginal).label())).small().color(TEXT_DIM)).truncate());
                    });
                });
            });
        if self.tools.ffmpeg.is_none() {
            egui::Panel::top("ffmpeg_banner")
                .frame(egui::Frame::new().fill(Color32::from_rgb(92, 40, 40)).inner_margin(egui::Margin::symmetric(12, 6)))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("ffmpeg не найден — без него приложение не работает. Установи: {}. Затем перезапусти MP3Glitch.", install_hint()))
                            .color(Color32::WHITE),
                    );
                });
        }
        egui::Panel::bottom("status").frame(panel_frame().inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.is_error {
                    ui.colored_label(Color32::from_rgb(240, 120, 120), &self.status);
                } else {
                    ui.label(&self.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy { ui.spinner(); }
                    if self.tex.is_some() {
                        ui.weak(format!("{} мс · {:.0}%", self.last_ms, self.zoom * 100.0));
                    }
                });
            });
        });
        // fixed-width side panels: not resizable, so their contents are never squeezed
        if self.show_left {
            egui::Panel::left("left").resizable(false).exact_size(LEFT_W).frame(panel_frame()).show(ui, |ui| changed |= self.left_panel(ui));
        }
        if self.show_right {
            egui::Panel::right("right").resizable(false).exact_size(RIGHT_W).frame(panel_frame()).show(ui, |ui| changed |= self.right_panel(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas(ui));

        if self.settings_open {
            self.settings_modal(&ctx);
        }

        // settings side effects
        if self.settings != settings_before {
            self.settings_dirty = true;
        }
        let dragging = ctx.input(|i| i.pointer.any_down());
        // UI scale: applied when no drag is in progress, so dragging the settings slider does not rescale the UI under the cursor
        if !dragging && (ctx.zoom_factor() - self.settings.ui_scale).abs() > 1e-3 {
            ctx.set_zoom_factor(self.settings.ui_scale);
        }

        // History gets one step per gesture: committed once edits stop (pointer released, wheel idle).
        if changed {
            self.hist_dirty = true;
            self.last_edit = Instant::now();
        }
        if self.hist_dirty && !dragging {
            let idle = self.last_edit.elapsed();
            let wait = std::time::Duration::from_millis(350);
            if idle >= wait {
                self.commit_history();
            } else {
                ctx.request_repaint_after(wait - idle);
            }
        }
        if self.settings_dirty && !dragging {
            if let Err(e) = self.settings.save() {
                self.error(format!("settings.json не сохранён: {e}"));
            }
            self.settings_dirty = false;
        }
        if changed {
            self.schedule();
        }
        if let Some(t) = self.debounce {
            let now = Instant::now();
            if now >= t {
                self.dispatch();
            } else {
                ctx.request_repaint_after(t - now);
            }
        }
        if self.busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
