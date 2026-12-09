use crate::*;

fn section_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(pal().card)
        .stroke(egui::Stroke::new(1.0, pal().card_stroke))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 8))
}

/// A static section: same frame as `section`, with a muted title and no folding.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    section_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 7.0;
            ui.label(bold(title).size(11.5).color(pal().head));
            add(ui)
        })
        .inner
}

/// A collapsible section: a compact clickable header (chevron + title); the fold state is kept per `key`.
pub fn section(ui: &mut egui::Ui, key: &str, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let id = egui::Id::NULL.with(("section", key));
    let mut collapsed = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    section_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 7.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click());
        if resp.clicked() {
            collapsed = !collapsed;
        }
        let col = if resp.hovered() { pal().text } else { pal().head };
        let icon = if collapsed { Icon::ChevronRight } else { Icon::ChevronDown };
        paint_icon(ui.painter(), Rect::from_min_size(rect.left_top() + Vec2::new(-2.0, 1.0), Vec2::splat(16.0)), icon, col);
        ui.painter().text(rect.left_center() + Vec2::new(16.0, 0.0), egui::Align2::LEFT_CENTER, title, egui::FontId::new(11.5, bold_family()), col);
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        if !collapsed {
            add(ui);
        }
    });
    ui.data_mut(|d| d.insert_temp(id, collapsed));
}

/// Vector padlock (no emoji / font glyphs). Returns true when toggled.
pub fn lock_button(ui: &mut egui::Ui, locked: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 20.0), Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr(if *locked { Tx::LockedTip } else { Tx::LockTip }));
    let clicked = resp.clicked();
    if clicked {
        *locked = !*locked;
    }
    let col = if *locked { pal().accent_hover } else if resp.hovered() { pal().text } else { pal().icon_off };
    let p = ui.painter();
    let c = rect.center();
    let body = Rect::from_center_size(c + Vec2::new(0.0, 3.0), Vec2::new(11.0, 8.0));
    let st = egui::Stroke::new(1.5, col);
    if *locked {
        p.rect_filled(body, 2.0, col);
        p.circle_filled(body.center(), 1.3, Color32::from_black_alpha(160));
    } else {
        p.rect_stroke(body, 2.0, st, egui::StrokeKind::Inside);
    }
    let (r, lift) = (3.3, if *locked { 0.0 } else { 3.0 });
    let cx = c.x + if *locked { 0.0 } else { 1.5 };
    let mut pts: Vec<Pos2> = (0..=12)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 - i as f32 / 12.0);
            Pos2::new(cx + r * a.cos(), body.top() - lift - r * a.sin())
        })
        .collect();
    pts.push(Pos2::new(cx + r, body.top() + 0.5)); // right leg reaches into the body
    if *locked {
        pts.insert(0, Pos2::new(cx - r, body.top() + 0.5));
    }
    p.add(egui::Shape::line(pts, st));
    clicked
}

/// Toggle switch.
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(32.0, 18.0), Sense::click());
    resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let rad = rect.height() / 2.0;
    let on_col = if resp.hovered() { pal().accent_hover } else { pal().accent };
    p.rect_filled(rect, rad, pal().track.lerp_to_gamma(on_col, t));
    p.rect_stroke(rect, rad, egui::Stroke::new(1.0, if resp.hovered() { pal().accent_hover } else { pal().card_stroke }), egui::StrokeKind::Inside);
    let kx = egui::lerp((rect.left() + rad)..=(rect.right() - rad), t);
    p.circle_filled(Pos2::new(kx, rect.center().y), rad - 3.5, Color32::WHITE);
    resp
}

