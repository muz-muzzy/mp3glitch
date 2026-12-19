//! Shared rust-glass controls for MP3Glitch: the numeric slider with lock / wheel / keyboard /
//! double-click reset / typed entry, the padlock button, toggles and card sections.

use super::*;
use std::ops::RangeInclusive;

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::input::Key;
use rust_glass::{vec2, Color, Corner, Icon, Rect, Sense, Ui, Vec2};

/// Numeric types accepted by [`param_slider`].
pub trait Num: Copy + PartialEq + 'static {
    /// Whole numbers snap to integers, offer integer formatting and drag at least one per point.
    const INTEGRAL: bool;
    /// Widening conversion used by the slider.
    fn to_f64(self) -> f64;
    /// Narrowing conversion; the slider clamps and snaps before calling it.
    fn from_f64(v: f64) -> Self;
}

macro_rules! int_num {
    ($($t:ty),* $(,)?) => {$(
        impl Num for $t {
            const INTEGRAL: bool = true;
            fn to_f64(self) -> f64 { self as f64 }
            fn from_f64(v: f64) -> Self { v.round() as $t }
        }
    )*};
}
int_num!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

impl Num for f32 {
    const INTEGRAL: bool = false;
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v as f32
    }
}

impl Num for f64 {
    const INTEGRAL: bool = false;
    fn to_f64(self) -> f64 {
        self
    }
    fn from_f64(v: f64) -> Self {
        v
    }
}

/// Default value and wheel/drag step of a slider.
#[derive(Clone, Copy, Debug)]
pub struct SliderOpts {
    /// Value restored by double-clicking the track.
    pub default: f64,
    /// One wheel notch / arrow key step (Shift: ×10, or ×50 for steps >= 100).
    pub step: f64,
}

/// `default` is the double-click reset value; `step` is one wheel notch (Shift: ×10, or ×50 for
/// steps >= 100).
pub fn opts(default: f64, step: f64) -> SliderOpts {
    SliderOpts { default, step }
}

/// Trackpad / wheel points that make one step.
const SCROLL_PX_PER_STEP: f32 = 10.0;

/// Per-window policy, shared by the inspector, mask panel and dialogs.
pub fn set_scroll_needs_mod(ctx: &mut Context, needs_mod: bool) {
    ctx.set(Id::new("slider-scroll-policy"), needs_mod);
}

#[derive(Clone, Default)]
struct SliderState {
    acc: f32,
    edit: Option<String>,
    drag_raw: Option<f64>,
}

fn snap_num(v: f64, integral: bool) -> f64 {
    if integral {
        v.round()
    } else {
        (v * 100.0).round() / 100.0
    }
}

fn fmt_num(v: f64, integral: bool) -> String {
    if integral {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.2}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s.is_empty() || s == "-0" {
            "0".into()
        } else {
            s.into()
        }
    }
}

fn paint_lock(ui: &mut Ui, rect: Rect, locked: bool, hovered: bool) {
    let accent = ui.ctx.theme.accent;
    let surf = ui.surface;
    let col = if locked {
        accent
    } else if hovered {
        surf.text_color()
    } else {
        surf.secondary_color()
    };
    let c = rect.center();
    let body = Rect::from_center_size(c + vec2(0.0, 3.0), vec2(11.0, 8.0));
    let (cx, lift) = (c.x + if locked { 0.0 } else { 1.5 }, if locked { 0.0 } else { 3.0 });
    let r = 3.3;
    let mut p = ui.painter();
    if locked {
        p.fill(body, 2.0, col);
        p.fill(
            Rect::from_center_size(body.center(), vec2(2.6, 2.6)),
            Corner::Circular(1.3),
            Color::black(0.55),
        );
    } else {
        p.stroke(body, 2.0, 1.5, col);
    }
    let top = body.min.y - lift;
    p.arc(
        vec2(cx, top),
        r,
        1.5,
        std::f32::consts::PI,
        std::f32::consts::PI,
        col,
        col,
    );
    if locked {
        p.line(vec2(cx - r, top), vec2(cx - r, body.min.y + 0.5), 1.5, col);
    }
    p.line(vec2(cx + r, top), vec2(cx + r, body.min.y + 0.5), 1.5, col);
}

