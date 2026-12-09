use crate::*;

enum PresetAct {
    Overwrite(usize),
    Rename(usize, String),
    Duplicate(usize),
    CopyJson(usize),
    Delete(usize),
}


/// Vector grip (six dots). Drag it to reorder.
fn grip(ui: &mut egui::Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::drag());
    let col = if resp.hovered() || resp.dragged() { pal().accent_hover } else { pal().icon_off };
    paint_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(16.0)), Icon::Grip, col);
    resp
}

enum LayerAct {
    Rename(usize),
    Duplicate(usize),
    ResetMask(usize),
    InvertMask(usize),
    Clear(usize),
    Delete(usize),
    DupSel,
    DeleteSel,
    HideSel(bool),
}

fn mask_icon(m: &Mask) -> Icon {
    match m.shape { Shape::Full => Icon::MaskFull, Shape::Rect(_) => Icon::MaskRect, Shape::Bitmap(_) => Icon::MaskLasso }
}

/// The SoX rack: every effect is a block with a grip, lock, switch and its sliders. Blocks are reordered by dragging
/// the grip; a line shows where the block will land. Returns true when anything changed.
fn sox_rack(ui: &mut egui::Ui, s: &mut Sox, locks: &mut [bool; FX_N]) -> bool {
    let mut ch = false;
    let sd = Sox::default();
    let drag_id = egui::Id::NULL.with("rack_drag");
    let prev: Option<usize> = ui.data(|d| d.get_temp(drag_id));
    let (mut started, mut released) = (None, false);
    let mut rects: Vec<Rect> = Vec::with_capacity(FX_N);
    for idx in 0..FX_N {
        let k = s.order[idx].idx();
        let spec = s.order[idx].spec();
        let block = ui.scope(|ui| {
            ui.horizontal(|ui| {
                let g = grip(ui);
                if g.drag_started() { started = Some(idx); }
                if g.drag_stopped() { released = true; }
                if prev.is_none() && !g.dragged() { g.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tr(Tx::DragFxTip)); }
                lock_button(ui, &mut locks[k]);
                ch |= toggle_switch(ui, &mut s.on[k]).changed();
                ui.label(bold(spec.title));
            });
            if s.on[k] {
                for (pi, q) in spec.params.iter().enumerate().filter(|(_, q)| !q.label.is_empty()) {
                    let o = opts(sd.v[k][pi] as f64, q.step as f64);
                    if q.int {
                        let mut iv = s.v[k][pi].round() as i32;
                        if param_slider(ui, None, q.label, &mut iv, q.lo as i32..=q.hi as i32, q.unit, o) {
                            s.v[k][pi] = iv as f32;
                            ch = true;
                        }
                    } else {
                        ch |= param_slider(ui, None, q.label, &mut s.v[k][pi], q.lo..=q.hi, q.unit, o);
                    }
                }
            }
        });
        rects.push(block.response.rect);
    }

    let from = started.or(prev);
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let (Some(from), Some(pos)) = (from, pointer) else {
        ui.data_mut(|d| d.remove::<usize>(drag_id));
        return ch;
    };
    if !released && !ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.remove::<usize>(drag_id)); // the release was missed (focus loss etc.)
        return ch;
    }
    // landing slot: number of blocks whose middle is above the pointer
    let slot = rects.iter().filter(|r| r.center().y < pos.y).count();
    let dest = if slot > from { slot - 1 } else { slot };
    if released {
        ui.data_mut(|d| d.remove::<usize>(drag_id));
        if dest != from {
            s.move_fx(from, dest);
            ch = true;
        }
        return ch;
    }
    ui.data_mut(|d| d.insert_temp(drag_id, from));
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    ui.ctx().request_repaint();
    // dim the block being moved
    ui.painter().rect_filled(rects[from].expand2(Vec2::new(4.0, 2.0)), 4.0, pal().card.gamma_multiply(0.65));
    if dest != from {
        let y = match slot {
            0 => rects[0].top() - 4.0,
            n if n >= rects.len() => rects[rects.len() - 1].bottom() + 4.0,
            n => (rects[n - 1].bottom() + rects[n].top()) / 2.0,
        };
        let (x0, x1) = (ui.max_rect().left(), ui.max_rect().right());
        let st = egui::Stroke::new(2.5, pal().accent_hover);
        ui.painter().line_segment([Pos2::new(x0 + 3.0, y), Pos2::new(x1 - 3.0, y)], st);
        ui.painter().circle_filled(Pos2::new(x0 + 3.0, y), 3.5, pal().accent_hover);
        ui.painter().circle_filled(Pos2::new(x1 - 3.0, y), 3.5, pal().accent_hover);
    }
    // ghost chip under the cursor
    let ghost = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("rack_ghost")));
    let g = ghost.layout_no_wrap(s.order[from].spec().title.into(), egui::FontId::proportional(13.0), Color32::WHITE);
    let r = Rect::from_min_size(pos + Vec2::new(14.0, 8.0), g.size()).expand2(Vec2::new(9.0, 4.0));
    ghost.rect_filled(r, 6.0, pal().accent);
    ghost.galley(r.min + Vec2::new(9.0, 4.0), g, Color32::WHITE);
    // scroll the panel when dragging near its top/bottom edge
    let clip = ui.clip_rect();
    if pos.y < clip.top() + 28.0 {
        ui.scroll_with_delta(Vec2::new(0.0, 14.0));
    } else if pos.y > clip.bottom() - 28.0 {
        ui.scroll_with_delta(Vec2::new(0.0, -14.0));
    }
    ch
}