/// Small panel-visibility button: an outlined window with the side strip filled while that panel is open.
pub fn panel_toggle(ui: &mut egui::Ui, left: bool, open: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    let hot = resp.hovered();
    let col = if hot { pal().accent_hover } else if open { pal().text } else { pal().icon_off };
    let p = ui.painter();
    p.rect_filled(rect, 5.0, if hot { pal().btn_hover } else { pal().btn });
    let frame = rect.shrink2(Vec2::new(6.0, 5.0));
    p.rect_stroke(frame, 2.0, egui::Stroke::new(1.3, col), egui::StrokeKind::Inside);
    let sw = 5.0;
    let strip = if left {
        Rect::from_min_max(frame.left_top(), Pos2::new(frame.left() + sw, frame.bottom()))
    } else {
        Rect::from_min_max(Pos2::new(frame.right() - sw, frame.top()), frame.right_bottom())
    };
    if open {
        p.rect_filled(strip.shrink(0.8), 1.0, col);
    } else {
        let x = if left { strip.right() } else { strip.left() };
        p.line_segment([Pos2::new(x, frame.top()), Pos2::new(x, frame.bottom())], egui::Stroke::new(1.3, col));
    }
    resp
}

/// Default value and wheel step of a slider.
#[derive(Clone, Copy)]
pub struct SliderOpts {
    pub default: f64,
    pub step: f64,
}

/// `default` is the double-click reset value; `step` is one wheel notch (Shift: ×10, or ×50 for steps >= 100).
pub fn opts(default: f64, step: f64) -> SliderOpts {
    SliderOpts { default, step }
}

/// Trackpad/wheel points that make one step.
const SCROLL_PX_PER_STEP: f32 = 10.0;