/// Vector padlock button (no emoji / font glyphs). Returns true when clicked.
pub fn lock_button(ui: &mut Ui, locked: &mut bool) -> bool {
    let resp = ui.allocate_response(vec2(18.0, 20.0), Sense::Click);
    let clicked = resp.clicked();
    if clicked {
        *locked = !*locked;
    }
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    paint_lock(ui, resp.rect, *locked, resp.hovered);
    let tip = tr(if *locked { Tx::LockedTip } else { Tx::LockTip });
    let _ = resp.on_hover_text(ui, tip);
    clicked
}

/// Compact switch + label row in the classic order (switch, then text). Returns true when toggled.
pub fn switch_row(ui: &mut Ui, on: &mut bool, label: &str, tip: &str) -> bool {
    let accent = ui.ctx.theme.accent;
    ui.horizontal(|ui| {
        let t = ui.add(Toggle::new(on).scale(0.78).tint(accent));
        let changed = t.changed();
        if !tip.is_empty() {
            let _ = t.on_hover_text(ui, tip);
        }
        let l = ui.label(label);
        if !tip.is_empty() {
            let _ = l.on_hover_text(ui, tip);
        }
        changed
    })
}

/// Static card with a muted uppercase title, like the settings / randomize / export sections.
pub fn card_section(ui: &mut Ui, title: &str, f: impl FnOnce(&mut Ui)) {
    ui.card(|ui| {
        ui.spacing = 6.0;
        let tc = ui.surface.secondary_color();
        let st = TextStyle::new(ui.ctx.theme.caption_size + 0.5).weight(Weight::Semibold);
        ui.styled_text(title, st, tc);
        f(ui);
    });
}

/// Collapsible card for the inspector. Fold state is kept per `key`.
pub fn collapsible_section(ui: &mut Ui, key: &str, title: &str, f: impl FnOnce(&mut Ui)) {
    ui.card(|ui| {
        ui.spacing = 5.0;
        let state_id = ui.make_id(("section", key));
        #[derive(Clone, Copy, Default)]
        struct Sec {
            open: bool,
            known: bool,
        }
        let mut st: Sec = ui.ctx.try_get(state_id).unwrap_or(Sec {
            open: true,
            known: false,
        });
        if !st.known {
            st.known = true;
            ui.ctx.set(state_id, st);
        }
        let w = ui.available_width();
        let resp = ui.allocate_response(vec2(w, 22.0), Sense::Click);
        if resp.clicked() {
            st.open = !st.open;
            ui.ctx.set(state_id, st);
            ui.ctx.request_relayout();
        }
        ui.ctx.focusable(resp.id);
        if resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        if let Some(n) = ui.access(resp.id, Role::Button, resp.rect) {
            n.label(title).expanded(st.open);
        }
        let muted = ui.surface.secondary_color();
        let hot = ui.surface.text_color();
        let col = if resp.hovered { hot } else { muted };
        let icon = if st.open { Icon::ChevronDown } else { Icon::ChevronRight };
        let style = TextStyle::new(ui.ctx.theme.caption_size + 0.5).weight(Weight::Semibold);
        let layout = ui.layout_text(title, &style);
        {
            let mut p = ui.painter();
            let c = vec2(resp.rect.left() + 8.0, resp.rect.center().y);
            p.icon(c, 15.0, icon, col);
            p.text(
                vec2(resp.rect.left() + 22.0, resp.rect.center().y - layout.size.y * 0.5),
                &layout,
                col,
            );
        }
        if st.open {
            f(ui);
        }
    });
}

