use super::*;

#[derive(Default)]
struct Texture(Option<(ImageId, u32, u32)>);
impl Texture {
    fn clear(&mut self, ctx: &mut Context) {
        if let Some((i, ..)) = self.0.take() {
            ctx.remove_image(i);
        }
    }
    fn set(&mut self, ctx: &mut Context, w: u32, h: u32, pixels: Vec<u8>) {
        if let Some((i, ow, oh)) = self.0 {
            if (w, h) == (ow, oh) {
                ctx.update_image(i, w, h, pixels);
                return;
            }
        }
        self.clear(ctx);
        self.0 = Some((ctx.add_image(w, h, pixels), w, h));
    }
    fn draw(&self, ui: &mut Ui, r: Rect, clip: Rect, pixel: bool, tint: Color) {
        let Some((i, ..)) = self.0 else { return };
        let uv = rect(0., 0., 1., 1.);
        let mut p = ui.painter();
        p.clip = p.clip.intersect(clip);
        if pixel {
            p.image_nearest(r, 0., i, uv, tint);
        } else {
            p.image(r, 0., i, uv, tint);
        }
    }
}

#[derive(Default)]
pub(super) struct Canvas {
    source: Option<u64>,
    result: Option<u64>,
    orig: Texture,
    rendered: Texture,
    mask: Texture,
    overlay: Option<Mask>,
    pub zoom: f32,
    offset: Vec2,
    pub actual_size: bool,
    aux_pan: bool,
    pan_origin: Vec2,
    pan_offset: Vec2,
    secondary_drag: bool,
    pan: bool,
    wipe: bool,
    moved: bool,
}
fn normalized(r: Rect, p: Vec2) -> Point {
    Point::new((p.x - r.min.x) / r.width(), (p.y - r.min.y) / r.height())
}
fn bounded(r: Rect, p: Vec2) -> Point {
    normalized(r, p.max(r.min).min(r.max))
}
fn screen(r: Rect, p: Point) -> Vec2 {
    r.min + vec2(p.x * r.width(), p.y * r.height())
}
fn rectangle(r: Rect, a: [f32; 4]) -> Rect {
    Rect {
        min: screen(r, Point::new(a[0], a[1])),
        max: screen(r, Point::new(a[2], a[3])),
    }
}
fn hit(e: &Editor, ir: Rect, o: Vec2) -> Option<MaskDrag> {
    let Shape::Rect(r) = e.layers.cur().mask.shape else {
        return None;
    };
    let rr = rectangle(ir, r);
    if !rr.expand(7.).contains(o) {
        return None;
    }
    let edges = [
        (o.x - rr.left()).abs() <= 7.,
        (o.y - rr.top()).abs() <= 7.,
        (o.x - rr.right()).abs() <= 7.,
        (o.y - rr.bottom()).abs() <= 7.,
    ];
    if edges.contains(&true) {
        Some(MaskDrag::Resize { start: r, edges })
    } else {
        Some(MaskDrag::Move {
            start: r,
            origin: bounded(ir, o),
        })
    }
}
fn cursor(drag: Option<&MaskDrag>, active: bool, editing: bool) -> Cursor {
    match drag {
        Some(MaskDrag::Resize {
            edges: [l, t, r, b], ..
        }) if *l && *t || *r && *b => Cursor::ResizeNwSe,
        Some(MaskDrag::Resize {
            edges: [l, t, r, b], ..
        }) if *l && *b || *r && *t => Cursor::ResizeNeSw,
        Some(MaskDrag::Resize {
            edges: [l, _, r, _], ..
        }) if *l || *r => Cursor::ResizeHorizontal,
        Some(MaskDrag::Resize { .. }) => Cursor::ResizeVertical,
        Some(MaskDrag::Move { .. } | MaskDrag::MoveBitmap { .. }) => {
            if active {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            }
        }
        _ if editing => Cursor::Crosshair,
        _ if active => Cursor::Grabbing,
        _ => Cursor::Grab,
    }
}
impl Canvas {
    pub fn show(&mut self, ctx: &mut Context, e: &mut Editor, view: Rect, typing: bool) -> bool {
        let all = ctx.screen;
        let (a, b) = if ctx.theme.dark {
            (0x121822, 0x262034)
        } else {
            (0xe1edf9, 0xf3e9f3)
        };
        ctx.background()
            .gradient(all.expand(64.), 0., Color::hex(a), Color::hex(b), vec2(0.65, 0.35));
        let Some(src) = e.src.clone() else {
            region(ctx, "empty", view, |ui| {
                let style = TextStyle::new(17.).weight(Weight::Semibold).wrap(view.width() - 16.);
                let layout = ui.layout_text(tr(Tx::DropHint), &style);
                let ink = ui.surface.text_color();
                ui.painter().text_centered(view, &layout, ink, 1.);
            });
            return false;
        };
        let (iw, ih) = (src.full.w, src.full.h);
        let size = vec2(iw as f32, ih as f32);
        if self.source != Some(src.id) {
            self.source = Some(src.id);
            self.result = None;
            self.rendered.clear(ctx);
            self.orig.set(ctx, iw, ih, rgba(&src.full));
            self.pan = false;
            self.wipe = false;
            self.aux_pan = false;
        }
        if let Some((g, r)) = &e.result {
            if self.result != Some(*g) {
                self.rendered
                    .set(ctx, iw, ih, e.pixels.take().unwrap_or_else(|| rgba(r)));
                self.result = Some(*g);
            }
        }
        if self.actual_size {
            self.zoom = 1. / ctx.pixels_per_point;
            self.offset = Vec2::ZERO;
            e.fit = false;
            self.actual_size = false;
        }
        let fit = (view.width() / size.x).min(view.height() / size.y).max(0.001);
        if e.fit {
            self.zoom = fit;
            self.offset = Vec2::ZERO;
        }
        let mut changed = false;
        region(ctx, "canvas", all, |ui| {
            let mut r = ui.interact(ui.make_id("picture"), all, Sense::Drag);
            let i = &ui.ctx.input;
            let mods = i.modifiers;
            let p = i.pointer.unwrap_or(i.press_origin);
            let active = !e.modal_open() && i.focused;
            let over = r.hovered && active;
            let tool = e.tool != MaskTool::Off;
            let space = tool && !typing && i.key_down(Key::Space);
            let original =
                over && !typing && !space && shortcuts::held(ui.ctx, e.settings.shortcut(Action::ShowOriginal));
            let edit = tool && !space && !original;
            let grab = matches!(e.tool, MaskTool::Off | MaskTool::Rect)
                && (e.show_mask || e.tool == MaskTool::Rect)
                && !space
                && !original;
            let vertical = e.compare_vertical;
            let split = |pos: f32| {
                if vertical {
                    view.left() + view.width() * pos
                } else {
                    view.top() + view.height() * pos
                }
            };
            let divider = if vertical { p.x } else { p.y };
            let near = e.compare && !original && (divider - split(e.compare_pos)).abs() < 9.;
            if !active {
                self.pan = false;
                self.aux_pan = false;
                self.wipe = false;
                e.mdrag = None;
            }
            if over && (i.middle_pressed || i.secondary_pressed) {
                self.aux_pan = true;
                self.pan_origin = p;
                self.pan_offset = self.offset;
                self.secondary_drag = i.middle_pressed;
            }
            let owned_secondary = self.aux_pan;
            if self.aux_pan {
                let delta = p - self.pan_origin;
                self.secondary_drag |= delta.length() >= 5.;
                if self.secondary_drag && delta != Vec2::ZERO {
                    self.offset = self.pan_offset + delta;
                    e.fit = false;
                }
                if !i.middle_down && !i.secondary_down {
                    self.aux_pan = false;
                }
            }
            if over && !r.held && !self.aux_pan {
                let z = if mods.command || mods.ctrl {
                    (i.scroll.y * 0.005).exp()
                } else {
                    1.
                } * i.zoom_delta;
                if (z - 1.).abs() > 1e-5 && z.is_finite() {
                    let next = (self.zoom * z).clamp(fit * 0.1, 64f32.max(fit));
                    let anchor = p - view.center();
                    self.offset = anchor - (anchor - self.offset) * (next / self.zoom);
                    self.zoom = next;
                    e.fit = false;
                } else if i.scroll != Vec2::ZERO {
                    self.offset += i.scroll;
                    e.fit = false;
                }
            }
            let ir = Rect::from_center_size(view.center() + self.offset, size * self.zoom);
            if r.pressed && active {
                self.moved = false;
                self.wipe = near;
                let o = i.press_origin;
                let n = normalized(ir, o);
                if r.double_clicked && !tool && e.layer_at(n).is_none() {
                    e.fit = true;
                    ui.ctx.cursor = Cursor::Grab;
                } else if !self.wipe && !original && !space {
                    if grab {
                        e.mdrag = hit(e, ir, o);
                    }
                    if let Shape::Bitmap(b) = &e.layers.cur().mask.shape {
                        if e.move_mask
                            || mods.command
                            || (!tool && e.show_mask && Editor::layer_covers(e.layers.cur(), n))
                        {
                            e.mdrag = Some(MaskDrag::MoveBitmap {
                                start: b.clone(),
                                origin: bounded(ir, o),
                            });
                        }
                    }
                    if e.mdrag.is_none() && edit && ir.contains(o) {
                        changed |= e.begin_mask(bounded(ir, o), iw, ih, mods.alt);
                    }
                }
                self.pan = !self.wipe && e.mdrag.is_none() && (!edit || space);
            }
            if active && (r.held || r.released) {
                self.moved |= (p - i.press_origin).length() > 2.;
                if self.wipe {
                    e.compare_pos = if vertical {
                        (p.x - view.left()) / view.width()
                    } else {
                        (p.y - view.top()) / view.height()
                    }
                    .clamp(0., 1.);
                } else if self.pan && !r.pressed && r.delta != Vec2::ZERO {
                    self.offset += r.delta;
                    e.fit = false;
                } else if self.moved && i.delta != Vec2::ZERO && e.mdrag.is_some() && i.pointer.is_some() {
                    changed |= e.drag_mask(bounded(ir, p), iw, ih, mods.shift, mods.alt);
                }
            }
            if r.released || (!i.down && e.mdrag.is_some()) {
                if active {
                    changed |= e.end_mask(iw, ih, mods.shift, mods.alt);
                }
                self.pan = false;
                self.wipe = false;
            }
            r.secondary_clicked &= over && owned_secondary;
            if r.secondary_clicked || (over && r.clicked && !self.moved && grab && !near) {
                e.select_layer_at(normalized(ir, p));
            }
            if over || r.held || self.aux_pan {
                let probe = if grab { hit(e, ir, p) } else { None };
                ui.ctx.cursor = if self.wipe || near && !r.held {
                    if vertical {
                        Cursor::ResizeHorizontal
                    } else {
                        Cursor::ResizeVertical
                    }
                } else if self.aux_pan || self.pan {
                    Cursor::Grabbing
                } else {
                    cursor(e.mdrag.as_ref().or(probe.as_ref()), r.held, edit && !e.move_mask)
                };
            }
            let extent = size * self.zoom;
            let limit = (extent + view.size()) * 0.5 - (extent * 0.22).min(view.size() * 0.5);
            self.offset = self.offset.max(-limit).min(limit);
            let ir = Rect::from_center_size(view.center() + self.offset, extent);
            let split = split(e.compare_pos);
            if original || self.result.is_none() {
                self.orig.draw(ui, ir, all, e.nearest, Color::WHITE);
            } else {
                self.rendered.draw(ui, ir, all, e.nearest, Color::WHITE);
                if e.compare {
                    let mut before = all;
                    if vertical {
                        before.max.x = split;
                    } else {
                        before.max.y = split;
                    }
                    self.orig.draw(ui, ir, before, e.nearest, Color::WHITE);
                    let (a, b) = if vertical {
                        (vec2(split, 0.), vec2(split, all.bottom()))
                    } else {
                        (vec2(0., split), vec2(all.right(), split))
                    };
                    let mut draw = ui.painter();
                    draw.line(a, b, 4., Color::black(0.5));
                    draw.line(a, b, if near { 2.5 } else { 1.5 }, Color::WHITE);
                    let center = if vertical {
                        vec2(split, view.center().y)
                    } else {
                        vec2(view.center().x, split)
                    };
                    draw.fill(
                        Rect::from_center_size(center, if vertical { vec2(9., 36.) } else { vec2(36., 9.) }),
                        Corner::Capsule,
                        Color::WHITE,
                    );
                    let at = if vertical {
                        vec2(split, view.bottom() - 18.)
                    } else {
                        vec2(view.right() - 48., split)
                    };
                    let off = if vertical { vec2(43., 0.) } else { vec2(0., 17.) };
                    badge(ui, at - off, tr(Tx::Before));
                    badge(ui, at + off, tr(Tx::After));
                }
            }
            if !original && (edit || e.show_mask) {
                self.paint_mask(ui, e, ir, grab);
            }
            if over && edit && e.tool == MaskTool::Brush {
                let d = extent.x.min(extent.y) * e.brush_pct as f32 / 100.;
                let ring = Rect::from_center_size(p, Vec2::splat(d));
                ui.painter().stroke(ring, Corner::Capsule, 3., Color::black(0.65));
                ui.painter().stroke(ring, Corner::Capsule, 1., Color::WHITE);
            }
            if original || e.busy {
                badge(
                    ui,
                    view.min + vec2(62., 17.),
                    tr(if original {
                        Tx::OriginalBadge
                    } else {
                        Tx::RenderingBadge
                    }),
                );
            }
            context_menu(ui.ctx, &r, 260., |ui| {
                let mut close = true;
                let m = &e.layers.cur().mask;
                if ui.add(MenuItem::new(tr(Tx::MenuEditFrame))).clicked() {
                    e.tool = MaskTool::Rect;
                    if matches!(m.shape, Shape::Full) {
                        e.layers.cur_mut().mask.shape = Shape::Rect([0.25, 0.25, 0.75, 0.75]);
                        changed = true;
                    }
                } else if matches!(m.shape, Shape::Bitmap(_)) && ui.add(MenuItem::new(tr(Tx::MenuMoveMask))).clicked() {
                    e.move_mask = true;
                    e.info(tr(Tx::MoveMaskHint));
                } else if ui.add(MenuItem::new(tr(Tx::MenuInvertMask))).clicked() {
                    e.layers.cur_mut().mask.invert = !m.invert;
                    changed = true;
                } else if ui.add(MenuItem::new(tr(Tx::MaskReset))).clicked() {
                    e.layers.cur_mut().mask = Mask::default();
                    changed = true;
                } else if e.layers.list.len() < MAX_LAYERS && ui.add(MenuItem::new(tr(Tx::LayerDup))).clicked() {
                    e.dup_layer(e.layers.active);
                    changed = true;
                } else if e.layers.list.len() > 1 && ui.add(MenuItem::new(tr(Tx::LayerDel)).destructive()).clicked() {
                    e.layers.delete_active();
                    changed = true;
                } else if ui.add(MenuItem::new(tr(Tx::CopyBtn))).clicked() {
                    e.copy_result();
                } else if ui.add(MenuItem::new(tr(Tx::MenuFit))).clicked() {
                    e.fit = true;
                } else {
                    close = false;
                }
                if close {
                    ui.ctx.set_popup(r.id.with("ctx"), false);
                }
            });
        });
        changed
    }
    fn paint_mask(&mut self, ui: &mut Ui, e: &Editor, ir: Rect, grab: bool) {
        let mask = &e.layers.cur().mask;
        let accent = ui.ctx.theme.accent;
        match &mask.shape {
            Shape::Bitmap(b) => {
                if self.overlay.as_ref() != Some(mask) {
                    let pixels = b
                        .data
                        .iter()
                        .flat_map(|&v| [255, 255, 255, if mask.invert { 255 - v } else { v }])
                        .collect();
                    self.mask.set(ui.ctx, b.w, b.h, pixels);
                    self.overlay = Some(mask.clone());
                }
                self.mask.draw(ui, ir, ir, false, accent.alpha(0.42));
            }
            Shape::Rect(a) => {
                let r = rectangle(ir, *a);
                let mut p = ui.painter();
                if mask.invert {
                    p.mask = p.add_mask(r, 0., true, Default::default());
                    p.fill(ir, 0., accent.alpha(0.28));
                    p.mask = 0;
                } else {
                    p.fill(r, 0., accent.alpha(0.28));
                }
                p.stroke(r, 0., 3.5, Color::black(0.5));
                p.stroke(r, 0., 1.6, accent);
                if grab {
                    for x in [r.left(), r.center().x, r.right()] {
                        for y in [r.top(), r.center().y, r.bottom()] {
                            if vec2(x, y) == r.center() {
                                continue;
                            }
                            let knob = Rect::from_center_size(vec2(x, y), Vec2::splat(8.));
                            p.fill(knob, 2., Color::WHITE);
                            p.stroke(knob, 2., 1.5, accent);
                        }
                    }
                }
            }
            Shape::Full => {}
        }
        if let Some(MaskDrag::Lasso(pts)) = &e.mdrag {
            let mut painter = ui.painter();
            for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                let (a, b) = (screen(ir, *a), screen(ir, *b));
                painter.line(a, b, 3.5, Color::black(0.6));
                painter.line(a, b, 1.7, accent);
            }
        }
    }
}
fn badge(ui: &mut Ui, center: Vec2, text: &str) {
    let l = ui.layout_text(text, &TextStyle::new(12.).weight(Weight::Semibold));
    let r = Rect::from_center_size(center, l.size + vec2(16., 8.));
    ui.painter().fill(r, Corner::Capsule, Color::black(0.72));
    ui.painter().text_centered(r, &l, Color::WHITE, 1.);
}