impl App {

    /// Replace the layer stack (preset / import); locks stay with the layer in the same slot.
    fn set_layers(&mut self, mut new: Layers) {
        for (n, o) in new.list.iter_mut().zip(&self.layers.list) {
            n.locks = o.locks;
        }
        self.layers = new;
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
            (0..self.layers.list.len()).filter(|i| self.sel.contains(&self.layers.list[*i].id)).collect()
        } else {
            vec![self.layers.active.min(self.layers.list.len() - 1)]
        }
    }

    pub(crate) fn delete_layers(&mut self, idx: &[usize]) {
        let n = self.layers.list.len();
        // at least one layer always stays: the lowest selected one
        let del: Vec<usize> = idx.iter().copied().filter(|i| *i < n).skip(if idx.len() >= n { 1 } else { 0 }).collect();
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
            self.sel = if ids.len() > 1 { ids.iter().copied().collect() } else { Default::default() };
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
        self.layer_clip = self.selected_idx().iter().map(|i| self.layers.list[*i].clone()).collect();
        self.info(trf(Tx::LayersCopied, &[&self.layer_clip.len()]));
    }

    pub(crate) fn paste_layers(&mut self) {
        let at = self.layers.active + 1;
        let n = self.insert_copies(self.layer_clip.clone(), at.min(self.layers.list.len()), false);
        self.info(trf(Tx::LayersPasted, &[&n]));
    }

    /// Layers list (compact rows) and the opacity / mask section. Returns true when anything changed.
    fn layers_card(&mut self, ui: &mut egui::Ui) -> bool {
        let mut ch = false;
        section(ui, "layers", tr(Tx::CardLayers), |ui| {
            let n = self.layers.list.len();
            let act = self.layers.active;
            let (mut sel, mut lact, mut drag_from, mut released) = (None, None, None, false);
            let mut click: Option<(usize, egui::Modifiers)> = None;
            let cur_id = self.layers.cur().id;
            self.sel.retain(|id| self.layers.list.iter().any(|l| l.id == *id));
            if !self.sel.contains(&cur_id) || self.sel.len() < 2 {
                self.sel.clear();
            }
            let multi = self.sel.len() > 1;
            let n_sel = self.sel.len();
            let mut rows: Vec<Rect> = Vec::with_capacity(n);
            // clicking anywhere outside the list hands Cmd+C / Cmd+V back to the picture
            if ui.input(|i| i.pointer.any_pressed()) && !ui.rect_contains_pointer(ui.max_rect()) {
                self.layers_focus = false;
            }
            let mut reorder = None;
            egui::ScrollArea::vertical().id_salt("layer_list").max_height(190.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for i in (0..n).rev() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
                    rows.push(rect);
                    let is_act = i == act;
                    let in_sel = !is_act && self.sel.contains(&self.layers.list[i].id);
                    if is_act {
                        ui.painter().rect_filled(rect, 5.0, pal().accent);
                    } else if in_sel {
                        let a = pal().accent;
                        ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 95));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 5.0, pal().btn_hover);
                    }
                    let l = &mut self.layers.list[i];
                    let fg = if is_act { Color32::WHITE } else if l.visible { pal().text } else { pal().text_dim };
                    let sub = if is_act { Color32::from_white_alpha(190) } else { pal().icon_off };
                    // drag handle
                    let gr = Rect::from_min_size(rect.left_top() + Vec2::new(3.0, 3.0), Vec2::new(16.0, 20.0));
                    let g = ui.interact(gr, resp.id.with("grip"), Sense::drag());
                    let gcol = if g.hovered() || g.dragged() { fg } else { sub };
                    paint_icon(ui.painter(), Rect::from_center_size(gr.center(), Vec2::splat(16.0)), Icon::Grip, gcol);
                    if g.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
                    if g.drag_started() { sel = Some(i); }
                    if g.dragged() { drag_from = Some(i); ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing); }
                    if g.drag_stopped() { drag_from = Some(i); released = true; }
                    // visibility
                    let er = Rect::from_min_size(rect.left_top() + Vec2::new(22.0, 3.0), Vec2::new(20.0, 20.0));
                    let eye = ui.interact(er, resp.id.with("eye"), Sense::click()).on_hover_text(tr(Tx::LayerVisTip));
                    if eye.clicked() { l.visible = !l.visible; ch = true; }
                    let ecol = if l.visible { fg } else { sub };
                    paint_icon(ui.painter(), Rect::from_center_size(er.center(), Vec2::splat(16.0)), if l.visible { Icon::Eye } else { Icon::EyeOff }, ecol);
                    // mask type
                    let mr = Rect::from_min_size(rect.left_top() + Vec2::new(44.0, 3.0), Vec2::new(20.0, 20.0));
                    let state = match l.mask.shape { Shape::Full => Tx::MaskFull, Shape::Rect(_) => Tx::MaskRectState, Shape::Bitmap(_) => Tx::MaskPaintState };
                    ui.interact(mr, resp.id.with("mask"), Sense::hover()).on_hover_text(trf(Tx::MaskState, &[&tr(state)]));
                    paint_icon(ui.painter(), Rect::from_center_size(mr.center(), Vec2::splat(16.0)), mask_icon(&l.mask), if l.mask.is_default() { sub } else { fg });
                    // opacity (right)
                    let op = ui.painter().layout_no_wrap(format!("{}%", l.opacity), egui::FontId::monospace(11.0), sub);
                    let op_w = op.size().x;
                    ui.painter().galley(Pos2::new(rect.right() - 8.0 - op_w, rect.center().y - op.size().y / 2.0), op, sub);
                    // name (inline rename on double click)
                    let name_rect = Rect::from_min_max(
                        Pos2::new(rect.left() + 70.0, rect.top() + 2.0),
                        Pos2::new((rect.right() - op_w - 14.0).max(rect.left() + 90.0), rect.bottom() - 2.0),
                    );
                    if matches!(&self.lrename, Some((id, _)) if *id == l.id) {
                        let buf = &mut self.lrename.as_mut().unwrap().1;
                        let r = ui.put(name_rect, egui::TextEdit::singleline(buf).desired_width(name_rect.width()));
                        if self.lrename_focus {
                            r.request_focus();
                            self.lrename_focus = false;
                        } else if r.lost_focus() {
                            let t = buf.trim().to_string();
                            if ui.input(|inp| inp.key_pressed(Key::Enter)) && !t.is_empty() && t != l.name {
                                l.name = t;
                                ch = true;
                            }
                            self.lrename = None;
                        }
                    } else {
                        let gal = trunc_galley(ui, &l.name, egui::FontId::proportional(13.0), fg, name_rect.width());
                        ui.painter().galley(Pos2::new(name_rect.left(), rect.center().y - gal.size().y / 2.0), gal, fg);
                    }
                    if resp.clicked() { click = Some((i, ui.input(|inp| inp.modifiers))); }
                    if resp.double_clicked() { lact = Some(LayerAct::Rename(i)); }
                    if resp.secondary_clicked() && !(is_act || in_sel) { sel = Some(i); }
                    resp.context_menu(|ui| {
                        if multi && (is_act || in_sel) {
                            if ui.add_enabled(n < MAX_LAYERS, egui::Button::new(trf(Tx::MenuDuplicateSel, &[&n_sel]))).clicked() { lact = Some(LayerAct::DupSel); ui.close(); }
                            if ui.button(tr(Tx::MenuHideSel)).clicked() { lact = Some(LayerAct::HideSel(false)); ui.close(); }
                            if ui.button(tr(Tx::MenuShowSel)).clicked() { lact = Some(LayerAct::HideSel(true)); ui.close(); }
                            ui.separator();
                            if ui.button(egui::RichText::new(trf(Tx::MenuDeleteSel, &[&n_sel])).color(pal().error)).clicked() {
                                lact = Some(LayerAct::DeleteSel);
                                ui.close();
                            }
                            return;
                        }
                        if ui.button(tr(Tx::MenuRename)).clicked() { lact = Some(LayerAct::Rename(i)); ui.close(); }
                        if ui.button(tr(Tx::MenuDuplicate)).clicked() { lact = Some(LayerAct::Duplicate(i)); ui.close(); }
                        if ui.add_enabled(!l.mask.is_default(), egui::Button::new(tr(Tx::MaskReset))).clicked() { lact = Some(LayerAct::ResetMask(i)); ui.close(); }
                        if ui.button(tr(Tx::MenuInvertMask)).clicked() { lact = Some(LayerAct::InvertMask(i)); ui.close(); }
                        if ui.button(tr(Tx::MenuClearLayer)).clicked() { lact = Some(LayerAct::Clear(i)); ui.close(); }
                        ui.separator();
                        if ui.add_enabled(n > 1, egui::Button::new(egui::RichText::new(tr(Tx::MenuDelete)).color(pal().error))).clicked() {
                            lact = Some(LayerAct::Delete(i));
                            ui.close();
                        }
                    });
                    if l.auto { resp.on_hover_text(tr(Tx::LayerAutoTip)); }
                }
                // drag & drop reordering with an insertion line
                if let (Some(from), Some(pos)) = (drag_from, ui.ctx().pointer_latest_pos()) {
                    let vf = n - 1 - from;
                    let slot = rows.iter().filter(|r| r.center().y < pos.y).count();
                    let dv = if slot > vf { slot - 1 } else { slot };
                    if released {
                        if dv != vf { reorder = Some((from, n - 1 - dv)); }
                    } else if dv != vf {
                        let y = match slot {
                            0 => rows[0].top() - 1.0,
                            k if k >= n => rows[n - 1].bottom() + 1.0,
                            k => (rows[k - 1].bottom() + rows[k].top()) / 2.0,
                        };
                        let (x0, x1) = (rows[0].left() + 2.0, rows[0].right() - 2.0);
                        ui.painter().line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], egui::Stroke::new(2.5, pal().accent_hover));
                        ui.painter().circle_filled(Pos2::new(x0, y), 3.0, pal().accent_hover);
                        ui.ctx().request_repaint();
                    }
                }
            });
            if let Some((from, to)) = reorder {
                self.layers.move_to(from, to);
                ch = true;
            }
            if let Some((i, m)) = click {
                self.layers_focus = true;
                let id = self.layers.list[i].id;
                if m.command {
                    // toggle this layer in the selection
                    let mut set = if self.sel.is_empty() { std::iter::once(cur_id).collect() } else { self.sel.clone() };
                    if set.contains(&id) {
                        if set.len() > 1 {
                            set.remove(&id);
                            if id == cur_id {
                                if let Some(k) = (0..self.layers.list.len()).rev().find(|k| set.contains(&self.layers.list[*k].id)) {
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
                } else if m.shift {
                    let a = self.layers.list.iter().position(|l| l.id == self.sel_anchor).unwrap_or(act);
                    let (lo, hi) = (a.min(i), a.max(i));
                    self.sel = self.layers.list[lo..=hi].iter().map(|l| l.id).collect();
                    self.layers.active = i;
                } else {
                    self.sel.clear();
                    self.layers.active = i;
                    self.sel_anchor = id;
                }
                self.mdrag = None;
            }
            if let Some(i) = sel {
                if !self.sel.contains(&self.layers.list[i].id) {
                    self.sel.clear();
                }
                self.layers_focus = true;
                self.sel_anchor = self.layers.list[i].id;
                if self.layers.active != i {
                    self.layers.active = i;
                    self.mdrag = None;
                }
            }
            match lact {
                Some(LayerAct::Rename(i)) => {
                    self.layers.active = i;
                    self.lrename = Some((self.layers.list[i].id, self.layers.list[i].name.clone()));
                    self.lrename_focus = true;
                }
                Some(LayerAct::Duplicate(i)) => { self.dup_layer(i); ch = true; }
                Some(LayerAct::ResetMask(i)) => { self.layers.list[i].mask = Mask::default(); ch = true; }
                Some(LayerAct::InvertMask(i)) => { let m = &mut self.layers.list[i].mask; m.invert = !m.invert; ch = true; }
                Some(LayerAct::Clear(i)) => {
                    let p = &mut self.layers.list[i].params;
                    *p = Params::default();
                    p.codec = Codec::None;
                    ch = true;
                }
                Some(LayerAct::DupSel) => { let idx = self.selected_idx(); self.dup_layers(&idx); ch = true; }
                Some(LayerAct::DeleteSel) => { let idx = self.selected_idx(); self.delete_layers(&idx); ch = true; }
                Some(LayerAct::HideSel(v)) => {
                    for i in self.selected_idx() { self.layers.list[i].visible = v; }
                    ch = true;
                }
                Some(LayerAct::Delete(i)) => { self.layers.delete_at(i); self.mdrag = None; ch = true; }
                None => {}
            }
            ui.horizontal(|ui| {
                let n = self.layers.list.len();
                let a = self.layers.active;
                if ui.add_enabled_ui(n < MAX_LAYERS, |ui| icon_button(ui, Icon::Plus, tr(Tx::LayerAddTip), false)).inner.clicked() {
                    let (id, name) = (self.new_layer_id(), self.layers.next_name());
                    self.layers.insert_above(Layer::new(id, name, Params::default()));
                    ch = true;
                }
                if ui.add_enabled_ui(n < MAX_LAYERS, |ui| icon_button(ui, Icon::Copy, tr(Tx::LayerDupTip), false)).inner.clicked() {
                    let idx = self.selected_idx();
                    self.dup_layers(&idx);
                    ch = true;
                }
                if ui.add_enabled_ui(n > 1, |ui| icon_button(ui, Icon::Trash, tr(Tx::LayerDelTip), false)).inner.clicked() {
                    let idx = self.selected_idx();
                    self.delete_layers(&idx);
                    ch = true;
                }
                ui.add_space(6.0);
                if ui.add_enabled_ui(a + 1 < n, |ui| icon_button(ui, Icon::Up, tr(Tx::LayerUpTip), false)).inner.clicked() {
                    self.layers.move_active(1);
                    ch = true;
                }
                if ui.add_enabled_ui(a > 0, |ui| icon_button(ui, Icon::Down, tr(Tx::LayerDownTip), false)).inner.clicked() {
                    self.layers.move_active(-1);
                    ch = true;
                }
            });
        });
        ui.add_space(6.0);
        section(ui, "mask", tr(Tx::CardMask), |ui| {
            let l = self.layers.cur_mut();
            ch |= param_slider(ui, None, tr(Tx::LayerOpacity), &mut l.opacity, 0..=100, " %", opts(100.0, 1.0));
            let pan = tr(Tx::PanHint);
            let items = [
                (MaskTool::Off, Icon::Pan, tr(Tx::ToolOff), tr(Tx::ToolOffTip).to_string()),
                (MaskTool::Rect, Icon::MaskRect, tr(Tx::ToolRect), format!("{}\n{pan}", tr(Tx::ToolRectTip))),
                (MaskTool::Lasso, Icon::MaskLasso, tr(Tx::ToolLasso), format!("{}\n{pan}", tr(Tx::ToolLassoTip))),
                (MaskTool::Brush, Icon::MaskBrush, tr(Tx::ToolBrush), format!("{}\n{pan}", tr(Tx::ToolBrushTip))),
            ];
            if segmented(ui, &mut self.tool, &items) {
                self.mdrag = None;
            }
            if self.tool == MaskTool::Brush {
                param_slider(ui, None, tr(Tx::BrushSize), &mut self.brush_pct, 1..=40, " %", opts(6.0, 1.0));
            }
            ch |= param_slider(ui, None, tr(Tx::MaskFeather), &mut l.mask.feather, 0..=FEATHER_MAX, " %", opts(0.0, 1.0));
            ui.horizontal(|ui| {
                ch |= toggle_switch(ui, &mut l.mask.invert).changed();
                ui.label(tr(Tx::MaskInvert));
                ui.add_space(6.0);
                toggle_switch(ui, &mut self.show_mask);
                ui.label(tr(Tx::MaskShow));
            });
            if ui.add_enabled(!l.mask.is_default(), egui::Button::new(tr(Tx::MaskReset))).on_hover_text(tr(Tx::MaskResetTip)).clicked() {
                l.mask = Mask::default();
                ch = true;
            }
        });
        ch
    }

    pub fn left_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut ch = false;
        let d = Params::default();
        let mut mode = self.rand_mode;
        let mut rand_click = false;
        ui.horizontal(|ui| {
            let rb = egui::Button::new(bold(tr(Tx::ActRandomize)).color(Color32::WHITE))
                .fill(pal().accent)
                .stroke(egui::Stroke::new(1.0, pal().accent_hover));
            if ui.add(rb).clicked() {
                rand_click = true;
            }
            egui::ComboBox::from_id_salt("rand_mode").selected_text(mode.label()).width(110.0).show_ui(ui, |ui| {
                for m in RandMode::ALL {
                    ui.selectable_value(&mut mode, m, m.label()).on_hover_text(m.hint());
                }
            }).response.on_hover_text(mode.hint());
            if icon_button(ui, Icon::Gear, tr(Tx::RandSettingsTip), self.rand_open).clicked() {
                self.rand_open = true;
            }
        });
        self.rand_mode = mode;
        if rand_click {
            self.randomize_now();
            ch = true;
        }
        ui.horizontal(|ui| {
            toggle_switch(ui, &mut self.settings.rand.zones).on_hover_text(tr(Tx::RandZonesTip));
            ui.label(tr(Tx::RandZones)).on_hover_text(tr(Tx::RandZonesTip));
        });
        ui.horizontal(|ui| {
            let l = &mut self.layers.cur_mut().locks;
            let n = l.count();
            let txt = if n > 0 { trf(Tx::ResetLocksN, &[&n]) } else { tr(Tx::ResetLocks).to_string() };
            if ui.add_enabled(n > 0, egui::Button::new(txt)).clicked() {
                *l = Locks::default();
            }
            if ui.button("Clear").on_hover_text(tr(Tx::ClearTip)).clicked() {
                let p = &mut self.layers.cur_mut().params;
                *p = Params::default();
                p.codec = Codec::None;
                ch = true;
            }
        });
        ui.add_space(2.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ch |= self.layers_card(ui);
            ui.add_space(6.0);
            let layer = self.layers.cur_mut();
            let (p, l) = (&mut layer.params, &mut layer.locks);
            section(ui, "codec", tr(Tx::CardCodec), |ui| {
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
                        egui::ComboBox::from_id_salt("pix_fmt").selected_text(egui::RichText::new(p.pix_fmt.clone()).monospace()).show_ui(ui, |ui| {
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
                    ui.label("Output Rate").on_hover_text(tr(Tx::OutRateTip));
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
            ui.add_space(6.0);
            section(ui, "geometry", tr(Tx::CardGeometry), |ui| {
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
            ui.add_space(6.0);
            section(ui, "rack", tr(Tx::CardRack), |ui| {
                ch |= sox_rack(ui, &mut p.sox, &mut l.fx);
                if !p.sox.raw.is_empty() {
                    ui.label(tr(Tx::RackChain));
                    ch |= ui.text_edit_singleline(&mut p.sox.raw).changed();
                }
            });
        });
        ch
    }

    /// Run `f` over a copy of the preset list, write presets.json, then record one undo step.
    fn mutate_presets(&mut self, f: impl FnOnce(&mut Vec<Preset>, &Layers)) -> Result<(), String> {
        if self.hist_dirty { self.commit_history(); }
        let mut np = self.presets.clone();
        f(&mut np, &self.layers);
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
                    let mut n = Preset::from_layers(&name, p);
                    n.extra = std::mem::take(&mut all[i].extra);
                    all[i] = n;
                }).map(|_| trf(Tx::PresetOverwritten, &[&name]))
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
                if self.preset_name == old { self.preset_name = new.clone(); }
                let n2 = new.clone();
                self.mutate_presets(|all, _| all[i].name = n2).map(|_| trf(Tx::PresetRenamed, &[&old, &new]))
            }
            PresetAct::Duplicate(i) => {
                let mut c = self.presets[i].clone();
                c.name = copy_name(&|n| self.presets.iter().any(|p| p.name == n), &c.name);
                let name = c.name.clone();
                self.mutate_presets(|all, _| all.insert(i + 1, c)).map(|_| trf(Tx::PresetCreated, &[&name]))
            }
            PresetAct::CopyJson(i) => {
                let json = serde_json::to_string_pretty(&self.presets[i]).unwrap_or_default();
                arboard::Clipboard::new().and_then(|mut c| c.set_text(json)).map(|_| tr(Tx::PresetJsonCopied).to_string()).map_err(|e| trf(Tx::ClipboardErr, &[&e]))
            }
            PresetAct::Delete(i) => {
                let name = self.presets[i].name.clone();
                self.mutate_presets(|all, _| { all.remove(i); }).map(|_| trf(Tx::PresetDeleted, &[&name]))
            }
        };
        match res {
            Ok(m) => self.info(m),
            Err(e) => self.error(trf(Tx::PresetErr, &[&e])),
        }
    }

    fn import_preset(&mut self) -> bool {
        let text = match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(t) => t,
            Err(e) => { self.error(trf(Tx::ClipboardErr, &[&e])); return false; }
        };
        let mut pr: Preset = match serde_json::from_str(text.trim()) {
            Ok(p) => p,
            Err(e) => { self.error(trf(Tx::PresetNoJson, &[&e])); return false; }
        };
        if pr.name.trim().is_empty() { pr.name = "Imported".into(); }
        pr.name = unique_name(&self.presets, pr.name.trim());
        if self.hist_dirty { self.commit_history(); }
        let mut np = self.presets.clone();
        np.push(pr.clone());
        if let Err(e) = write_presets(&np) {
            self.error(trf(Tx::PresetNotSaved, &[&e]));
            return false;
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
        self.info(trf(Tx::PresetImported, &[&pr.name]));
        true
    }

    pub fn right_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut ch = false;
        let copy_lbl = self.settings.shortcut(Action::Copy).label();
        let save_lbl = self.settings.shortcut(Action::Save).label();
        let dir_lbl = pretty_path(&self.settings.save_path());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            section(ui, "scope", tr(Tx::CardScope), |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.settings.scope_wave, false, tr(Tx::ScopeRgb));
                    ui.selectable_value(&mut self.settings.scope_wave, true, tr(Tx::ScopeWave));
                });
                draw_scope(ui, self.scope.as_deref(), self.settings.scope_wave);
            });
            ui.add_space(6.0);
            section(ui, "presets", tr(Tx::CardPresets), |ui| {
                let mut picked = None;
                let mut act: Option<PresetAct> = None;
                let mut replace: Option<usize> = None;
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
                        let selected = pr.name == self.preset_name && pr.matches_active(&self.layers);
                        let name = pr.name.clone();
                        let r = list_row(ui, &name, selected);
                        if r.clicked() {
                            picked = Some(i);
                        }
                        r.context_menu(|ui| {
                            if ui.button(tr(Tx::MenuReplaceAll)).clicked() {
                                replace = Some(i);
                                ui.close();
                            }
                            if ui.button(tr(Tx::MenuOverwrite)).clicked() {
                                act = Some(PresetAct::Overwrite(i));
                                ui.close();
                            }
                            if ui.button(tr(Tx::MenuRename)).clicked() {
                                self.renaming = Some((i, name.clone()));
                                self.rename_focus = true;
                                ui.close();
                            }
                            if ui.button(tr(Tx::MenuDuplicate)).clicked() {
                                act = Some(PresetAct::Duplicate(i));
                                ui.close();
                            }
                            if ui.button(tr(Tx::MenuCopyJson)).clicked() {
                                act = Some(PresetAct::CopyJson(i));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(egui::RichText::new(tr(Tx::MenuDelete)).color(pal().error)).clicked() {
                                act = Some(PresetAct::Delete(i));
                                ui.close();
                            }
                        });
                    }
                });
                if let Some(a) = act {
                    self.apply_preset_act(a);
                }
                if let Some(i) = replace.filter(|i| *i < self.presets.len()) {
                    let nl = self.presets[i].to_layers(&mut self.next_layer_id);
                    self.set_layers(nl);
                    self.preset_name = self.presets[i].name.clone();
                    ch = true;
                } else if let Some(i) = picked.filter(|i| *i < self.presets.len()) {
                    // a one-layer preset only touches the active layer; a stack replaces everything
                    if self.presets[i].is_single() {
                        self.layers.cur_mut().params = self.presets[i].p.to_params();
                    } else {
                        let nl = self.presets[i].to_layers(&mut self.next_layer_id);
                        self.set_layers(nl);
                    }
                    self.preset_name = self.presets[i].name.clone();
                    ch = true;
                }
                if self.presets.is_empty() {
                    ui.weak(tr(Tx::NoPresets));
                } else {
                    ui.weak(tr(Tx::PresetMenuHint));
                }
            });
            ui.add_space(6.0);
            section(ui, "savepreset", tr(Tx::CardSavePreset), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.preset_name).hint_text(tr(Tx::NameHint)).desired_width(f32::INFINITY));
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.preset_name.trim().is_empty(), egui::Button::new(tr(Tx::SavePreset))).clicked() {
                        let name = self.preset_name.trim().to_string();
                        match self.mutate_presets(|all, p| upsert_preset(all, &name, p)) {
                            Ok(()) => self.info(trf(Tx::PresetSaved, &[&name])),
                            Err(e) => self.error(trf(Tx::PresetNotSaved, &[&e])),
                        }
                    }
                    if ui.button(tr(Tx::ImportBtn)).on_hover_text(tr(Tx::ImportTip)).clicked() {
                        ch |= self.import_preset();
                    }
                });
            });
            ui.add_space(6.0);
            section(ui, "export", tr(Tx::CardExport), |ui| {
                if ui.add(egui::Button::new(tr(Tx::CopyBtn)).min_size(Vec2::new(ui.available_width(), 0.0))).on_hover_text(trf(Tx::CopyTip, &[&copy_lbl])).clicked() {
                    self.copy_result();
                }
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.settings.export_png, false, "JPG");
                    ui.selectable_value(&mut self.settings.export_png, true, "PNG");
                    if !self.settings.export_png {
                        ui.weak(format!("q{}", self.settings.jpeg_quality));
                    }
                });
                if ui.add(egui::Button::new(tr(Tx::SaveBtn)).min_size(Vec2::new(ui.available_width(), 0.0))).on_hover_text(format!("{dir_lbl} ({save_lbl})")).clicked() {
                    self.save_result();
                }
                ui.add(egui::Label::new(egui::RichText::new(&dir_lbl).small().color(pal().text_dim)).truncate());
                if ui.add(egui::Button::new(tr(Tx::AnimBtn)).min_size(Vec2::new(ui.available_width(), 0.0))).clicked() {
                    self.anim_open = true;
                }
            });
        });
        ch
    }

}