/// Percentage slider adapter for panels: 0..=100 style values with a `" %"` suffix.
pub(super) fn numeric(ui: &mut Ui, label: &str, value: &mut u32, min: u32, max: u32, default: u32) -> bool {
    param_slider(ui, None, label, value, min..=max, " %", opts(default as f64, 1.0))
}

/// Label + exact-value field on one row, followed by a native rust-glass slider.
/// Optional padlock at the left.
///
/// * drag the number field horizontally to scrub (Shift ×10); click it to type an exact value
///   (Enter / click outside commits, Esc cancels)
/// * drag the glass slider thumb; double-click its track resets to `o.default`
/// * wheel / trackpad over the slider or number changes by `o.step` (Shift: ×10, or ×50 when the
///   step is >= 100); plain scroll requires Alt/Shift when `scroll_needs_mod` is on
/// * Left/Right/Up/Down move a focused slider by one step (Shift ×10/×50)
pub fn param_slider<N: Num>(
    ui: &mut Ui,
    lock: Option<&mut bool>,
    label: &str,
    value: &mut N,
    range: RangeInclusive<N>,
    suffix: &str,
    o: SliderOpts,
) -> bool {
    let lo = range.start().to_f64();
    let hi = range.end().to_f64();
    let integral = N::INTEGRAL;
    let span = (hi - lo).max(1e-9);
    let speed = if integral {
        ((hi - lo) / 400.0).max(1.0)
    } else {
        (hi - lo) / 400.0
    };
    let apply = |value: &mut N, raw: f64| -> bool {
        let nv = N::from_f64(snap_num(raw.clamp(lo, hi), integral));
        if nv != *value {
            *value = nv;
            true
        } else {
            false
        }
    };

    let width = ui.available_width();
    let base = ui.next_id();
    let row_h = 24.0;
    let row = ui.allocate(vec2(width, row_h));
    let mut st: SliderState = ui.ctx.get(base);
    let mut changed = false;
    let enabled = ui.enabled;

    // Row geometry: lock (optional), label, right-aligned number field.
    let has_lock = lock.is_some();
    let lock_rect = Rect::from_min_size(vec2(row.left(), row.center().y - 10.0), vec2(18.0, 20.0));
    let label_x = row.left() + if has_lock { 22.0 } else { 0.0 };
    let num_style = TextStyle::new((ui.ctx.theme.body_size - 1.0).max(11.0)).mono();
    let shown_now = format!("{}{}", fmt_num(value.to_f64(), integral), suffix);
    let shown_w = ui.layout_text(&shown_now, &num_style).size.x;
    let field_w = (shown_w + 20.0).max(64.0).min((width * 0.55).max(64.0));
    let field = Rect {
        min: vec2(row.max.x - field_w, row.min.y + 1.0),
        max: vec2(row.max.x, row.max.y - 1.0),
    };

    // Lock interaction first, so the padlock paints its new state this frame.
    let mut locked = false;
    let lock_resp = if let Some(l) = lock {
        locked = *l;
        let r = ui.interact(base.with("lock"), lock_rect, Sense::Click);
        if enabled && r.clicked() {
            *l = !*l;
            locked = *l;
        }
        Some(r)
    } else {
        None
    };

    let num_r = ui.interact(base.with("num"), field, Sense::Drag);

    // Typed entry.
    if enabled {
        if let Some(mut buf) = st.edit.take() {
            let mut commit = false;
            let mut cancel = false;
            let typed = std::mem::take(&mut ui.ctx.input.text);
            for ch in typed.chars() {
                if ch.is_ascii_digit() || matches!(ch, '.' | ',' | '-') {
                    buf.push(if ch == ',' { '.' } else { ch });
                }
            }
            if ui.ctx.input.take_key(Key::Backspace) || ui.ctx.input.take_key(Key::Delete) {
                buf.pop();
            }
            if ui.ctx.input.take_key(Key::Enter) {
                commit = true;
            }
            if ui.ctx.input.take_key(Key::Escape) {
                cancel = true;
            }
            if ui.ctx.input.pressed && !ui.ctx.input.pointer.is_some_and(|p| field.contains(p)) {
                commit = true;
            }
            if cancel {
                st.edit = None;
            } else if commit {
                if let Ok(parsed) = buf.trim().parse::<f64>() {
                    if parsed.is_finite() {
                        changed |= apply(value, parsed);
                    }
                }
                st.edit = None;
            } else {
                st.edit = Some(buf);
            }
        }
    }

    // Scrubbing on the number field; a click without movement starts typed entry.
    if st.edit.is_none() {
        if enabled && num_r.pressed {
            st.drag_raw = Some(value.to_f64());
        }
        if enabled && num_r.held && !num_r.pressed {
            let mult = if ui.ctx.input.modifiers.shift { 10.0 } else { 1.0 };
            let raw = st.drag_raw.unwrap_or(value.to_f64()) + num_r.delta.x as f64 * speed * mult;
            st.drag_raw = Some(raw);
            changed |= apply(value, raw);
        }
        if enabled && num_r.released {
            let moved = ui
                .ctx
                .input
                .pointer
                .is_none_or(|p| (p - ui.ctx.input.press_origin).length() > 4.0);
            if !moved {
                st.edit = Some(String::new());
            }
            st.drag_raw = None;
        }
        if !num_r.held && !num_r.released {
            st.drag_raw = None;
        }
    } else {
        st.drag_raw = None;
    }

    // Wheel / trackpad. Register the slider area for routing and claim the wheel from
    // the enclosing ScrollArea while a slider owns the gesture.
    let slider_scale: f32 = 1.0;
    let slider_h = (24.0 * slider_scale + 8.0 * slider_scale).max(ui.ctx.theme.control_height.min(32.0));
    let slider_rect = Rect::from_min_size(ui.next_pos(), vec2(width, slider_h));
    let mods = ui.ctx.input.modifiers;
    let modkey = mods.alt || mods.shift;
    let needs_mod = ui.ctx.try_get::<bool>(Id::new("slider-scroll-policy")).unwrap_or(true);
    let allowed = modkey || !needs_mod;
    if enabled && allowed && st.edit.is_none() {
        let wheel = ui.scroll_wheel(base.with("wheel"), slider_rect, true, true)
            + ui.scroll_wheel(base.with("number-wheel"), field, true, true);
        let over_slider = ui.ctx.input.pointer.is_some_and(|p| slider_rect.contains(p));
        if !over_slider && !num_r.hovered {
            st.acc = 0.0;
        }
        // rust-glass turns Shift + vertical wheel into horizontal movement.
        let dy = if mods.shift && wheel.y == 0.0 {
            wheel.x
        } else if modkey && wheel.y.abs() < wheel.x.abs() {
            wheel.x
        } else {
            wheel.y
        };
        if dy != 0.0 {
            st.acc += dy;
            let ticks = (st.acc / SCROLL_PX_PER_STEP).trunc();
            st.acc -= ticks * SCROLL_PX_PER_STEP;
            if ticks != 0.0 {
                let mult = if !mods.shift {
                    1.0
                } else if o.step >= 100.0 {
                    50.0
                } else {
                    10.0
                };
                changed |= apply(value, value.to_f64() + ticks as f64 * o.step * mult);
            }
            ui.ctx.input.scroll = Vec2::ZERO;
        }
    } else {
        st.acc = 0.0;
    }

    // Native glass slider: translucent lens thumb, highlights, adaptive surface colors and
    // the spring-based droplet physics from rust-glass. App-specific gestures stay above.
    let mut slider_value = value.to_f64() as f32;
    let builder = Slider::new(&mut slider_value, lo as f32..=hi as f32)
        .width(width)
        .scale(slider_scale)
        .id(base)
        .keys(false)
        .reset_to(o.default as f32);
    let builder = if integral && span >= 1.0 {
        builder.step(1.0)
    } else {
        builder
    };
    let sr = ui.add(builder);
    if enabled && sr.changed {
        changed |= apply(value, slider_value as f64);
    }
    ui.ctx.access_label(sr.id, label);
    if !sr.hovered && !num_r.hovered {
        st.acc = 0.0;
    }

    // Arrow keys follow the original app semantics (step, Shift ×10/×50); the native
    // slider handles pointer drag, focus ring, accessibility and double-click reset.
    if enabled && sr.focused {
        let mult = if ui.ctx.input.modifiers.shift {
            if o.step >= 100.0 {
                50.0
            } else {
                10.0
            }
        } else {
            1.0
        };
        let mut d = 0.0;
        if ui.ctx.input.take_key(Key::Right) || ui.ctx.input.take_key(Key::Up) {
            d += o.step * mult;
        }
        if ui.ctx.input.take_key(Key::Left) || ui.ctx.input.take_key(Key::Down) {
            d -= o.step * mult;
        }
        if d != 0.0 {
            changed |= apply(value, value.to_f64() + d);
        }
    }

    let editing = st.edit.is_some();
    if editing {
        ui.ctx.ime_area = Some(field);
    }
    let surf = ui.surface;
    let accent = ui.ctx.theme.accent;
    let num_r_hover = num_r.hovered;
    let track_r_hover = sr.hovered;
    let track_r_held = sr.held;

    // Paint the label row above the native slider.
    if has_lock {
        paint_lock(ui, lock_rect, locked, lock_resp.is_some_and(|r| r.hovered));
    }

    let label_style = TextStyle::new((ui.ctx.theme.body_size - 1.0).max(11.0));
    let label_layout = ui.layout_text(label, &label_style);
    let field_text = match &st.edit {
        Some(buf) if !buf.is_empty() => format!("{}{}", buf, suffix),
        Some(_) => format!("{}{}", fmt_num(value.to_f64(), integral), suffix),
        None => format!("{}{}", fmt_num(value.to_f64(), integral), suffix),
    };
    let field_layout = ui.layout_text(&field_text, &num_style);
    let field_hint = editing && st.edit.as_deref() == Some("");

    let field_fill = if editing {
        accent.alpha(0.16)
    } else if num_r_hover {
        surf.fill_color().fade(1.5)
    } else {
        surf.fill_color()
    };
    let field_col = if field_hint {
        surf.tertiary_color()
    } else {
        surf.text_color()
    };
    let label_col = surf.text_color();

    {
        let mut p = ui.painter();
        // Label, clipped before the number field.
        {
            let clip = Rect {
                min: vec2(row.left(), row.top()),
                max: vec2((field.left() - 4.0).max(row.left()), row.bottom()),
            };
            let old = p.clip;
            p.clip = p.clip.intersect(clip);
            p.text(
                vec2(label_x, row.center().y - label_layout.size.y * 0.5),
                &label_layout,
                label_col,
            );
            p.clip = old;
        }
        // Number field.
        p.fill(field, 7.0, field_fill);
        if editing || num_r_hover {
            p.stroke(field, 7.0, 1.2, accent.alpha(if editing { 0.85 } else { 0.35 }));
        }
        p.clip = p.clip.intersect(field.shrink(3.0));
        p.text_centered(field, &field_layout, field_col, 1.0);
    }

    if editing {
        ui.ctx.cursor = Cursor::Text;
    } else if num_r_hover {
        ui.ctx.cursor = Cursor::ResizeHorizontal;
    } else if lock_resp.is_some_and(|r| r.hovered) {
        ui.ctx.cursor = Cursor::Pointer;
    } else if track_r_hover || track_r_held {
        // Keep the native slider's grab cursor.
        ui.ctx.cursor = if track_r_held { Cursor::Grabbing } else { Cursor::Grab };
    }

    if let Some(r) = lock_resp {
        let tip = tr(if locked { Tx::LockedTip } else { Tx::LockTip });
        let _ = r.on_hover_text(ui, tip);
    }

    ui.ctx.set(base, st);
    changed
}