/// Mirrors `Settings::scroll_needs_mod` (set every frame by the app).
pub static SCROLL_NEEDS_MOD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Label + exact-value drag box on one row, a flat indigo track below. Optional lock at the left.
/// Hover (track or number) + scroll adjusts smoothly; double-click on the track resets to the default.
pub fn param_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    lock: Option<&mut bool>,
    label: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    suffix: &str,
    o: SliderOpts,
) -> bool {
    let mut changed = false;
    let mut num_hover = false;
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    ui.horizontal(|ui| {
        if let Some(l) = lock {
            lock_button(ui, l);
        }
        ui.label(egui::RichText::new(label).color(pal().text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let speed = if N::INTEGRAL { ((hi - lo) / 400.0).max(1.0) } else { (hi - lo) / 400.0 };
            let mut dv = egui::DragValue::new(value).range(range.clone()).speed(speed).suffix(suffix);
            if !N::INTEGRAL {
                dv = dv.max_decimals(2);
            }
            let r = ui.add(dv);
            changed |= r.changed();
            num_hover = r.hovered() || r.dragged();
        });
    });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::click_and_drag());
    let knob = 6.5;
    let (x0, x1) = (rect.left() + knob, rect.right() - knob);
    let snap = |v: f64| if N::INTEGRAL { v.round() } else { (v * 100.0).round() / 100.0 };
    if resp.is_pointer_button_down_on() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64;
            let nv = N::from_f64(snap(lo + (hi - lo) * t));
            if nv != *value {
                *value = nv;
                changed = true;
            }
        }
    }
    // wheel / trackpad: fractional scroll is accumulated so sensitive trackpads move values predictably
    let hot = resp.hovered() || num_hover;
    let acc_id = resp.id.with("scroll_acc");
    let (modkey, shift) = ui.input(|i| (i.modifiers.alt || i.modifiers.shift, i.modifiers.shift));
    let allowed = modkey || !SCROLL_NEEDS_MOD.load(Ordering::Relaxed);
    if hot && allowed {
        let smooth = ui.input(|i| i.smooth_scroll_delta);
        // with a modifier a mouse wheel may report its motion on the x axis
        let dy = if modkey && smooth.y.abs() < smooth.x.abs() { -smooth.x } else { -smooth.y };
        if dy != 0.0 {
            let acc = ui.data_mut(|d| {
                let a = d.get_temp_mut_or_default::<f32>(acc_id);
                *a += dy;
                let ticks = (*a / SCROLL_PX_PER_STEP).trunc();
                *a -= ticks * SCROLL_PX_PER_STEP;
                ticks
            });
            if acc != 0.0 {
                let mult = if !shift { 1.0 } else if o.step >= 100.0 { 50.0 } else { 10.0 };
                let nv = N::from_f64(snap((value.to_f64() + acc as f64 * o.step * mult).clamp(lo, hi)));
                if nv != *value {
                    *value = nv;
                    changed = true;
                }
            }
            // keep the surrounding ScrollArea from scrolling at the same time
            ui.input_mut(|i| { i.smooth_scroll_delta = Vec2::ZERO; });
        }
    } else {
        ui.data_mut(|d| d.remove::<f32>(acc_id));
    }
    if resp.double_clicked() {
        let nv = N::from_f64(o.default.clamp(lo, hi));
        if nv != *value {
            *value = nv;
            changed = true;
        }
    }
    let t = if hi > lo { ((value.to_f64() - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let hx = egui::lerp(x0..=x1, t);
    let cy = rect.center().y;
    let active = resp.hovered() || resp.dragged();
    let col = if active { pal().accent_hover } else { pal().accent };
    let p = ui.painter();
    let track = Rect::from_min_max(Pos2::new(rect.left() + 1.0, cy - 2.0), Pos2::new(rect.right() - 1.0, cy + 2.0));
    p.rect_filled(track, 2.0, pal().track);
    if hx > track.left() + 1.0 {
        p.rect_filled(Rect::from_min_max(track.left_top(), Pos2::new(hx, track.bottom())), 2.0, col);
    }
    p.circle(Pos2::new(hx, cy), knob, if pal().dark { Color32::from_gray(238) } else { Color32::WHITE }, egui::Stroke::new(2.0, col));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Single-line galley truncated with "…" at `w` points.
pub fn trunc_galley(ui: &egui::Ui, text: &str, font: egui::FontId, col: Color32, w: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(w.max(8.0));
    ui.painter().layout_job(job)
}

/// A flat, left-aligned list row (presets). Returns the row response; click selects, right-click is free for a menu.
pub fn list_row(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 5.0, pal().accent);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, pal().btn_hover);
    }
    let col = if selected { Color32::WHITE } else { pal().text };
    let g = trunc_galley(ui, text, egui::FontId::proportional(13.0), col, rect.width() - 16.0);
    let pos = Pos2::new(rect.left() + 8.0, rect.center().y - g.size().y / 2.0);
    ui.painter().galley(pos, g, col);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// Segmented control: equal-width cells with an icon and a short label; the tooltip carries the details.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, cur: &mut T, items: &[(T, Icon, &str, String)]) -> bool {
    let h = 28.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    ui.painter().rect_filled(rect, 7.0, pal().track);
    let cw = rect.width() / items.len() as f32;
    let mut changed = false;
    for (k, (v, icon, label, tip)) in items.iter().enumerate() {
        let cell = Rect::from_min_size(rect.left_top() + Vec2::new(cw * k as f32, 0.0), Vec2::new(cw, h)).shrink(2.0);
        let resp = ui.interact(cell, egui::Id::NULL.with(("seg", k)), Sense::click()).on_hover_text(tip.as_str());
        let on = *cur == *v;
        if on {
            ui.painter().rect_filled(cell, 5.0, pal().accent);
        } else if resp.hovered() {
            ui.painter().rect_filled(cell, 5.0, pal().btn_hover);
        }
        let col = if on { Color32::WHITE } else if resp.hovered() { pal().text } else { pal().text_dim };
        let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), col);
        let total = 14.0 + 4.0 + g.size().x;
        let x0 = cell.center().x - total / 2.0;
        paint_icon(ui.painter(), Rect::from_min_size(Pos2::new(x0, cell.center().y - 7.0), Vec2::splat(14.0)), *icon, col);
        ui.painter().galley(Pos2::new(x0 + 18.0, cell.center().y - g.size().y / 2.0), g, col);
        if resp.clicked() && !on {
            *cur = *v;
            changed = true;
        }
    }
    changed
}
