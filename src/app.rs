use crate::*;

mod canvas;
mod modal;
mod panels;

/// Canvas tool that edits the active layer's mask.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MaskTool {
    Off,
    Rect,
    Lasso,
    Brush,
}

/// A mask gesture in progress (coordinates are normalized image coordinates).
pub enum MaskDrag {
    NewRect(Pos2),
    Move { start: [f32; 4], origin: Pos2 },
    /// Which edges move: left, top, right, bottom.
    Resize { start: [f32; 4], edges: [bool; 4] },
    Lasso(Vec<Pos2>),
    Brush(Pos2),
    /// Whole bitmap mask follows the pointer (`origin` = press point).
    MoveBitmap { start: Arc<Bitmap>, origin: Pos2 },
}

pub struct App {
    pub ctx: egui::Context,
    pub tools: Tools,
    pub layers: Layers,
    pub next_layer_id: u64,
    pub tool: MaskTool,
    pub mdrag: Option<MaskDrag>,
    pub brush_pct: u32,
    pub show_mask: bool,
    pub rand_open: bool,
    pub anim_open: bool,
    pub anim: Option<AnimJob>,
    /// Last finished export: file, frames, seconds.
    pub anim_done: Option<(PathBuf, usize, f32)>,
    /// Extra selected layers (ids); only meaningful while it contains the active layer.
    pub sel: std::collections::BTreeSet<u64>,
    pub sel_anchor: u64,
    /// The layer list was the last thing clicked: Cmd+C / Cmd+V act on layers instead of the picture.
    pub layers_focus: bool,
    pub layer_clip: Vec<Layer>,
    pub layers_dirty: bool,
    /// One-shot "Move mask" mode from the canvas menu.
    pub move_mask: bool,
    pub mask_tex: Option<(u64, Mask, bool, TextureHandle)>,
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
    pub scope: Option<Arc<Scope>>,
    pub busy: bool,
    /// Job generation counter (result ordering).
    pub job_gen: u64,
    /// Stage-1 keys (per layer) of the last job sent to the worker.
    pub sent_keys: Vec<(u64, DecKey)>,
    /// When set, a stage-1 change is waiting for the debounce to elapse before being sent.
    pub debounce: Option<Instant>,
    pub last_edit: Instant,
    pub rand_mode: RandMode,
    pub renaming: Option<(usize, String)>,
    pub rename_focus: bool,
    pub lrename: Option<(u64, String)>,
    pub lrename_focus: bool,
    pub nearest: bool,
    pub show_left: bool,
    pub show_right: bool,

