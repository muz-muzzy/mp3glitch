use crate::*;

/// A card: graphite fill, thin border, 8px corners, muted section title.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(egui::Stroke::new(1.0, CARD_STROKE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(bold(title).size(12.0).color(HEAD));
            add(ui)
        })
        .inner
}

/// Vector padlock (no emoji / font glyphs). Returns true when toggled.
pub fn lock_button(ui: &mut egui::Ui, locked: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 20.0), Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if *locked { "Заблокирован: Randomize его не меняет" } else { "Заблокировать от Randomize" });
    let clicked = resp.clicked();
    if clicked {
        *locked = !*locked;
    }
    let col = if *locked { ACCENT_HOVER } else if resp.hovered() { TEXT } else { Color32::from_rgb(86, 90, 104) };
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
    let on_col = if resp.hovered() { ACCENT_HOVER } else { ACCENT };
    p.rect_filled(rect, rad, TRACK.lerp_to_gamma(on_col, t));
    p.rect_stroke(rect, rad, egui::Stroke::new(1.0, if resp.hovered() { ACCENT_HOVER } else { CARD_STROKE }), egui::StrokeKind::Inside);
    let kx = egui::lerp((rect.left() + rad)..=(rect.right() - rad), t);
    p.circle_filled(Pos2::new(kx, rect.center().y), rad - 3.5, Color32::WHITE);
    resp
}

/// Small panel-visibility button: an outlined window with the side strip filled while that panel is open.
pub fn panel_toggle(ui: &mut egui::Ui, left: bool, open: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    let hot = resp.hovered();
    let col = if hot { ACCENT_HOVER } else if open { TEXT } else { Color32::from_rgb(100, 105, 120) };
    let p = ui.painter();
    p.rect_filled(rect, 5.0, if hot { BTN_HOVER } else { BTN });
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
        ui.label(egui::RichText::new(label).color(TEXT));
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
    if hot {
        let (smooth, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
        // with Shift a mouse wheel reports its motion on the x axis
        let dy = if shift && smooth.y.abs() < smooth.x.abs() { -smooth.x } else { -smooth.y };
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
    let col = if active { ACCENT_HOVER } else { ACCENT };
    let p = ui.painter();
    let track = Rect::from_min_max(Pos2::new(rect.left() + 1.0, cy - 2.0), Pos2::new(rect.right() - 1.0, cy + 2.0));
    p.rect_filled(track, 2.0, TRACK);
    if hx > track.left() + 1.0 {
        p.rect_filled(Rect::from_min_max(track.left_top(), Pos2::new(hx, track.bottom())), 2.0, col);
    }
    p.circle(Pos2::new(hx, cy), knob, Color32::from_gray(238), egui::Stroke::new(2.0, col));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}
