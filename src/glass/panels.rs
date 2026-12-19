use super::*;
use controls::numeric;

fn rename(ui: &mut Ui, buf: &mut String, focus: &mut bool) -> Option<bool> {
    let enter = ui.ctx.input.key(Key::Enter);
    let r = ui.text_edit(buf, tr(Tx::NameHint));
    if std::mem::take(focus) {
        ui.ctx.set_focus(Some(r.id));
        ui.ctx.request_repaint();
        None
    } else if !r.focused {
        Some(enter && !buf.trim().is_empty())
    } else {
        None
    }
}
fn row(ui: &mut Ui, id: Id, name: &str, selected: bool) -> Response {
    let area = ui.allocate(vec2(ui.available_width(), 29.));
    let r = ui.interact(id, area, Sense::Click);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, area) {
        n.label(name);
    }
    let ink = ui.surface.text_color();
    let fill = if selected {
        ui.ctx.theme.accent.alpha(0.32)
    } else {
        ui.surface.fill_color()
    };
    let text = ui.layout_text(
        name,
        &TextStyle::new(13.).weight(if selected { Weight::Semibold } else { Weight::Regular }),
    );
    let mut p = ui.painter();
    if selected || r.hovered {
        p.fill(area, 8., fill);
    }
    p.clip = p.clip.intersect(area.shrink(2.));
    p.text(vec2(area.left() + 6., area.center().y - text.size.y / 2.), &text, ink);
    ui.focus_ring(id, area, 8.);
    r
}
fn menu(ui: &mut Ui, t: Tx) -> bool {
    ui.add(MenuItem::new(tr(t))).clicked()
}
impl Editor {
    pub(super) fn stack_panel(&mut self, ui: &mut Ui) -> bool {
        let mut changed = self.layer_panel(ui);
        ui.separator();
        ui.strong(tr(Tx::CardMask));
        let l = self.layers.cur_mut();
        changed |= numeric(ui, tr(Tx::LayerOpacity), &mut l.opacity, 0, 100, 100);
        if self.tool == MaskTool::Brush {
            numeric(ui, tr(Tx::BrushSize), &mut self.brush_pct, 1, 40, 6);
        }
        changed |= numeric(ui, tr(Tx::MaskFeather), &mut l.mask.feather, 0, FEATHER_MAX, 0);
        changed |= ui.toggle(&mut l.mask.invert, tr(Tx::MaskInvert)).changed();
        ui.toggle(&mut self.show_mask, tr(Tx::MaskShow));
        if ui
            .add_enabled(!l.mask.is_default(), |ui| ui.button(tr(Tx::MaskReset)))
            .on_hover_text(ui, tr(Tx::MaskResetTip))
            .clicked()
        {
            l.mask = Mask::default();
            self.move_mask = false;
            changed = true;
        }
        ui.separator();
        ui.strong(tr(Tx::CardScope));
        scope::analyzer(ui, self.scope.as_deref(), &mut self.settings.scope_wave);
        ui.separator();
        self.output_panel(ui);
        ui.separator();
        changed |= self.presets_panel(ui);
        changed
    }
    fn output_panel(&mut self, ui: &mut Ui) {
        ui.strong(tr(Tx::CardExport));
        let w = ui.available_width();
        ui.horizontal(|ui| {
            let mut fmt = usize::from(self.settings.export_png);
            ui.add(Segmented::new(&mut fmt, &["JPG", "PNG"]).width(w - 48.));
            self.settings.export_png = fmt != 0;
            if fmt == 0 {
                ui.caption(&format!("q{}", self.settings.jpeg_quality));
            }
        });
        let copy = trf(Tx::CopyTip, &[&self.settings.shortcut(Action::Copy).label()]);
        if ui
            .add(Button::new(tr(Tx::CopyBtn)).width(w))
            .on_hover_text(ui, &copy)
            .clicked()
        {
            self.copy_result();
        }
        let dir = pretty_path(&self.settings.save_path());
        let tip = format!("{} ({})", dir, self.settings.shortcut(Action::Save).label());
        if ui
            .add(Button::new(tr(Tx::SaveBtn)).prominent().width(w))
            .on_hover_text(ui, &tip)
            .clicked()
        {
            self.save_result();
        }
        if ui.add(Button::new(tr(Tx::AnimBtn)).width(w)).clicked() {
            self.anim_open = true;
        }
        ui.caption(&dir);
    }
    fn presets_panel(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        ui.strong(tr(Tx::CardPresets));
        if ui.search_field(&mut self.query, tr(Tx::Search)).changed() {
            rust_glass::widgets::scroll::set_scroll_offset(ui, "presets", Vec2::ZERO);
        }
        let query = self.query.trim().to_lowercase();
        let indices: Vec<_> = self
            .presets
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (query.is_empty() || p.name.to_lowercase().contains(&query)).then_some(i))
            .collect();
        let mut act = None;
        let mut pick = None;
        if self.presets.is_empty() {
            ui.caption(tr(Tx::NoPresets));
        } else {
            ScrollArea::new()
                .id("presets")
                .height((indices.len() as f32 * 36.).clamp(36., 200.))
                .show_rows(ui, 29., indices.len(), |ui, range| {
                    for j in range {
                        let i = indices[j];
                        let p = &self.presets[i];
                        let id = ui.make_id(("preset", i, &p.name));
                        if let Some((_, buf)) = self.renaming.as_mut().filter(|(ri, _)| *ri == i) {
                            if let Some(ok) = rename(ui, buf, &mut self.rename_focus) {
                                if ok {
                                    act = Some(PresetAct::Rename(i, buf.clone()));
                                }
                                self.renaming = None;
                            }
                            continue;
                        }
                        let selected = p.name == self.preset_name && p.matches_active(&self.layers);
                        let r = row(ui, id, &p.name, selected).on_hover_text(ui, &p.name);
                        if r.clicked {
                            pick = Some((i, false));
                        }
                        context_menu(ui.ctx, &r, 294., |ui| {
                            if menu(ui, Tx::MenuReplaceAll) {
                                pick = Some((i, true));
                            } else if menu(ui, Tx::MenuOverwrite) {
                                act = Some(PresetAct::Overwrite(i));
                            } else if menu(ui, Tx::MenuRename) {
                                self.renaming = Some((i, p.name.clone()));
                                self.rename_focus = true;
                            } else if menu(ui, Tx::MenuDuplicate) {
                                act = Some(PresetAct::Duplicate(i));
                            } else if menu(ui, Tx::MenuCopyJson) {
                                act = Some(PresetAct::CopyJson(i));
                            } else if ui.add(MenuItem::new(tr(Tx::MenuDelete)).destructive()).clicked() {
                                act = Some(PresetAct::Delete(i));
                            } else {
                                return;
                            }
                            ui.ctx.set_popup(id.with("ctx"), false);
                        });
                    }
                });
            ui.caption(tr(Tx::PresetMenuHint));
        }
        if let Some(act) = act {
            self.apply_preset_act(act);
        } else if let Some((i, replace)) = pick {
            self.pick_preset(i, replace);
            changed = true;
        }
        ui.text_edit(&mut self.preset_name, tr(Tx::NameHint));
        let name = self.preset_name.trim().to_owned();
        let w = ui.available_width();
        if ui
            .add_enabled(!name.is_empty(), |ui| ui.add(Button::new(tr(Tx::SavePreset)).width(w)))
            .clicked()
        {
            if let Err(msg) =
                self.mutate_presets(trf(Tx::PresetSaved, &[&name]), |all, ls| upsert_preset(all, &name, ls))
            {
                self.error(msg);
            }
        }
        if ui
            .add(Button::new(tr(Tx::ImportBtn)).width(w))
            .on_hover_text(ui, tr(Tx::ImportTip))
            .clicked()
        {
            self.write(WriteJob::Import);
        }
        changed
    }
    fn layer_panel(&mut self, ui: &mut Ui) -> bool {
        ui.strong(tr(Tx::CardLayers));
        let n = self.layers.list.len();
        let mut changed = false;
        let mut reorder = None;
        let mut action = None;
        let selected = self.selected_idx();
        let count = selected.len();
        let mut rows = Vec::with_capacity(n);
        let mut drag = None;
        let mut list = |ui: &mut Ui| {
            for i in (0..n).rev() {
                let l = &mut self.layers.list[i];
                let id = l.id;
                let area = ui.allocate(vec2(ui.available_width(), 29.));
                rows.push(area);
                let grip = ui.interact(
                    ui.make_id((id, "grip")),
                    rect(area.left(), area.top(), 18., 29.),
                    Sense::Drag,
                );
                let ink = ui.surface.secondary_color();
                ui.painter().icon(grip.rect.center(), 15., Icon::ChevronsUpDown, ink);
                if grip.hovered {
                    ui.ctx.cursor = Cursor::Grab;
                }
                if grip.held || grip.released {
                    ui.ctx.cursor = Cursor::Grabbing;
                    drag = Some((i, grip.released));
                }
                let eye = ui
                    .interact(
                        ui.make_id((id, "eye")),
                        rect(area.left() + 18., area.top(), 24., 29.),
                        Sense::Click,
                    )
                    .on_hover_text(ui, tr(Tx::LayerVisTip));
                if eye.clicked {
                    l.visible = !l.visible;
                    changed = true;
                }
                ui.painter().icon(
                    eye.rect.center(),
                    16.,
                    Icon::Eye,
                    if l.visible { ink } else { ink.alpha(0.25) },
                );
                if !l.visible {
                    ui.painter().line(
                        eye.rect.center() - Vec2::splat(7.),
                        eye.rect.center() + Vec2::splat(7.),
                        1.5,
                        ink,
                    );
                }
                let mut name = area;
                name.min.x += 42.;
                name.max.x -= 39.;
                ui.in_rect(("layer", id), name, |ui| {
                    if let Some((_, buf)) = self.lrename.as_mut().filter(|(k, _)| *k == id) {
                        if let Some(ok) = rename(ui, buf, &mut self.lrename_focus) {
                            if ok {
                                l.name = buf.trim().into();
                                changed = true;
                            }
                            self.lrename = None;
                        }
                        return;
                    }
                    let (prefix, kind) = match l.mask.shape {
                        Shape::Full => ("", Tx::MaskFull),
                        Shape::Rect(_) => ("▭ ", Tx::MaskRectState),
                        Shape::Bitmap(_) => ("◒ ", Tx::MaskPaintState),
                    };
                    let label = format!("{prefix}{}", l.name);
                    let tip = format!(
                        "{} · {}{}",
                        l.name,
                        tr(kind),
                        if l.auto { tr(Tx::LayerAutoTip) } else { "" }
                    );
                    let r = row(ui, ui.make_id("name"), &label, selected.contains(&i)).on_hover_text(ui, &tip);
                    if r.pressed || r.secondary_clicked {
                        self.layers_focus = true;
                    }
                    if r.clicked {
                        action = Some((i, Tx::CardLayers));
                    }
                    if r.double_clicked {
                        action = Some((i, Tx::MenuRename));
                    }
                    if r.secondary_clicked && !selected.contains(&i) {
                        action = Some((i, Tx::LayerWord));
                    }
                    context_menu(ui.ctx, &r, 249., |ui| {
                        let multi = count > 1 && selected.contains(&i);
                        let items: &[Tx] = if multi {
                            &[
                                Tx::MenuDuplicateSel,
                                Tx::MenuHideSel,
                                Tx::MenuShowSel,
                                Tx::MenuDeleteSel,
                            ]
                        } else {
                            &[
                                Tx::MenuRename,
                                Tx::MenuDuplicate,
                                Tx::MaskReset,
                                Tx::MenuInvertMask,
                                Tx::MenuClearLayer,
                                Tx::MenuDelete,
                            ]
                        };
                        for &t in items {
                            let enabled = match t {
                                Tx::MenuDelete => n > 1,
                                Tx::MenuDuplicate | Tx::MenuDuplicateSel => n < MAX_LAYERS,
                                _ => true,
                            };
                            let text = trf(t, &[&count]);
                            let item = MenuItem::new(&text);
                            let item = if matches!(t, Tx::MenuDelete | Tx::MenuDeleteSel) {
                                item.destructive()
                            } else {
                                item
                            };
                            if ui.add_enabled(enabled, |ui| ui.add(item)).clicked() {
                                action = Some((i, t));
                                ui.ctx.set_popup(r.id.with("ctx"), false);
                            }
                        }
                    });
                });
                let percent = ui.layout_text(&format!("{}%", l.opacity), &TextStyle::new(11.));
                ui.painter().text(
                    vec2(
                        area.right() - percent.size.x - 2.,
                        area.center().y - percent.size.y / 2.,
                    ),
                    &percent,
                    ink,
                );
            }
            if let (Some((from, released)), Some(p)) = (drag, ui.ctx.input.pointer) {
                let slot = rows.iter().take_while(|r| r.center().y < p.y).count();
                let target = n - 1 - (slot - usize::from(slot > n - 1 - from));
                if released {
                    reorder = Some((from, target));
                } else if from != target {
                    let y = rows.get(slot).map_or(rows[n - 1].bottom(), Rect::top);
                    let accent = ui.ctx.theme.accent;
                    ui.painter()
                        .line(vec2(rows[0].left(), y), vec2(rows[0].right(), y), 2., accent);
                }
            }
        };
        if n > 5 {
            ScrollArea::new().id("layers").height(177.).show(ui, list);
        } else {
            list(ui);
        }
        if let Some((from, to)) = reorder {
            self.layers.move_to(from, to);
            changed |= from != to;
        }
        if let Some((i, t)) = action {
            let m = ui.ctx.input.modifiers;
            match t {
                Tx::CardLayers => self.select(i, m.command, m.shift),
                Tx::LayerWord => self.select(i, false, false),
                Tx::MenuRename => {
                    self.select(i, false, false);
                    let l = self.layers.cur();
                    self.lrename = Some((l.id, l.name.clone()));
                    self.lrename_focus = true;
                }
                Tx::MenuDuplicate => {
                    self.dup_layer(i);
                    changed = true;
                }
                Tx::MaskReset => {
                    self.layers.list[i].mask = Mask::default();
                    changed = true;
                }
                Tx::MenuInvertMask => {
                    let mask = &mut self.layers.list[i].mask;
                    mask.invert = !mask.invert;
                    changed = true;
                }
                Tx::MenuClearLayer => {
                    self.layers.list[i].params = Params {
                        codec: Codec::None,
                        ..Default::default()
                    };
                    changed = true;
                }
                Tx::MenuDelete => {
                    self.layers.delete_at(i);
                    changed = true;
                }
                Tx::MenuDuplicateSel => self.dup_layers(&selected),
                Tx::MenuDeleteSel => self.delete_layers(&selected),
                Tx::MenuHideSel | Tx::MenuShowSel => {
                    for i in &selected {
                        self.layers.list[*i].visible = t == Tx::MenuShowSel;
                    }
                    changed = true;
                }
                _ => unreachable!(),
            }
        }
        ui.horizontal(|ui| {
            ui.spacing = 4.;
            if ui.add_enabled(n < MAX_LAYERS, |ui| icon(ui, Icon::Plus, tr(Tx::LayerAddTip), false)) {
                let l = Layer::new(self.new_layer_id(), self.layers.next_name(), Params::default());
                self.layers.insert_above(l);
                changed = true;
            }
            if ui.add_enabled(n < MAX_LAYERS, |ui| icon(ui, Icon::Copy, tr(Tx::LayerDupTip), false)) {
                self.dup_layers(&self.selected_idx());
            }
            if ui.add_enabled(n > 1, |ui| icon(ui, Icon::Trash, tr(Tx::LayerDelTip), false)) {
                self.delete_layers(&self.selected_idx());
            }
            if ui.add_enabled(self.layers.active + 1 < n, |ui| {
                icon(ui, Icon::ChevronUp, tr(Tx::LayerUpTip), false)
            }) {
                self.layers.move_active(1);
                changed = true;
            }
            if ui.add_enabled(self.layers.active > 0, |ui| {
                icon(ui, Icon::ChevronDown, tr(Tx::LayerDownTip), false)
            }) {
                self.layers.move_active(-1);
                changed = true;
            }
        });
        changed
    }
}