    pub zoom: f32,
    pub offset: Vec2,
    pub fit: bool,
    pub compare: bool,
    pub compare_vertical: bool,
    pub compare_pos: f32,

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
        set_lang(settings.lang);
        apply_theme(&cc.egui_ctx, settings.theme.is_dark(cc.egui_ctx.system_theme()));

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
        let layers = Layers::single(0, Params::default());
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false); // Cmd +/-/0 are handled here (5% steps, saved)
        cc.egui_ctx.set_zoom_factor(settings.ui_scale);
        let mut app = App {
            ctx: cc.egui_ctx.clone(), tools, history: History::new(&layers, &presets), hist_dirty: false, layers, next_layer_id: 1, tool: MaskTool::Off, mdrag: None, brush_pct: 6, show_mask: true, rand_open: false, anim_open: false, anim: None, anim_done: None, sel: Default::default(), sel_anchor: 0, layers_focus: false, layer_clip: vec![], layers_dirty: false, move_mask: false, mask_tex: None, rng: Rng::new(), gen_id,
            cmd_tx, msg_tx, msg_rx, next_source_id: 1, src: None, src_name: String::new(), orig_tex: None, tex: None,
            shown_gen: 0, result: None, last_ms: 0, scope: None, busy: false, job_gen: 0, sent_keys: vec![], debounce: None,
            last_edit: Instant::now(), rand_mode: RandMode::Balanced, renaming: None, rename_focus: false, lrename: None, lrename_focus: false, nearest: false, show_left: true, show_right: true,
            zoom: 1.0, offset: Vec2::ZERO, fit: true, compare: false, compare_vertical: true, compare_pos: 0.5, presets, preset_name: String::new(), settings, settings_open: false,
            settings_dirty: false, capturing: None,
            status: tr(Tx::Hint).into(), is_error: false,
        };
        if app.tools.ffmpeg.is_some() && !missing.is_empty() {
            app.error(trf(Tx::NotFound, &[&missing.join(", "), &install_hint()]));
        } else if let Some(e) = perr {
            app.error(trf(Tx::PresetsParseErr, &[&e]));
        } else if let Some(e) = serr {
            app.error(e);
        }
        app
    }

    pub fn modal_open(&self) -> bool { self.settings_open || self.rand_open || self.anim_open }

    pub fn info(&mut self, s: impl Into<String>) { self.status = s.into(); self.is_error = false; }
    pub fn error(&mut self, s: impl Into<String>) { self.status = s.into(); self.is_error = true; }

    /// A parameter changed. Shift/crush-only edits go to the worker at once (stage 2, in-memory);
    /// codec/SoX edits wait `DEBOUNCE_MS` after the last change (stage 1: ffmpeg/sox).
    pub fn schedule(&mut self) {
        let Some(src) = &self.src else { return };
        self.last_edit = Instant::now();
        let keys = stage1_keys(src.id, &self.layers);
        if self.sent_keys != keys {
            self.debounce = Some(Instant::now() + std::time::Duration::from_millis(DEBOUNCE_MS));
            self.busy = true;
        } else if self.debounce.is_none() {
            self.dispatch();
        }
    }

    pub fn dispatch(&mut self) {
        let Some(src) = &self.src else { return };
        let keys = stage1_keys(src.id, &self.layers);
        if self.sent_keys != keys {
            self.gen_id.fetch_add(1, Ordering::SeqCst); // abandon an in-flight stage 1 for older settings
            self.sent_keys = keys;
        }
        self.debounce = None;
        self.job_gen += 1;
        self.busy = true;
        let s1_gen = self.gen_id.load(Ordering::SeqCst);
        let _ = self.cmd_tx.send(Cmd::Job(Job { gen: self.job_gen, s1_gen, layers: self.layers.list.iter().map(LayerJob::of).collect(), batch: false }));
    }

    // ── history ──

    pub fn src_ref(&self) -> Option<SrcRef> {
        self.src.as_ref().map(|s| SrcRef { src: s.clone(), name: self.src_name.clone() })
    }

    pub fn commit_history(&mut self) {
        let sr = self.src_ref();
        self.history.commit(&self.layers, &self.presets, sr);
        self.hist_dirty = false;
    }

    /// Make `s` the current photo: fresh textures, worker source, no result yet. The caller dispatches/schedules a render.
    fn install_source(&mut self, s: Arc<Source>, name: String) {
        self.gen_id.fetch_add(1, Ordering::SeqCst);
        self.src_name = name;
        self.src = Some(s.clone());
        self.result = None;
        self.tex = None;
        self.sent_keys.clear();
        self.mdrag = None;
        self.debounce = None;
        self.job_gen += 1;
        self.shown_gen = self.job_gen; // results of the previous image are older than this
        self.fit = true;
        let o = self.texture_opts();
        self.orig_tex = Some(self.ctx.load_texture("orig", rgb_to_color(&s.full), o));
        let _ = self.cmd_tx.send(Cmd::Source(s));
    }

    fn apply_snap(&mut self, snap: Snap) {
        if let Some(sr) = snap.src {
            if self.src.as_ref().map(|s| s.id) != Some(sr.src.id) {
                let msg = trf(Tx::ImageRestored, &[&sr.name]);
                self.install_source(sr.src, sr.name);
                self.info(msg);
            }
        }
        self.mdrag = None;
        let old = std::mem::replace(&mut self.layers, snap.layers);
        for l in &mut self.layers.list {
            if let Some(o) = old.list.iter().find(|o| o.id == l.id) {
                l.locks = o.locks; // locks are not part of an undo step
            }
        }
        if snap.presets != self.presets {
            self.presets = snap.presets;
            if let Err(e) = write_presets(&self.presets) {
                self.error(trf(Tx::PresetsSaveErr, &[&e]));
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
        self.info(trf(Tx::Loading, &[&name]));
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
        self.info(tr(Tx::ReadingClipboard));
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
                    Some(img) => Msg::Loaded(Arc::new(make_source(id, img)), tr(Tx::ClipboardName).into()),
                    None => Msg::LoadFailed(tr(Tx::ClipboardEmpty).into()),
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
                    if self.hist_dirty { self.commit_history(); } // pending edits belong to the old photo
                    let first = self.src.is_none();
                    let (w, h) = (s.full.w, s.full.h);
                    self.install_source(s, name);
                    if first {
                        if let Some(sr) = self.src_ref() { self.history.adopt_first_source(&sr); }
                    } else {
                        self.commit_history(); // replacing a photo is an undo step
                    }
                    self.info(format!("{}: {}×{}", self.src_name, w, h));
                    self.dispatch();
                }
                Msg::LoadFailed(e) => self.error(e),
                Msg::Done { gen, img, ms, scope } => {
                    if gen < self.shown_gen { continue; }
                    let o = self.texture_opts();
                    let ci = rgb_to_color(&img);
                    match &mut self.tex {
                        Some(t) => t.set(ci, o),
                        None => self.tex = Some(ctx.load_texture("glitch", ci, o)),
                    }
                    self.shown_gen = gen;
                    self.last_ms = ms;
                    self.scope = Some(scope);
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

    /// Start the GIF / MP4 export of the current layer stack.
    pub fn start_anim(&mut self) {
        let Some(src) = self.src.clone() else { return self.error(tr(Tx::NoImage)) };
        if self.anim.is_some() {
            return;
        }
        self.anim_done = None;
        self.anim = Some(spawn(self.tools.clone(), src, self.layers.list.clone(), self.settings.anim, self.settings.save_path(), self.ctx.clone()));
    }

    fn poll_anim(&mut self) {
        let Some(job) = &self.anim else { return };
        let Ok(m) = job.rx.try_recv() else {
            self.ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        };
        let (frames, secs) = (job.total, job.started.elapsed().as_secs_f32());
        self.anim = None;
        match m {
            AnimMsg::Done(p) => {
                self.info(trf(Tx::AnimSaved, &[&p.display()]));
                if self.settings.anim.open_when_done {
                    open_external(&p, false);
                }
                self.anim_done = Some((p, frames, secs));
            }
            AnimMsg::Failed(e) => self.error(trf(Tx::AnimFailed, &[&e])),
            AnimMsg::Cancelled => self.info(tr(Tx::AnimCancelled)),
        }
    }

    pub fn current_full(&self) -> Option<Arc<Rgb>> {
        let (g, r) = self.result.as_ref()?;
        (*g == self.job_gen && self.debounce.is_none()).then(|| r.clone())
    }

    pub fn copy_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error(tr(Tx::StillRendering));
        };
        let rgba: Vec<u8> = r.data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let res = arboard::Clipboard::new().and_then(|mut c| {
            c.set_image(arboard::ImageData { width: r.w as usize, height: r.h as usize, bytes: rgba.into() })
        });
        match res {
            Ok(()) => self.info(tr(Tx::Copied)),
            Err(e) => self.error(trf(Tx::ClipboardErr, &[&e])),
        }
    }

    pub fn save_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error(tr(Tx::StillRendering));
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
            Ok(()) => self.info(trf(Tx::Saved, &[&path.display()])),
            Err(e) => self.error(trf(Tx::SaveFailed, &[&e])),
        }
    }

    pub fn handle_events(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let (dropped, events) = ctx.input(|i| (i.raw.dropped_files.clone(), i.events.clone()));
        if self.modal_open() {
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
                    if self.layers_focus && !self.layer_clip.is_empty() {
                        self.paste_layers();
                    } else {
                        self.paste_from_clipboard();
                    }
                }
                // winit turns Cmd+C into Event::Copy (no key event), so the default Copy binding arrives here
                egui::Event::Copy if !typing && self.layers_focus && copy_is_cmd_c => self.copy_layers(),
                egui::Event::Copy if !typing && copy_is_cmd_c => actions.push(Action::Copy),
                egui::Event::Key { key: Key::Backspace | Key::Delete, pressed: true, modifiers, .. } if !typing && !modifiers.command => {
                    let idx = self.selected_idx();
                    self.delete_layers(&idx);
                }
                egui::Event::Key { key: Key::D, pressed: true, modifiers, .. } if !typing && modifiers.command && !modifiers.shift => {
                    let idx = self.selected_idx();
                    self.dup_layers(&idx);
                }
                _ => {}
            }
        }
    }

    /// Configurable keyboard shortcuts (hold-type `ShowOriginal` is handled by the canvas).
    pub fn shortcut_actions(&self, ctx: &egui::Context) -> Vec<Action> {
        if self.modal_open() || ctx.egui_wants_keyboard_input() {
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
        self.info(trf(Tx::UiScaleMsg, &[&format!("{:.0}", new * 100.0)]));
    }

    pub fn new_layer_id(&mut self) -> u64 {
        self.next_layer_id += 1;
        self.next_layer_id - 1
    }

    /// Randomize the active layer (respecting its locks); with Zones on, also replace the earlier random zones
    /// by 1–4 fresh layers with rectangular masks.
    pub fn randomize_now(&mut self) {
        let mode = self.rand_mode;
        let cfg = self.settings.rand;
        if !cfg.zones {
            let l = self.layers.cur_mut();
            randomize(&mut l.params, l.locks, &mut self.rng, mode, &cfg.custom);
            return;
        }
        if self.layers.list.iter().all(|l| l.auto) {
            self.layers.list[0].auto = false;
        }
        let target = if self.layers.cur().auto {
            self.layers.list.iter().position(|l| !l.auto).unwrap_or(0)
        } else {
            self.layers.active
        };
        let tid = self.layers.list[target].id;
        self.layers.list.retain(|l| !l.auto);
        self.layers.active = self.layers.list.iter().position(|l| l.id == tid).unwrap_or(0);
        let l = self.layers.cur_mut();
        randomize(&mut l.params, l.locks, &mut self.rng, mode, &cfg.custom);
        let dims = self.src.as_ref().map_or((1024, 768), |s| (s.full.w, s.full.h));
        let mut zones = random_zones(&mut self.rng, mode, &cfg, dims, &mut self.next_layer_id, &|i| format!("{} {i}", tr(Tx::ZoneWord)));
        zones.truncate(MAX_LAYERS.saturating_sub(self.layers.list.len()));
        self.layers.list.extend(zones);
    }

    pub fn run_action(&mut self, a: Action, changed: &mut bool) {
        match a {
            Action::Randomize => {
                self.randomize_now();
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
        let c = pal().bg;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let settings_before = self.settings.clone();
        set_lang(self.settings.lang);
        SCROLL_NEEDS_MOD.store(self.settings.scroll_needs_mod, Ordering::Relaxed);
        let dark = self.settings.theme.is_dark(ctx.system_theme());
        if dark != pal().dark {
            apply_theme(&ctx, dark);
        }
        self.poll(&ctx);
        self.poll_anim();
        let mut changed = false;
        let mut actions = self.shortcut_actions(&ctx);
        self.handle_events(&ctx, &mut actions);
        changed |= std::mem::take(&mut self.layers_dirty);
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
                    if ui.button(tr(Tx::Open)).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter(tr(Tx::ImageFilter), &["png", "jpg", "jpeg", "webp", "heic", "bmp", "gif", "tif", "tiff"])
                            .pick_file()
                        {
                            self.open_path(p);
                        }
                    }
                    if ui.button(tr(Tx::Paste)).on_hover_text(if cfg!(target_os = "macos") { "Cmd+V" } else { "Ctrl+V" }).clicked() {
                        self.paste_from_clipboard();
                    }
                    ui.separator();
                    let (cu, cr) = (self.history.can_undo(), self.history.can_redo());
                    let ul = self.settings.shortcut(Action::Undo).label();
                    let rl = self.settings.shortcut(Action::Redo).label();
                    if ui.add_enabled_ui(cu, |ui| icon_button(ui, Icon::Undo, &trf(Tx::UndoTip, &[&ul]), false)).inner.clicked() {
                        changed |= self.undo();
                    }
                    ui.label(egui::RichText::new(format!("{}/{}", self.history.idx + 1, self.history.stack.len())).monospace().color(pal().text_dim));
                    if ui.add_enabled_ui(cr, |ui| icon_button(ui, Icon::Redo, &trf(Tx::RedoTip, &[&rl]), false)).inner.clicked() {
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
                    ui.separator();
                    ui.horizontal(|ui| {
                        toggle_switch(ui, &mut self.compare).on_hover_text(tr(Tx::CompareTip));
                        ui.label(tr(Tx::BeforeAfter));
                        if self.compare {
                            let (ic, tip) = if self.compare_vertical { (Icon::SplitV, tr(Tx::WipeVertical)) } else { (Icon::SplitH, tr(Tx::WipeHorizontal)) };
                            if icon_button(ui, ic, tip, false).clicked() {
                                self.compare_vertical = !self.compare_vertical;
                            }
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // right-to-left: the right panel's button sits at the far edge
                        let tip = trf(Tx::RightPanelTip, &[&self.settings.shortcut(Action::ToggleRight).label()]);
                        if panel_toggle(ui, false, self.show_right, &tip).clicked() {
                            self.show_right = !self.show_right;
                        }
                        let tip = trf(Tx::LeftPanelTip, &[&self.settings.shortcut(Action::ToggleLeft).label()]);
                        if panel_toggle(ui, true, self.show_left, &tip).clicked() {
                            self.show_left = !self.show_left;
                        }
                        if icon_button(ui, Icon::Gear, tr(Tx::SettingsBtn), self.settings_open).clicked() {
                            self.settings_open = true;
                        }
                        ui.add(egui::Label::new(egui::RichText::new(trf(Tx::OriginalHint, &[&self.settings.shortcut(Action::ShowOriginal).label()])).small().color(pal().text_dim)).truncate());
                    });
                });
            });
        if self.tools.ffmpeg.is_none() {
            egui::Panel::top("ffmpeg_banner")
                .frame(egui::Frame::new().fill(pal().banner).inner_margin(egui::Margin::symmetric(12, 6)))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(trf(Tx::FfmpegBanner, &[&install_hint()]))
                            .color(Color32::WHITE),
                    );
                });
        }
        egui::Panel::bottom("status").frame(panel_frame().inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.is_error {
                    ui.colored_label(pal().error, &self.status);
                } else {
                    ui.label(&self.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy { ui.spinner(); }
                    if self.tex.is_some() {
                        ui.label(egui::RichText::new(trf(Tx::MsZoom, &[&self.last_ms, &format!("{:.0}", self.zoom * 100.0)])).monospace().color(pal().text_dim));
                    }
                });
            });
        });
        // side panels: draggable edge, hard min/max so the content never gets squeezed; width persists in settings
        if self.show_left {
            let r = egui::Panel::left("left")
                .resizable(true)
                .default_size(self.settings.left_w)
                .size_range(LEFT_MIN..=LEFT_MAX)
                .frame(panel_frame())
                .show(ui, |ui| changed |= self.left_panel(ui));
            self.settings.left_w = r.response.rect.width().round().clamp(LEFT_MIN, LEFT_MAX);
        }
        if self.show_right {
            let r = egui::Panel::right("right")
                .resizable(true)
                .default_size(self.settings.right_w)
                .size_range(RIGHT_MIN..=RIGHT_MAX)
                .frame(panel_frame())
                .show(ui, |ui| changed |= self.right_panel(ui));
            self.settings.right_w = r.response.rect.width().round().clamp(RIGHT_MIN, RIGHT_MAX);
        }
        changed |= egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas(ui)).inner;

        if self.settings_open {
            self.settings_modal(&ctx);
        } else if self.rand_open {
            self.rand_modal(&ctx);
        } else if self.anim_open {
            self.anim_modal(&ctx);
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
                self.error(trf(Tx::SettingsSaveErr, &[&e]));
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
