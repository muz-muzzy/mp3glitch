use crate::*;

impl App {
    // ── canvas ──

    pub fn canvas(&mut self, ui: &mut egui::Ui) -> bool {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, pal().bg);
        let Some(src) = self.src.clone() else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, tr(Tx::DropHint),
                egui::FontId::proportional(16.0), pal().text_dim);
            return false;
        };
        let img = Vec2::new(src.full.w as f32, src.full.h as f32);
        let fit_zoom = (rect.width() / img.x).min(rect.height() / img.y).max(0.01);

        let tool_on = self.tool != MaskTool::Off && !self.modal_open();
        let typing = ui.ctx().egui_wants_keyboard_input();
        // Space pans only while a mask tool is active (with the Pan tool Space is "show original")
        let space = tool_on && !typing && ui.input(|i| i.key_down(Key::Space));
        let so = self.settings.shortcut(Action::ShowOriginal);
        let show_orig = resp.hovered() && !self.modal_open() && !typing && ui.input(|i| so.is_held(i));
        let grab_tool = matches!(self.tool, MaskTool::Off | MaskTool::Rect) && (self.show_mask || self.tool == MaskTool::Rect) && !self.modal_open() && !space && !show_orig;
        if resp.double_clicked() && !tool_on {
            let n = resp.interact_pointer_pos().map(|p| self.norm_at(rect, img, p));
            if n.map_or(true, |n| self.layer_at(n).is_none()) {
                self.fit = true;
            }
        }
        if self.fit {
            self.zoom = fit_zoom;
            self.offset = (rect.size() - img * fit_zoom) / 2.0;
        }
        if resp.hovered() {
            let (zd, scroll, hover) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if (zd - 1.0).abs() > 1e-4 {
                let c = hover.unwrap_or(rect.center()) - rect.min;
                let nz = (self.zoom * zd).clamp(fit_zoom * 0.1, 64.0);
                self.offset = c - (c - self.offset) * (nz / self.zoom);
                self.zoom = nz;
                self.fit = false;
            } else if scroll != Vec2::ZERO {
                self.offset += scroll;
                self.fit = false;
            }
        }
        // a left-button press on the active rectangle grabs it (edges/corners resize, inside moves), whatever the tool
        if grab_tool && self.mdrag.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                let ir = Rect::from_min_size(rect.min + self.offset, img * self.zoom);
                self.mdrag = self.rect_hit(ir, o);
            }
        }
        // dragging a lasso / brush mask: Cmd / Ctrl + drag, "Move mask" from the menu, or a plain drag on a visible mask with no tool
        if self.mdrag.is_none() && !self.modal_open() && !show_orig && resp.drag_started_by(egui::PointerButton::Primary) {
            if let (Shape::Bitmap(b), Some(o)) = (self.layers.cur().mask.shape.clone(), ui.input(|i| i.pointer.press_origin())) {
                let forced = self.move_mask || ui.input(|i| i.modifiers.command);
                let on_mask = self.tool == MaskTool::Off && self.show_mask && Self::layer_covers(self.layers.cur(), self.norm_at(rect, img, o));
                if forced || on_mask {
                    let n = self.norm_at(rect, img, o);
                    self.mdrag = Some(MaskDrag::MoveBitmap { start: b, origin: Pos2::new(n.x.clamp(0.0, 1.0), n.y.clamp(0.0, 1.0)) });
                }
            }
        }
        let pans = self.mdrag.is_none() && (!tool_on || space || resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle));
        if resp.dragged() && pans {
            self.offset += resp.drag_delta();
            self.fit = false;
        }
        // keep at least ~22% of the picture inside the viewport on every side
        if !self.fit {
            let size = img * self.zoom;
            let m = Vec2::new((0.22 * size.x).min(0.5 * rect.width()), (0.22 * size.y).min(0.5 * rect.height()));
            self.offset.x = self.offset.x.clamp(m.x - size.x, rect.width() - m.x);
            self.offset.y = self.offset.y.clamp(m.y - size.y, rect.height() - m.y);
        }

        let tex = if show_orig { self.orig_tex.as_ref() } else { self.tex.as_ref().or(self.orig_tex.as_ref()) };
        let img_rect = Rect::from_min_size(rect.min + self.offset, img * self.zoom);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        // work table: dot grid + soft shadow and a hairline frame around the picture
        {
            let step = 22.0;
            let col = Color32::from_rgba_unmultiplied(pal().text_dim.r(), pal().text_dim.g(), pal().text_dim.b(), if pal().dark { 46 } else { 90 });
            let x0 = rect.min.x + self.offset.x.rem_euclid(step);
            let y0 = rect.min.y + self.offset.y.rem_euclid(step);
            let mut y = y0;
            while y < rect.max.y {
                let mut x = x0;
                while x < rect.max.x {
                    painter.rect_filled(Rect::from_center_size(Pos2::new(x, y), Vec2::splat(1.6)), 0.0, col);
                    x += step;
                }
                y += step;
            }
            let shadow = egui::epaint::Shadow { offset: [0, 6], blur: 30, spread: 2, color: Color32::from_black_alpha(if pal().dark { 150 } else { 80 }) };
            painter.add(shadow.as_shape(img_rect, 0.0));
        }
        if let Some(t) = tex {
            painter.image(t.id(), img_rect, uv, Color32::WHITE);
        }
        painter.rect_stroke(img_rect.expand(0.5), 0.0, egui::Stroke::new(1.0, pal().panel_stroke), egui::StrokeKind::Outside);
        let split = self.compare && !show_orig && self.tex.is_some();
        if split {
            if let Some(o) = &self.orig_tex {
                let vert = self.compare_vertical;
                let pos = self.compare_pos.clamp(0.0, 1.0);
                let (line, side, hit) = if vert {
                    let x = rect.min.x + rect.width() * pos;
                    (
                        [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
                        Rect::from_min_max(rect.min, Pos2::new(x, rect.max.y)),
                        Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(16.0, rect.height())),
                    )
                } else {
                    let y = rect.min.y + rect.height() * pos;
                    (
                        [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                        Rect::from_min_max(rect.min, Pos2::new(rect.max.x, y)),
                        Rect::from_center_size(Pos2::new(rect.center().x, y), Vec2::new(rect.width(), 16.0)),
                    )
                };
                // original on the left / top side, result on the other
                painter.with_clip_rect(side).image(o.id(), img_rect, uv, Color32::WHITE);
                let h = ui.interact(hit, egui::Id::NULL.with("compare_handle"), Sense::drag());
                if h.hovered() || h.dragged() {
                    ui.ctx().set_cursor_icon(if vert { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                }
                if h.dragged() {
                    if let Some(p) = h.interact_pointer_pos() {
                        self.compare_pos = if vert { (p.x - rect.min.x) / rect.width() } else { (p.y - rect.min.y) / rect.height() }.clamp(0.0, 1.0);
                    }
                }
                let hot = h.hovered() || h.dragged();
                // dark halo under a white line: readable over both bright and dark pixels, in either theme
                let w = if hot { 3.0 } else { 2.0 };
                painter.line_segment(line, egui::Stroke::new(w + 2.5, Color32::from_black_alpha(110)));
                painter.line_segment(line, egui::Stroke::new(w, Color32::WHITE));
                let mid = Pos2::new((line[0].x + line[1].x) / 2.0, (line[0].y + line[1].y) / 2.0);
                painter.circle(mid, 10.5, Color32::from_black_alpha(110), egui::Stroke::NONE);
                painter.circle(mid, 9.0, pal().panel, egui::Stroke::new(2.0, if pal().dark { Color32::WHITE } else { pal().accent }));
                let tag = |pt: Pos2, al: egui::Align2, t: &str| {
                    let g = painter.layout_no_wrap(t.into(), egui::FontId::proportional(12.0), pal().text);
                    let r = al.anchor_size(pt, g.size());
                    let bg = r.expand2(Vec2::new(6.0, 3.0));
                    painter.rect_filled(bg, 5.0, pal().panel);
                    painter.rect_stroke(bg, 5.0, egui::Stroke::new(1.0, pal().panel_stroke), egui::StrokeKind::Inside);
                    painter.galley(r.min, g, pal().text);
                };
                if vert {
                    tag(Pos2::new(line[0].x - 12.0, rect.max.y - 16.0), egui::Align2::RIGHT_BOTTOM, tr(Tx::Before));
                    tag(Pos2::new(line[0].x + 12.0, rect.max.y - 16.0), egui::Align2::LEFT_BOTTOM, tr(Tx::After));
                } else {
                    tag(Pos2::new(rect.max.x - 16.0, line[0].y - 12.0), egui::Align2::RIGHT_BOTTOM, tr(Tx::Before));
                    tag(Pos2::new(rect.max.x - 16.0, line[0].y + 12.0), egui::Align2::RIGHT_TOP, tr(Tx::After));
                }
            }
        }
        let mut changed = false;
        if !show_orig {
            changed = self.mask_overlay_and_edit(ui, &resp, &painter, img_rect, tool_on && !space);
            if grab_tool && self.mdrag.is_none() {
                self.hover_cursor(ui, &resp, img_rect);
            }
            if self.move_mask && self.mdrag.is_none() && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            // click on another zone selects its layer
            if grab_tool && resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.select_layer_at(self.norm_at(rect, img, p));
                }
            }
            if resp.secondary_clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.select_layer_at(self.norm_at(rect, img, p));
                }
            }
            changed |= self.canvas_menu(&resp);
        }
        // floating "Fit" when the picture is mostly out of view
        if !self.fit {
            let vis = img_rect.intersect(rect);
            let frac = vis.width().max(0.0) * vis.height().max(0.0) / (img_rect.width() * img_rect.height()).max(1.0);
            if frac < 0.6 {
                let pos = rect.right_bottom() - Vec2::new(70.0, 44.0);
                let mut fit = false;
                egui::Area::new(egui::Id::NULL.with("fit_hud")).order(egui::Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
                    let b = egui::Button::new(bold(tr(Tx::FitBtn)).color(if pal().dark { Color32::WHITE } else { pal().text }))
                        .fill(pal().panel)
                        .stroke(egui::Stroke::new(1.0, pal().accent_hover))
                        .corner_radius(egui::CornerRadius::same(8));
                    fit = ui.add(b).on_hover_text(tr(Tx::MenuFit)).clicked();
                });
                if fit {
                    self.fit = true;
                }
            }
        }
        let badge = if show_orig { Some(tr(Tx::OriginalBadge)) } else if self.busy { Some(tr(Tx::RenderingBadge)) } else { None };
        if let Some(b) = badge {
            let pos = rect.left_top() + Vec2::new(12.0, 10.0);
            let g = painter.layout_no_wrap(b.into(), egui::FontId::proportional(13.0), pal().text);
            let bg = Rect::from_min_size(pos, g.size()).expand2(Vec2::new(8.0, 4.0));
            painter.rect_filled(bg, 6.0, pal().panel);
            painter.rect_stroke(bg, 6.0, egui::Stroke::new(1.0, pal().panel_stroke), egui::StrokeKind::Inside);
            painter.galley(pos, g, pal().text);
        }
        changed
    }

    /// Draw the active layer's mask over the picture and, with a tool selected, let the mouse edit it.
    /// Returns true when the mask changed.
    fn mask_overlay_and_edit(&mut self, ui: &mut egui::Ui, resp: &egui::Response, painter: &egui::Painter, img_rect: Rect, editing: bool) -> bool {
        let (iw, ih) = match &self.src { Some(s) => (s.full.w, s.full.h), None => return false };
        let size = img_rect.size();
        let to_n = |p: Pos2| Pos2::new(((p.x - img_rect.min.x) / size.x).clamp(0.0, 1.0), ((p.y - img_rect.min.y) / size.y).clamp(0.0, 1.0));
        let to_s = |p: Pos2| Pos2::new(img_rect.min.x + p.x * size.x, img_rect.min.y + p.y * size.y);
        let mut changed = false;
        let tool = self.tool;
        let handles = matches!(tool, MaskTool::Off | MaskTool::Rect) && !self.modal_open();

        // ── editing ──
        if editing || self.mdrag.is_some() {
            let primary = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
            if editing && (resp.hovered() || self.mdrag.is_some()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            let mods = ui.input(|i| i.modifiers);
            let cur = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.latest_pos())).map(to_n);
            if editing && self.mdrag.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
                let origin = ui.input(|i| i.pointer.press_origin()).map(to_n).or(cur);
                if let Some(o) = origin {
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
                                    _ => { m.invert = false; Bitmap::filled(bw, bh, 0) }
                                };
                                m.shape = Shape::Bitmap(Arc::new(bm));
                            }
                            MaskDrag::Brush(o)
                        }
                    });
                    if matches!(self.mdrag, Some(MaskDrag::Brush(_))) {
                        // dab at the start point
                        if let Some(o) = origin { changed |= self.brush_to(o, o, mods.alt, iw, ih); }
                    }
                }
            }
            if let (Some(c), true) = (cur, resp.dragged_by(egui::PointerButton::Primary)) {
                match &mut self.mdrag {
                    Some(MaskDrag::NewRect(a)) => {
                        let a = *a;
                        let mut c = c;
                        if mods.shift {
                            let (dx, dy) = ((c.x - a.x) * iw as f32, (c.y - a.y) * ih as f32);
                            let max_x = if dx >= 0.0 { (1.0 - a.x) * iw as f32 } else { a.x * iw as f32 };
                            let max_y = if dy >= 0.0 { (1.0 - a.y) * ih as f32 } else { a.y * ih as f32 };
                            let sq = dx.abs().max(dy.abs()).min(max_x).min(max_y);
                            c = Pos2::new(a.x + dx.signum() * sq / iw as f32, a.y + dy.signum() * sq / ih as f32);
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
                        if e[0] { r[0] = c.x; }
                        if e[2] { r[2] = c.x; }
                        if e[1] { r[1] = c.y; }
                        if e[3] { r[3] = c.y; }
                        changed |= self.set_rect([r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]);
                    }
                    Some(MaskDrag::Lasso(pts)) => {
                        if pts.last().map_or(true, |l| (l.x - c.x).hypot(l.y - c.y) > 0.002) {
                            pts.push(c);
                        }
                    }
                    Some(MaskDrag::MoveBitmap { start, origin }) => {
                        let (dx, dy) = (((c.x - origin.x) * start.w as f32).round() as i32, ((c.y - origin.y) * start.h as f32).round() as i32);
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
                        changed |= self.brush_to(l, c, mods.alt, iw, ih);
                    }
                    None => {}
                }
            }
            if matches!(self.mdrag, Some(MaskDrag::MoveBitmap { .. })) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            let released = resp.drag_stopped_by(egui::PointerButton::Primary) || (!primary && self.mdrag.is_some());
            if released {
                if let Some(MaskDrag::Lasso(pts)) = self.mdrag.take() {
                    if pts.len() >= 3 {
                        changed |= self.apply_lasso(&pts, mods, iw, ih);
                    }
                }
                if matches!(self.mdrag, Some(MaskDrag::MoveBitmap { .. })) {
                    self.move_mask = false;
                }
                self.mdrag = None;
            }
            // live lasso path
            if let Some(MaskDrag::Lasso(pts)) = &self.mdrag {
                let line: Vec<Pos2> = pts.iter().copied().chain(pts.first().copied()).map(to_s).collect();
                painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(3.5, Color32::from_black_alpha(120))));
                painter.add(egui::Shape::line(line, egui::Stroke::new(1.8, pal().accent_hover)));
            }
            // brush cursor
            if editing && tool == MaskTool::Brush && resp.hovered() {
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                    let r = self.brush_pct as f32 / 100.0 * iw.min(ih) as f32 / 2.0 * (size.x / iw as f32);
                    painter.circle_stroke(p, r, egui::Stroke::new(3.0, Color32::from_black_alpha(120)));
                    painter.circle_stroke(p, r, egui::Stroke::new(1.5, pal().accent_hover));
                }
            }
        }

        // ── overlay of the active layer's mask ──
        let mask = self.layers.cur().mask.clone();
        if !self.show_mask && !editing {
            return changed;
        }
        let tint = pal().accent;
        let fill = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 70);
        let halo = egui::Stroke::new(3.5, Color32::from_black_alpha(120));
        let line = egui::Stroke::new(1.6, pal().accent_hover);
        match &mask.shape {
            Shape::Rect(r) => {
                let rr = Rect::from_min_max(to_s(Pos2::new(r[0], r[1])), to_s(Pos2::new(r[2], r[3])));
                if mask.invert {
                    let p = painter.with_clip_rect(img_rect);
                    p.rect_filled(Rect::from_min_max(img_rect.min, Pos2::new(img_rect.max.x, rr.min.y)), 0.0, fill);
                    p.rect_filled(Rect::from_min_max(Pos2::new(img_rect.min.x, rr.max.y), img_rect.max), 0.0, fill);
                    p.rect_filled(Rect::from_min_max(Pos2::new(img_rect.min.x, rr.min.y), Pos2::new(rr.min.x, rr.max.y)), 0.0, fill);
                    p.rect_filled(Rect::from_min_max(Pos2::new(rr.max.x, rr.min.y), Pos2::new(img_rect.max.x, rr.max.y)), 0.0, fill);
                } else {
                    painter.rect_filled(rr, 0.0, fill);
                }
                painter.rect_stroke(rr, 0.0, halo, egui::StrokeKind::Middle);
                painter.rect_stroke(rr, 0.0, line, egui::StrokeKind::Middle);
                if handles {
                    let c = rr.center();
                    for pt in [rr.left_top(), rr.right_top(), rr.left_bottom(), rr.right_bottom(),
                               Pos2::new(c.x, rr.min.y), Pos2::new(c.x, rr.max.y), Pos2::new(rr.min.x, c.y), Pos2::new(rr.max.x, c.y)] {
                        let h = Rect::from_center_size(pt, Vec2::splat(7.0));
                        painter.rect_filled(h, 1.5, pal().panel);
                        painter.rect_stroke(h, 1.5, egui::Stroke::new(1.5, pal().accent_hover), egui::StrokeKind::Inside);
                    }
                }
            }
            Shape::Bitmap(_) => {
                let dark = pal().dark;
                let stale = !matches!(&self.mask_tex, Some((id, m, d, _)) if *id == self.layers.cur().id && *m == mask && *d == dark);
                if stale {
                    if let Some(ci) = mask.overlay(tint) {
                        let id = self.layers.cur().id;
                        match self.mask_tex.take() {
                            Some((_, _, _, mut t)) => { t.set(ci, TextureOptions::LINEAR); self.mask_tex = Some((id, mask.clone(), dark, t)); }
                            None => {
                                let t = ui.ctx().load_texture("mask", ci, TextureOptions::LINEAR);
                                self.mask_tex = Some((id, mask.clone(), dark, t));
                            }
                        }
                    }
                }
                if let Some((_, _, _, t)) = &self.mask_tex {
                    painter.image(t.id(), img_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            }
            Shape::Full => {}
        }
        changed
    }

    /// Screen point → normalized image coordinates (not clamped).
    fn norm_at(&self, rect: Rect, img: Vec2, p: Pos2) -> Pos2 {
        let q = (p - rect.min - self.offset) / (img * self.zoom);
        Pos2::new(q.x, q.y)
    }

    /// Does this layer's mask contain the normalized point? Layers without a (non-inverted) shape never claim a click.
    fn layer_covers(l: &Layer, n: Pos2) -> bool {
        if !l.visible || n.x < 0.0 || n.y < 0.0 || n.x > 1.0 || n.y > 1.0 {
            return false;
        }
        let inside = match &l.mask.shape {
            Shape::Full => return false,
            Shape::Rect(r) => n.x >= r[0] && n.x <= r[2] && n.y >= r[1] && n.y <= r[3],
            Shape::Bitmap(b) => {
                let (x, y) = (((n.x * b.w as f32) as u32).min(b.w - 1), ((n.y * b.h as f32) as u32).min(b.h - 1));
                b.data[(y * b.w + x) as usize] >= 128
            }
        };
        inside != l.mask.invert
    }

    /// Topmost visible zone under the point.
    fn layer_at(&self, n: Pos2) -> Option<usize> {
        self.layers.list.iter().rposition(|l| Self::layer_covers(l, n))
    }

    /// Make the zone under the point active (the active layer wins when it covers the point too).
    fn select_layer_at(&mut self, n: Pos2) {
        let act = self.layers.active.min(self.layers.list.len() - 1);
        if Self::layer_covers(&self.layers.list[act], n) {
            return;
        }
        if let Some(i) = self.layer_at(n) {
            self.layers.active = i;
        }
    }

    /// Edges / inside of the active rectangle under the screen point `o` (`ir` = picture rect on screen).
    fn rect_hit(&self, ir: Rect, o: Pos2) -> Option<MaskDrag> {
        let Shape::Rect(r) = &self.layers.cur().mask.shape else { return None };
        let size = ir.size();
        let to_s = |x: f32, y: f32| Pos2::new(ir.min.x + x * size.x, ir.min.y + y * size.y);
        let tol = 7.0;
        let (a, b) = (to_s(r[0], r[1]), to_s(r[2], r[3]));
        let in_y = o.y >= a.y - tol && o.y <= b.y + tol;
        let in_x = o.x >= a.x - tol && o.x <= b.x + tol;
        let e = [
            in_y && (o.x - a.x).abs() <= tol,
            in_x && (o.y - a.y).abs() <= tol,
            in_y && (o.x - b.x).abs() <= tol,
            in_x && (o.y - b.y).abs() <= tol,
        ];
        if e.iter().any(|v| *v) {
            Some(MaskDrag::Resize { start: *r, edges: e })
        } else if o.x > a.x && o.x < b.x && o.y > a.y && o.y < b.y {
            let n = Pos2::new(((o.x - ir.min.x) / size.x).clamp(0.0, 1.0), ((o.y - ir.min.y) / size.y).clamp(0.0, 1.0));
            Some(MaskDrag::Move { start: *r, origin: n })
        } else {
            None
        }
    }

    /// Resize / grab cursor over the active rectangle (also while dragging it).
    fn hover_cursor(&self, ui: &egui::Ui, resp: &egui::Response, ir: Rect) {
        use egui::CursorIcon as C;
        let probe = match &self.mdrag {
            Some(d) => Some(match d {
                MaskDrag::Resize { start, edges } => Some(MaskDrag::Resize { start: *start, edges: *edges }),
                MaskDrag::Move { start, origin } => Some(MaskDrag::Move { start: *start, origin: *origin }),
                _ => None,
            }),
            None if resp.hovered() => ui.input(|i| i.pointer.hover_pos()).map(|p| self.rect_hit(ir, p)),
            None => None,
        };
        let icon = match probe.flatten() {
            Some(MaskDrag::Resize { edges: e, .. }) => match (e[0] || e[2], e[1] || e[3]) {
                (true, true) => if e[0] == e[1] { C::ResizeNwSe } else { C::ResizeNeSw },
                (true, false) => C::ResizeHorizontal,
                _ => C::ResizeVertical,
            },
            Some(MaskDrag::Move { .. }) => if self.mdrag.is_some() { C::Grabbing } else { C::Grab },
            _ => return,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    /// Right-click / two-finger-tap menu. Returns true when the layer stack changed.
    fn canvas_menu(&mut self, resp: &egui::Response) -> bool {
        let mut changed = false;
        let mut copy = false;
        let mut fit = false;
        resp.clone().context_menu(|ui| {
            let m = self.layers.cur().mask.clone();
            if ui.button(tr(Tx::MenuEditFrame)).clicked() {
                self.tool = MaskTool::Rect;
                if matches!(m.shape, Shape::Full) {
                    self.layers.cur_mut().mask.shape = Shape::Rect([0.25, 0.25, 0.75, 0.75]);
                    changed = true;
                }
                ui.close();
            }
            if ui.add_enabled(matches!(m.shape, Shape::Bitmap(_)), egui::Button::new(tr(Tx::MenuMoveMask))).clicked() {
                self.move_mask = true;
                self.info(tr(Tx::MoveMaskHint));
                ui.close();
            }
            if ui.add_enabled(!matches!(m.shape, Shape::Full), egui::Button::new(tr(Tx::MenuInvertMask))).clicked() {
                let mk = &mut self.layers.cur_mut().mask;
                mk.invert = !mk.invert;
                changed = true;
                ui.close();
            }
            if ui.add_enabled(!m.is_default(), egui::Button::new(tr(Tx::MaskResetTip))).clicked() {
                self.layers.cur_mut().mask = Mask::default();
                changed = true;
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(self.layers.list.len() < MAX_LAYERS, egui::Button::new(tr(Tx::LayerDup))).clicked() {
                self.dup_layer(self.layers.active);
                changed = true;
                ui.close();
            }
            if ui.add_enabled(self.layers.list.len() > 1, egui::Button::new(egui::RichText::new(tr(Tx::LayerDel)).color(pal().error))).clicked() {
                self.layers.delete_active();
                self.mdrag = None;
                changed = true;
                ui.close();
            }
            ui.separator();
            if ui.button(tr(Tx::CopyBtn)).clicked() {
                copy = true;
                ui.close();
            }
            if ui.button(tr(Tx::MenuFit)).clicked() {
                fit = true;
                ui.close();
            }
        });
        if copy {
            self.copy_result();
        }
        if fit {
            self.fit = true;
        }
        changed
    }

    fn set_rect(&mut self, r: [f32; 4]) -> bool {
        let r = r.map(|v| v.clamp(0.0, 1.0));
        if r[2] - r[0] < 0.003 || r[3] - r[1] < 0.003 {
            return false;
        }
        let m = &mut self.layers.cur_mut().mask;
        let new = Shape::Rect(r);
        if m.shape == new { return false; }
        m.shape = new;
        true
    }

    /// Paint (or erase with `alt`) a stroke segment into the active bitmap mask; points are normalized.
    fn brush_to(&mut self, a: Pos2, b: Pos2, alt: bool, iw: u32, ih: u32) -> bool {
        let pct = self.brush_pct as f32 / 100.0;
        let m = &mut self.layers.cur_mut().mask;
        let inv = m.invert;
        let Shape::Bitmap(arc) = &mut m.shape else { return false };
        let bm = Arc::make_mut(arc);
        let (bw, bh) = (bm.w as f32, bm.h as f32);
        let r = pct * (iw.min(ih) as f32 * bw / iw as f32) / 2.0;
        let v = if !alt != inv { 255 } else { 0 };
        bm.stroke((a.x * bw, a.y * bh), (b.x * bw, b.y * bh), r.max(0.6), v);
        true
    }

    /// Fill the lasso contour into the mask: replace, Shift = add, Alt = subtract.
    fn apply_lasso(&mut self, pts: &[Pos2], mods: egui::Modifiers, iw: u32, ih: u32) -> bool {
        let m = &mut self.layers.cur_mut().mask;
        let (bw, bh) = match &m.shape { Shape::Bitmap(b) => (b.w, b.h), _ => mask_dims(iw, ih) };
        let poly: Vec<(f32, f32)> = pts.iter().map(|p| (p.x * bw as f32, p.y * bh as f32)).collect();
        let fill = Bitmap::polygon(bw, bh, &poly);
        let mut base = match &m.shape {
            Shape::Bitmap(b) => (**b).clone(),
            Shape::Rect(r) => Bitmap::from_rect(bw, bh, *r),
            Shape::Full => { m.invert = false; Bitmap::filled(bw, bh, 0) }
        };
        let inv = m.invert;
        for (d, p) in base.data.iter_mut().zip(&fill.data) {
            let (eff, p) = ((*d != 0) != inv, *p != 0);
            let ne = if mods.alt { eff && !p } else if mods.shift { eff || p } else { p };
            *d = if ne != inv { 255 } else { 0 };
        }
        m.shape = Shape::Bitmap(Arc::new(base));
        true
    }
}
