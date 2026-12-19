//! Editor model and scheduling. No window system, texture or widget types.
use crate::*;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}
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
    NewRect(Point),
    Move {
        start: [f32; 4],
        origin: Point,
    },
    /// Which edges move: left, top, right, bottom.
    Resize {
        start: [f32; 4],
        edges: [bool; 4],
    },
    Lasso(Vec<Point>),
    Brush(Point),
    /// Whole bitmap mask follows the pointer (`origin` = press point).
    MoveBitmap {
        start: Arc<Bitmap>,
        origin: Point,
    },
}

pub struct Editor {
    pub wake: Wake,
    pub writes: Writes,
    pub loading: bool,
    queued_load: Option<Option<PathBuf>>,
    pub query: String,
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
    pub shown_gen: u64,
    pub pixels: Option<Vec<u8>>,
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

    pub fit: bool,
    pub compare: bool,
    pub compare_vertical: bool,
    pub compare_pos: f32,

    pub presets: Arc<Vec<Preset>>,
    pub preset_name: String,
    pub settings: Settings,
    pub settings_open: bool,
    pub settings_dirty: bool,
    pub capturing: Option<Action>,
    pub status: String,
    pub is_error: bool,
}
impl Editor {
    pub fn new(wake: Wake) -> Self {
        let (settings, serr) = Settings::load();
        let (presets, perr) = match load_presets() {
            Ok(p) => (p, None),
            Err(e) => (vec![], Some(e)),
        };
        let mut app = Self::with_inputs(wake, settings, Tools::detect(), presets);
        if app.tools.ffmpeg.is_some() && !app.tools.missing().is_empty() {
            app.error(trf(Tx::NotFound, &[&app.tools.missing().join(", "), &install_hint()]));
        } else if let Some(e) = perr {
            app.error(trf(Tx::PresetsParseErr, &[&e]));
        } else if let Some(e) = serr {
            app.error(e);
        }
        app
    }
    pub(crate) fn with_inputs(wake: Wake, settings: Settings, tools: Tools, presets: Vec<Preset>) -> Self {
        set_lang(settings.lang);
        let gen_id = Arc::new(AtomicU64::new(0));
        let (cmd_tx, cmd_rx) = channel();
        let (msg_tx, msg_rx) = channel();
        {
            let (tx, w, g, t) = (msg_tx.clone(), wake.clone(), gen_id.clone(), tools.clone());
            std::thread::spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    worker(cmd_rx, tx.clone(), w.clone(), g, t)
                }))
                .is_err()
                {
                    let _ = tx.send(Msg::WorkerFailed(tr(Tx::WorkerStopped).into()));
                    w();
                }
            });
        }
        let layers = Layers::single(0, Params::default());
        let presets = Arc::new(presets);
        Editor {
            writes: Writes::new(wake.clone()),
            wake,
            loading: false,
            queued_load: None,
            query: String::new(),
            tools,
            history: History::new(&layers, &presets),
            hist_dirty: false,
            layers,
            next_layer_id: 1,
            tool: MaskTool::Off,
            mdrag: None,
            brush_pct: 6,
            show_mask: true,
            rand_open: false,
            anim_open: false,
            anim: None,
            anim_done: None,
            sel: Default::default(),
            sel_anchor: 0,
            layers_focus: false,
            layer_clip: vec![],
            layers_dirty: false,
            move_mask: false,
            rng: Rng::new(),
            gen_id,
            cmd_tx,
            msg_tx,
            msg_rx,
            next_source_id: 1,
            src: None,
            src_name: String::new(),
            shown_gen: 0,
            pixels: None,
            result: None,
            last_ms: 0,
            scope: None,
            busy: false,
            job_gen: 0,
            sent_keys: vec![],
            debounce: None,
            last_edit: Instant::now(),
            rand_mode: RandMode::Balanced,
            renaming: None,
            rename_focus: false,
            lrename: None,
            lrename_focus: false,
            nearest: false,
            show_left: true,
            show_right: true,
            fit: true,
            compare: false,
            compare_vertical: true,
            compare_pos: 0.5,
            presets,
            preset_name: String::new(),
            settings,
            settings_open: false,
            settings_dirty: false,
            capturing: None,
            status: tr(Tx::Hint).into(),
            is_error: false,
        }
    }

    pub fn modal_open(&self) -> bool {
        self.settings_open || self.rand_open || self.anim_open
    }

    pub fn info(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.is_error = false;
    }
    pub fn error(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.is_error = true;
    }

    /// A parameter changed. Shift/crush-only edits go to the worker at once (stage 2, in-memory);
    /// codec/SoX edits wait `DEBOUNCE_MS` after the last change (stage 1: ffmpeg/sox).
    pub fn schedule(&mut self) {
        let Some(src) = &self.src else { return };
        self.last_edit = Instant::now();
        let keys = stage1_keys(src.id, &self.layers);
        if self.sent_keys != keys {
            self.debounce = Some(Instant::now() + std::time::Duration::from_millis(DEBOUNCE_MS));
            self.busy = true;
        } else {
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
        if self
            .cmd_tx
            .send(Cmd::Job(Job {
                gen: self.job_gen,
                s1_gen,
                layers: self.layers.list.iter().map(LayerJob::of).collect(),
                batch: false,
            }))
            .is_err()
        {
            self.busy = false;
            self.error(tr(Tx::WorkerStopped));
        }
    }

    // ── history ──

    pub fn src_ref(&self) -> Option<SrcRef> {
        self.src.as_ref().map(|s| SrcRef {
            src: s.clone(),
            name: self.src_name.clone(),
        })
    }

    pub fn commit_history(&mut self) {
        let sr = self.src_ref();
        self.history.commit(&self.layers, &self.presets, sr);
        self.hist_dirty = false;
    }

    /// Make `s` the current photo: worker source, no result yet. The caller dispatches/schedules a render.
    fn install_source(&mut self, s: Arc<Source>, name: String) {
        self.gen_id.fetch_add(1, Ordering::SeqCst);
        self.src_name = name;
        self.src = Some(s.clone());
        self.result = None;
        self.pixels = None;
        self.scope = None;
        self.move_mask = false;
        self.sent_keys.clear();
        self.mdrag = None;
        self.debounce = None;
        self.job_gen += 1;
        self.shown_gen = self.job_gen; // results of the previous image are older than this
        self.fit = true;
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
        self.sel.clear();
        self.move_mask = false;
        self.lrename = None;
        let old = std::mem::replace(&mut self.layers, snap.layers);
        for l in &mut self.layers.list {
            if let Some(o) = old.list.iter().find(|o| o.id == l.id) {
                l.locks = o.locks; // locks are not part of an undo step
            }
        }
        if snap.presets != self.presets {
            self.presets = snap.presets;
            self.write(WriteJob::Presets(self.presets.clone(), String::new()));
            self.renaming = None;
        }
    }

    pub fn undo(&mut self) -> bool {
        if self.hist_dirty {
            self.commit_history();
        }
        match self.history.undo() {
            Some(sn) => {
                self.apply_snap(sn);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.hist_dirty {
            self.commit_history();
        }
        match self.history.redo() {
            Some(sn) => {
                self.apply_snap(sn);
                true
            }
            None => false,
        }
    }

    pub fn open_path(&mut self, path: PathBuf) {
        self.load(Some(path));
    }
    pub fn paste_from_clipboard(&mut self) {
        self.load(None);
    }
    fn load(&mut self, path: Option<PathBuf>) {
        self.next_source_id += 1;
        self.info(match &path {
            Some(path) => trf(Tx::Loading, &[&path.display()]),
            None => tr(Tx::ReadingClipboard).into(),
        });
        // At most one decoder and a replaceable request, even during a burst of drops.
        if self.loading {
            self.queued_load = Some(path);
        } else {
            self.start_load(path);
        }
    }
    fn start_load(&mut self, path: Option<PathBuf>) {
        self.loading = true;
        let id = self.next_source_id - 1;
        let (tools, tx, wake) = (self.tools.clone(), self.msg_tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let msg = std::panic::catch_unwind(|| match path.or_else(clipboard_file) {
                Some(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    match load_source(id, &path, &tools) {
                        Ok(s) => Msg::Loaded(Arc::new(s), name),
                        Err(e) => Msg::LoadFailed(id, e),
                    }
                }
                None => match clipboard_image() {
                    Some(img) => Msg::Loaded(Arc::new(make_source(id, img)), tr(Tx::ClipboardName).into()),
                    None => Msg::LoadFailed(id, tr(Tx::ClipboardEmpty).into()),
                },
            })
            .unwrap_or_else(|_| Msg::LoadFailed(id, tr(Tx::WorkerStopped).into()));
            let _ = tx.send(msg);
            wake();
        });
    }
    pub fn poll(&mut self) {
        while let Some(res) = self.writes.poll() {
            match res {
                Ok(WriteResult::Imported(p)) => {
                    self.install_preset(p);
                }
                Ok(WriteResult::Message(msg)) if !msg.is_empty() => self.info(msg),
                Err(e) => self.error(e),
                _ => {}
            }
        }
        self.poll_anim();
        while let Ok(m) = self.msg_rx.try_recv() {
            if matches!(m, Msg::Loaded(..) | Msg::LoadFailed(..)) {
                if let Some(path) = self.queued_load.take() {
                    self.start_load(path);
                    continue;
                }
            }
            match m {
                Msg::Loaded(s, name) => {
                    if s.id != self.next_source_id - 1 {
                        continue;
                    }
                    self.loading = false;
                    if self.hist_dirty {
                        self.commit_history();
                    } // pending edits belong to the old photo
                    let first = self.src.is_none();
                    let (w, h) = (s.full.w, s.full.h);
                    self.install_source(s, name);
                    if first {
                        if let Some(sr) = self.src_ref() {
                            self.history.adopt_first_source(&sr);
                        }
                    } else {
                        self.commit_history(); // replacing a photo is an undo step
                    }
                    self.info(format!("{}: {}×{}", self.src_name, w, h));
                    self.dispatch();
                }
                Msg::LoadFailed(id, e) => {
                    if id == self.next_source_id - 1 {
                        self.loading = false;
                        self.error(e);
                    }
                }
                Msg::WorkerFailed(e) => {
                    self.busy = false;
                    self.job_gen += 1;
                    self.debounce = None;
                    self.error(e);
                }
                Msg::Done {
                    gen,
                    img,
                    ms,
                    scope,
                    pixels,
                } => {
                    if gen < self.shown_gen {
                        continue;
                    }
                    self.shown_gen = gen;
                    self.last_ms = ms;
                    self.scope = Some(scope);
                    self.result = Some((gen, img));
                    self.pixels = Some(pixels);
                    if gen == self.job_gen && self.debounce.is_none() {
                        self.busy = false;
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
        let Some(src) = self.src.clone() else {
            return self.error(tr(Tx::NoImage));
        };
        if self.anim.is_some() {
            return;
        }
        self.anim_done = None;
        self.anim = Some(spawn(
            self.tools.clone(),
            src,
            self.layers.list.clone(),
            self.settings.anim,
            self.settings.save_path(),
            self.wake.clone(),
        ));
    }

    fn poll_anim(&mut self) {
        let Some(job) = &self.anim else { return };
        let m = match job.rx.try_recv() {
            Ok(m) => m,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => AnimMsg::Failed(tr(Tx::WorkerStopped).into()),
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
        (*g == self.job_gen && !self.busy && self.debounce.is_none() && !self.layers_dirty).then(|| r.clone())
    }

    pub fn write(&mut self, job: WriteJob) {
        if let Err(e) = self.writes.submit(job) {
            self.error(e);
        }
    }
    pub fn copy_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error(tr(Tx::StillRendering));
        };
        self.write(WriteJob::Copy(r));
    }
    pub fn save_result(&mut self) {
        let Some(r) = self.current_full() else {
            return self.error(tr(Tx::StillRendering));
        };
        self.info(tr(Tx::Saving));
        self.write(WriteJob::Save(r, self.settings.clone()));
    }
    /// Next deadline for debounce, history or worker progress; a quiet editor sleeps.
    pub fn tick(&mut self, changed: bool, dragging: bool) -> Option<Duration> {
        if changed || self.layers_dirty {
            self.layers_dirty = false;
            self.hist_dirty = true;
            self.last_edit = Instant::now();
            self.schedule();
        }
        let mut delay = None;
        if !dragging && self.hist_dirty {
            let wait = Duration::from_millis(350).saturating_sub(self.last_edit.elapsed());
            if wait.is_zero() {
                self.commit_history();
            } else {
                delay = Some(wait);
            }
        }
        if let Some(t) = self.debounce {
            let wait = t.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                self.dispatch();
            } else {
                delay = Some(wait.min(delay.unwrap_or(wait)));
            }
        }
        if !dragging && self.settings_dirty {
            self.settings_dirty = false;
            self.write(WriteJob::Settings(self.settings.clone()));
        }
        if self.anim.is_some() || self.writes.pending > 0 || self.busy || self.loading {
            let wait = Duration::from_millis(100);
            delay = Some(wait.min(delay.unwrap_or(wait)));
        }
        delay
    }
    pub fn new_layer_id(&mut self) -> u64 {
        self.next_layer_id += 1;
        self.next_layer_id - 1
    }

    /// Randomize the active layer (respecting its locks); with Zones on, also replace the earlier random zones
    /// with fresh masks and per-zone parameters.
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
        let mut zones = random_zones(&mut self.rng, mode, &cfg, dims, &mut self.next_layer_id, &|i| {
            format!("{} {i}", tr(Tx::ZoneWord))
        });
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

    /// Replace the layer stack (preset / import); locks stay with the layer in the same slot.
    pub fn set_layers(&mut self, mut new: Layers) {
        for (n, o) in new.list.iter_mut().zip(&self.layers.list) {
            n.locks = o.locks;
        }
        self.layers = new;
        self.move_mask = false;
        self.sel.clear();
        self.lrename = None;
        self.mdrag = None;
    }

    pub(crate) fn dup_layer(&mut self, i: usize) {
        if self.layers.list.len() >= MAX_LAYERS || i >= self.layers.list.len() {
            return;
        }
        self.layers.active = i;
        let mut c = self.layers.list[i].clone();
        c.id = self.new_layer_id();
        c.name = copy_name(&|n| self.layers.list.iter().any(|l| l.name == n), &c.name);
        c.auto = false;
        self.layers.insert_above(c);
    }

    /// Indices (ascending) of the selected layers; just the active one outside multi-select.
    pub(crate) fn selected_idx(&self) -> Vec<usize> {
        let aid = self.layers.cur().id;
        if self.sel.contains(&aid) {
            (0..self.layers.list.len())
                .filter(|i| self.sel.contains(&self.layers.list[*i].id))
                .collect()
        } else {
            vec![self.layers.active.min(self.layers.list.len() - 1)]
        }
    }

    pub(crate) fn delete_layers(&mut self, idx: &[usize]) {
        let n = self.layers.list.len();
        // at least one layer always stays: the lowest selected one
        let del: Vec<usize> = idx
            .iter()
            .copied()
            .filter(|i| *i < n)
            .skip(if idx.len() >= n { 1 } else { 0 })
            .collect();
        let Some(&lo) = del.first() else { return };
        for i in del.iter().rev() {
            self.layers.list.remove(*i);
        }
        self.layers.active = lo.min(self.layers.list.len() - 1);
        self.sel.clear();
        self.mdrag = None;
        self.layers_dirty = true;
    }

    /// Insert clones of `src` (fresh ids) above slot `at`; the copies become the selection.
    fn insert_copies(&mut self, src: Vec<Layer>, mut at: usize, rename: bool) -> usize {
        let room = MAX_LAYERS.saturating_sub(self.layers.list.len());
        let mut ids = vec![];
        for mut c in src.into_iter().take(room) {
            c.id = self.new_layer_id();
            if rename || self.layers.list.iter().any(|l| l.name == c.name) {
                c.name = copy_name(&|n| self.layers.list.iter().any(|l| l.name == n), &c.name);
            }
            c.auto = false;
            ids.push(c.id);
            self.layers.list.insert(at, c);
            at += 1;
        }
        if let Some(last) = at.checked_sub(1).filter(|_| !ids.is_empty()) {
            self.layers.active = last;
            self.sel = if ids.len() > 1 {
                ids.iter().copied().collect()
            } else {
                Default::default()
            };
            self.layers_dirty = true;
        }
        ids.len()
    }

    pub(crate) fn dup_layers(&mut self, idx: &[usize]) {
        let src: Vec<Layer> = idx.iter().filter_map(|i| self.layers.list.get(*i).cloned()).collect();
        let Some(top) = idx.iter().max().copied() else { return };
        self.insert_copies(src, top + 1, true);
    }

    pub(crate) fn copy_layers(&mut self) {
        self.layer_clip = self
            .selected_idx()
            .iter()
            .map(|i| self.layers.list[*i].clone())
            .collect();
        self.info(trf(Tx::LayersCopied, &[&self.layer_clip.len()]));
    }

    pub(crate) fn paste_layers(&mut self) {
        let at = self.layers.active + 1;
        let n = self.insert_copies(self.layer_clip.clone(), at.min(self.layers.list.len()), false);
        self.info(trf(Tx::LayersPasted, &[&n]));
    }

    pub fn select(&mut self, i: usize, command: bool, shift: bool) {
        let act = self.layers.active;
        let cur_id = self.layers.cur().id;
        self.layers_focus = true;
        let id = self.layers.list[i].id;
        if command {
            // toggle this layer in the selection
            let mut set = if self.sel.is_empty() {
                std::iter::once(cur_id).collect()
            } else {
                self.sel.clone()
            };
            if set.contains(&id) {
                if set.len() > 1 {
                    set.remove(&id);
                    if id == cur_id {
                        if let Some(k) = (0..self.layers.list.len())
                            .rev()
                            .find(|k| set.contains(&self.layers.list[*k].id))
                        {
                            self.layers.active = k;
                        }
                    }
                }
            } else {
                set.insert(id);
                self.layers.active = i;
            }
            self.sel = set;
            self.sel_anchor = id;
        } else if shift {
            let a = self
                .layers
                .list
                .iter()
                .position(|l| l.id == self.sel_anchor)
                .unwrap_or(act);
            let (lo, hi) = (a.min(i), a.max(i));
            self.sel = self.layers.list[lo..=hi].iter().map(|l| l.id).collect();
            self.layers.active = i;
        } else {
            self.sel.clear();
            self.layers.active = i;
            self.sel_anchor = id;
        }
        self.mdrag = None;
        self.move_mask = false;
    }
    /// Snapshot immediately; acknowledge the operation only after the atomic write succeeds.
    pub fn mutate_presets(&mut self, message: String, f: impl FnOnce(&mut Vec<Preset>, &Layers)) -> Result<(), String> {
        if self.hist_dirty {
            self.commit_history();
        }
        let mut np = (*self.presets).clone();
        f(&mut np, &self.layers);
        let np = Arc::new(np);
        self.writes.submit(WriteJob::Presets(np.clone(), message))?;
        self.presets = np;
        self.commit_history();
        Ok(())
    }

    pub fn apply_preset_act(&mut self, act: PresetAct) {
        let res = match act {
            PresetAct::Overwrite(i) => {
                let name = self.presets[i].name.clone();
                self.preset_name = name.clone();
                self.mutate_presets(trf(Tx::PresetOverwritten, &[&name]), |all, p| {
                    let mut n = Preset::from_layers(&name, p);
                    n.extra = std::mem::take(&mut all[i].extra);
                    all[i] = n;
                })
            }
            PresetAct::Rename(i, new) => {
                let new = new.trim().to_string();
                let old = self.presets[i].name.clone();
                if new.is_empty() || new == old {
                    return;
                }
                if self.presets.iter().any(|p| p.name == new) {
                    return self.error(trf(Tx::PresetExists, &[&new]));
                }
                if self.preset_name == old {
                    self.preset_name = new.clone();
                }
                let n2 = new.clone();
                self.mutate_presets(trf(Tx::PresetRenamed, &[&old, &new]), |all, _| all[i].name = n2)
            }
            PresetAct::Duplicate(i) => {
                let mut c = self.presets[i].clone();
                c.name = copy_name(&|n| self.presets.iter().any(|p| p.name == n), &c.name);
                let name = c.name.clone();
                self.mutate_presets(trf(Tx::PresetCreated, &[&name]), |all, _| all.insert(i + 1, c))
            }
            PresetAct::CopyJson(i) => {
                self.write(WriteJob::Json(self.presets[i].clone()));
                return;
            }
            PresetAct::Delete(i) => {
                let name = self.presets[i].name.clone();
                self.mutate_presets(trf(Tx::PresetDeleted, &[&name]), |all, _| {
                    all.remove(i);
                })
            }
        };
        if let Err(e) = res {
            self.error(trf(Tx::PresetErr, &[&e]));
        }
    }

    fn install_preset(&mut self, mut pr: Preset) {
        if pr.name.trim().is_empty() {
            pr.name = "Imported".into();
        }
        pr.name = unique_name(&self.presets, pr.name.trim());
        if self.hist_dirty {
            self.commit_history();
        }
        let mut np = (*self.presets).clone();
        np.push(pr.clone());
        let np = Arc::new(np);
        if let Err(e) = self
            .writes
            .submit(WriteJob::Presets(np.clone(), trf(Tx::PresetImported, &[&pr.name])))
        {
            self.error(trf(Tx::PresetNotSaved, &[&e]));
            return;
        }
        self.presets = np;
        if pr.is_single() {
            self.layers.cur_mut().params = pr.p.to_params();
        } else {
            let nl = pr.to_layers(&mut self.next_layer_id);
            self.set_layers(nl);
        }
        self.preset_name = pr.name.clone();
        self.commit_history();
        self.schedule();
    }

    pub fn pick_preset(&mut self, i: usize, replace: bool) {
        let Some(p) = self.presets.get(i) else { return };
        self.preset_name = p.name.clone();
        if !replace && p.is_single() {
            self.layers.cur_mut().params = p.p.to_params();
        } else {
            let ls = p.to_layers(&mut self.next_layer_id);
            self.set_layers(ls);
        }
    }
}
pub enum PresetAct {
    Overwrite(usize),
    Rename(usize, String),
    Duplicate(usize),
    CopyJson(usize),
    Delete(usize),
}
impl Editor {
    /// Does this layer's mask contain the normalized point? Layers without a (non-inverted) shape never claim a click.
    pub fn layer_covers(l: &Layer, n: Point) -> bool {
        if !l.visible || n.x < 0.0 || n.y < 0.0 || n.x > 1.0 || n.y > 1.0 {
            return false;
        }
        let inside = match &l.mask.shape {
            Shape::Full => return false,
            Shape::Rect(r) => n.x >= r[0] && n.x <= r[2] && n.y >= r[1] && n.y <= r[3],
            Shape::Bitmap(b) => {
                let (x, y) = (
                    ((n.x * b.w as f32) as u32).min(b.w - 1),
                    ((n.y * b.h as f32) as u32).min(b.h - 1),
                );
                b.data[(y * b.w + x) as usize] >= 128
            }
        };
        inside != l.mask.invert
    }

    /// Topmost visible zone under the point.
    pub fn layer_at(&self, n: Point) -> Option<usize> {
        self.layers.list.iter().rposition(|l| Self::layer_covers(l, n))
    }

    /// Make the zone under the point active (the active layer wins when it covers the point too).
    pub fn select_layer_at(&mut self, n: Point) {
        let act = self.layers.active.min(self.layers.list.len() - 1);
        if Self::layer_covers(&self.layers.list[act], n) {
            return;
        }
        if let Some(i) = self.layer_at(n) {
            self.sel.clear();
            self.move_mask = false;
            self.layers.active = i;
        }
    }

    pub fn begin_mask(&mut self, o: Point, iw: u32, ih: u32, alt: bool) -> bool {
        let tool = self.tool;
        self.mdrag = Some(match tool {
            MaskTool::Rect => MaskDrag::NewRect(o),
            MaskTool::Lasso => MaskDrag::Lasso(vec![o]),
            _ => {
                // first stroke turns the mask into a bitmap
                let (bw, bh) = mask_dims(iw, ih);
                let m = &mut self.layers.cur_mut().mask;
                if !matches!(m.shape, Shape::Bitmap(_)) {
                    let bm = match m.shape {
                        Shape::Rect(r) => Bitmap::from_rect(bw, bh, r),
                        _ => {
                            m.invert = false;
                            Bitmap::filled(bw, bh, 0)
                        }
                    };
                    m.shape = Shape::Bitmap(Arc::new(bm));
                }
                MaskDrag::Brush(o)
            }
        });
        tool == MaskTool::Brush && self.brush_to(o, o, alt, iw, ih)
    }
    pub fn drag_mask(&mut self, c: Point, iw: u32, ih: u32, shift: bool, alt: bool) -> bool {
        let mut changed = false;
        match &mut self.mdrag {
            Some(MaskDrag::NewRect(a)) => {
                let a = *a;
                let mut c = c;
                if shift {
                    let (dx, dy) = ((c.x - a.x) * iw as f32, (c.y - a.y) * ih as f32);
                    let max_x = if dx >= 0.0 {
                        (1.0 - a.x) * iw as f32
                    } else {
                        a.x * iw as f32
                    };
                    let max_y = if dy >= 0.0 {
                        (1.0 - a.y) * ih as f32
                    } else {
                        a.y * ih as f32
                    };
                    let sq = dx.abs().max(dy.abs()).min(max_x).min(max_y);
                    c = Point::new(a.x + dx.signum() * sq / iw as f32, a.y + dy.signum() * sq / ih as f32);
                }
                changed |= self.set_rect([a.x.min(c.x), a.y.min(c.y), a.x.max(c.x), a.y.max(c.y)]);
            }
            Some(MaskDrag::Move { start, origin }) => {
                let (s0, o) = (*start, *origin);
                let (w, h) = (s0[2] - s0[0], s0[3] - s0[1]);
                let x0 = (s0[0] + c.x - o.x).clamp(0.0, 1.0 - w);
                let y0 = (s0[1] + c.y - o.y).clamp(0.0, 1.0 - h);
                changed |= self.set_rect([x0, y0, x0 + w, y0 + h]);
            }
            Some(MaskDrag::Resize { start, edges }) => {
                let (mut r, e) = (*start, *edges);
                if e[0] {
                    r[0] = c.x;
                }
                if e[2] {
                    r[2] = c.x;
                }
                if e[1] {
                    r[1] = c.y;
                }
                if e[3] {
                    r[3] = c.y;
                }
                changed |= self.set_rect([r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]);
            }
            Some(MaskDrag::Lasso(pts)) => {
                if pts.last().map_or(true, |l| (l.x - c.x).hypot(l.y - c.y) > 0.002) {
                    pts.push(c);
                }
            }
            Some(MaskDrag::MoveBitmap { start, origin }) => {
                let (dx, dy) = (
                    ((c.x - origin.x) * start.w as f32).round() as i32,
                    ((c.y - origin.y) * start.h as f32).round() as i32,
                );
                let moved = Shape::Bitmap(Arc::new(start.shifted(dx, dy)));
                let m = &mut self.layers.cur_mut().mask;
                if m.shape != moved {
                    m.shape = moved;
                    changed = true;
                }
            }
            Some(MaskDrag::Brush(last)) => {
                let l = *last;
                *last = c;
                changed |= self.brush_to(l, c, alt, iw, ih);
            }
            None => {}
        }
        changed
    }
    pub fn end_mask(&mut self, iw: u32, ih: u32, shift: bool, alt: bool) -> bool {
        match self.mdrag.take() {
            Some(MaskDrag::Lasso(pts)) if pts.len() >= 3 => self.apply_lasso(&pts, shift, alt, iw, ih),
            Some(MaskDrag::MoveBitmap { .. }) => {
                self.move_mask = false;
                false
            }
            _ => false,
        }
    }
    fn set_rect(&mut self, r: [f32; 4]) -> bool {
        let r = r.map(|v| v.clamp(0.0, 1.0));
        if r[2] - r[0] < 0.003 || r[3] - r[1] < 0.003 {
            return false;
        }
        let m = &mut self.layers.cur_mut().mask;
        let new = Shape::Rect(r);
        if m.shape == new {
            return false;
        }
        m.shape = new;
        true
    }

    /// Paint (or erase with `alt`) a stroke segment into the active bitmap mask; points are normalized.
    fn brush_to(&mut self, a: Point, b: Point, alt: bool, iw: u32, ih: u32) -> bool {
        let pct = self.brush_pct as f32 / 100.0;
        let m = &mut self.layers.cur_mut().mask;
        let inv = m.invert;
        let Shape::Bitmap(arc) = &mut m.shape else { return false };
        let bm = Arc::make_mut(arc);
        let (bw, bh) = (bm.w as f32, bm.h as f32);
        let r = pct * (iw.min(ih) as f32 * bw / iw as f32) / 2.0;
        let v = if !alt != inv { 255 } else { 0 };
        // A click exactly between four pixels must still reach a pixel centre.
        bm.stroke((a.x * bw, a.y * bh), (b.x * bw, b.y * bh), r.max(0.71), v);
        true
    }

    /// Fill the lasso contour into the mask: replace, Shift = add, Alt = subtract.
    fn apply_lasso(&mut self, pts: &[Point], shift: bool, alt: bool, iw: u32, ih: u32) -> bool {
        let m = &mut self.layers.cur_mut().mask;
        let (bw, bh) = match &m.shape {
            Shape::Bitmap(b) => (b.w, b.h),
            _ => mask_dims(iw, ih),
        };
        let poly: Vec<(f32, f32)> = pts.iter().map(|p| (p.x * bw as f32, p.y * bh as f32)).collect();
        let fill = Bitmap::polygon(bw, bh, &poly);
        let mut base = match &m.shape {
            Shape::Bitmap(b) => (**b).clone(),
            Shape::Rect(r) => Bitmap::from_rect(bw, bh, *r),
            Shape::Full => {
                m.invert = false;
                Bitmap::filled(bw, bh, 0)
            }
        };
        let inv = m.invert;
        for (d, p) in base.data.iter_mut().zip(&fill.data) {
            let (eff, p) = ((*d != 0) != inv, *p != 0);
            let ne = if alt {
                eff && !p
            } else if shift {
                eff || p
            } else {
                p
            };
            *d = if ne != inv { 255 } else { 0 };
        }
        m.shape = Shape::Bitmap(Arc::new(base));
        true
    }
}
