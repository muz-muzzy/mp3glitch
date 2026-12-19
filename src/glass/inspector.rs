//! Left inspector: Randomize + Clear, codec/stream, geometry/bytes and the SoX rack.
//! Drawn inside the parent ScrollArea; layers live in the sibling panels module.

use super::controls::{collapsible_section, lock_button, opts, param_slider, switch_row};
use super::*;

use rust_glass::context::Cursor;
use rust_glass::text::{TextStyle, Weight};
use rust_glass::{vec2, Color, Corner, Icon, Order, Rect, Sense, Ui, Vec2};

#[derive(Clone, Copy, Default)]
struct RackDrag {
    from: Option<usize>,
    active: bool,
}

/// The SoX rack: every effect is a block with a grip, lock, switch and its sliders. Blocks are
/// reordered by dragging the grip; a line shows where the block will land. Returns true when
/// anything changed.
fn sox_rack(ui: &mut Ui, s: &mut Sox, locks: &mut [bool; FX_N]) -> bool {
    let mut ch = false;
    let sd = Sox::default();
    let state_id = ui.make_id("sox_rack_drag");
    let mut drag: RackDrag = ui.ctx.get(state_id);
    if !ui.enabled {
        drag = RackDrag::default();
    } else if drag.from.is_some() && !ui.ctx.input.down && !ui.ctx.input.released {
        // The release was missed (focus loss, etc.); drop the drag.
        drag = RackDrag::default();
    }

    let mut rects: Vec<Rect> = Vec::with_capacity(FX_N);
    for slot in 0..FX_N {
        let k = s.order[slot].idx();
        let spec = s.order[slot].spec();
        let ((), rect) = ui.scope_id(ui.make_id(("effect", k)), |ui| {
            ui.spacing = 4.0;
            ui.horizontal(|ui| {
                let accent = ui.ctx.theme.accent;
                let g = ui.allocate_response(vec2(14.0, 20.0), Sense::Drag);
                {
                    let col = if g.hovered || g.held || (drag.active && drag.from == Some(slot)) {
                        ui.surface.text_color()
                    } else {
                        ui.surface.secondary_color()
                    };
                    let c = g.rect.center();
                    let mut p = ui.painter();
                    for (dx, dy) in [
                        (-2.5, -4.0),
                        (2.5, -4.0),
                        (-2.5, 0.0),
                        (2.5, 0.0),
                        (-2.5, 4.0),
                        (2.5, 4.0),
                    ] {
                        p.fill(
                            Rect::from_center_size(c + vec2(dx, dy), Vec2::splat(2.4)),
                            Corner::Capsule,
                            col,
                        );
                    }
                }
                if ui.enabled {
                    if g.pressed && drag.from.is_none() {
                        drag = RackDrag {
                            from: Some(slot),
                            active: false,
                        };
                    }
                    if g.held && drag.from == Some(slot) && !drag.active {
                        if let Some(p) = ui.ctx.input.pointer {
                            if (p - ui.ctx.input.press_origin).length() > 4.0 {
                                drag.active = true;
                            }
                        }
                    }
                }
                if g.hovered || g.held {
                    ui.ctx.cursor = Cursor::Grab;
                }
                if g.hovered && !drag.active {
                    let _ = g.on_hover_text(ui, tr(Tx::DragFxTip));
                }
                lock_button(ui, &mut locks[k]);
                let on_changed = ui.add(Toggle::new(&mut s.on[k]).scale(0.72).tint(accent)).changed();
                if on_changed {
                    ch = true;
                    ui.ctx.request_relayout();
                }
                ui.strong(spec.title);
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
                    } else if param_slider(ui, None, q.label, &mut s.v[k][pi], q.lo..=q.hi, q.unit, o) {
                        ch = true;
                    }
                }
            }
        });
        rects.push(rect);
    }

    if drag.active {
        if let Some(from) = drag.from.filter(|from| *from < FX_N) {
            if let Some(pos) = ui.ctx.input.pointer {
                let slot = rects.iter().filter(|r| r.center().y < pos.y).count();
                let dest = (if slot > from { slot - 1 } else { slot }).min(FX_N - 1);
                if ui.ctx.input.released {
                    if dest != from {
                        s.move_fx(from, dest);
                        ch = true;
                    }
                    drag = RackDrag::default();
                } else if !ui.ctx.input.down {
                    drag = RackDrag::default();
                } else {
                    ui.ctx.cursor = Cursor::Grab;
                    ui.ctx.request_repaint();
                    let accent = ui.ctx.theme.accent;
                    let from_rect = rects[from];
                    {
                        let mut p = ui.painter();
                        p.fill(from_rect.expand2(vec2(4.0, 2.0)), 8.0, Color::black(0.22));
                        if dest != from {
                            let y = match slot {
                                0 => rects[0].top() - 4.0,
                                n if n >= rects.len() => rects[rects.len() - 1].bottom() + 4.0,
                                n => (rects[n - 1].bottom() + rects[n].top()) / 2.0,
                            };
                            let x0 = rects.iter().map(|r| r.left()).fold(f32::MAX, f32::min) + 3.0;
                            let x1 = rects.iter().map(|r| r.right()).fold(f32::MIN, f32::max) - 3.0;
                            p.line(vec2(x0, y), vec2(x1, y), 2.5, accent);
                            p.fill(
                                Rect::from_center_size(vec2(x0, y), vec2(7.0, 7.0)),
                                Corner::Capsule,
                                accent,
                            );
                            p.fill(
                                Rect::from_center_size(vec2(x1, y), vec2(7.0, 7.0)),
                                Corner::Capsule,
                                accent,
                            );
                        }
                    }
                    // Ghost chip under the cursor.
                    let title = s.order[from].spec().title;
                    let st = TextStyle::new(13.0).weight(Weight::Medium);
                    let layout = ui.ctx.text.layout(title, &st);
                    let ghost_id = ui.make_id("sox_rack_ghost");
                    let layer = ui.ctx.layer(ghost_id, Order::Tooltip);
                    let size = layout.size + vec2(18.0, 8.0);
                    let r = Rect::from_min_size(pos + vec2(14.0, 8.0), size);
                    let mut p = ui.ctx.painter(layer, Rect::EVERYTHING);
                    p.fill(r, 6.0, accent);
                    p.text(r.min + vec2(9.0, 4.0), &layout, Color::WHITE);
                }
            } else if !ui.ctx.input.down {
                drag = RackDrag::default();
            }
        } else {
            drag = RackDrag::default();
        }
    } else if drag.from.is_some() && !ui.ctx.input.down {
        drag = RackDrag::default();
    }
    ui.ctx.set(state_id, drag);
    ch
}

impl Editor {
    pub(super) fn inspector(&mut self, ui: &mut Ui) -> bool {
        let old_spacing = ui.spacing;
        ui.spacing = 4.0;
        let mut ch = false;
        let d = Params::default();

        // Randomize + mode + gear.
        let mut mode = self.rand_mode;
        let mut rand_click = false;
        ui.horizontal(|ui| {
            let roomy = ui.available_width() >= 246.0;
            if ui.add(Button::new(tr(Tx::ActRandomize)).prominent().small()).clicked() {
                rand_click = true;
            }
            let labels: Vec<&str> = RandMode::ALL.iter().map(|m| m.label()).collect();
            let idx = RandMode::ALL.iter().position(|m| *m == mode).unwrap_or(0);
            let mut picked = None;
            let mut mb = MenuButton::new(labels[idx]).min_width(96.0).menu_width(190.0);
            if roomy {
                mb = mb.chevron();
            }
            let r = mb.show(ui, |ui| {
                for (i, m) in RandMode::ALL.iter().enumerate() {
                    let item = ui.add(MenuItem::new(m.label()).checked(i == idx));
                    let clicked = item.clicked();
                    let _ = item.on_hover_text(ui, m.hint());
                    if clicked {
                        picked = Some(i);
                    }
                }
            });
            if let Some(i) = picked {
                mode = RandMode::ALL[i];
                ui.ctx.set_popup(r.id, false);
            }
            let _ = r.on_hover_text(ui, mode.hint());
            let gear = ui.add(Button::icon_only(Icon::Gear).selected(self.rand_open).small());
            let gear_clicked = gear.clicked();
            let _ = gear.on_hover_text(ui, tr(Tx::RandSettingsTip));
            if gear_clicked {
                self.rand_open = true;
            }
        });
        self.rand_mode = mode;
        if rand_click {
            self.randomize_now();
            ch = true;
        }

        if switch_row(
            ui,
            &mut self.settings.rand.zones,
            tr(Tx::RandZones),
            tr(Tx::RandZonesTip),
        ) {
            self.settings_dirty = true;
        }

        ui.horizontal(|ui| {
            let n = self.layers.cur().locks.count();
            let txt = if n > 0 {
                trf(Tx::ResetLocksN, &[&n])
            } else {
                tr(Tx::ResetLocks).to_string()
            };
            let reset = ui.add_enabled(n > 0, |ui| ui.add(Button::new(&txt).small()));
            if reset.clicked() {
                self.layers.cur_mut().locks = Locks::default();
            }
            let clear = ui.add(Button::new("Clear").small());
            let clear = clear.on_hover_text(ui, tr(Tx::ClearTip));
            if clear.clicked() {
                let p = &mut self.layers.cur_mut().params;
                *p = Params::default();
                p.codec = Codec::None;
                ch = true;
            }
        });
        ui.space(4.0);

        if self.layers.list.len() > 1 {
            ui.caption(&trf(Tx::LayerEditing, &[&self.layers.cur().name]));
        }
        // Codec & stream.
        collapsible_section(ui, "codec", tr(Tx::CardCodec), |ui| {
            let layer = self.layers.cur_mut();
            let p = &mut layer.params;
            let l = &mut layer.locks;
            ui.horizontal(|ui| {
                lock_button(ui, &mut l.codec);
                ui.label("Codec");
            });
            let labels = [
                Codec::Mp3.label(),
                Codec::Opus.label(),
                Codec::Aac.label(),
                Codec::None.label(),
            ];
            let mut ci = Codec::ALL.iter().position(|c| *c == p.codec).unwrap_or(0);
            let w = ui.available_width();
            if ui.add(Segmented::new(&mut ci, &labels).width(w)).changed() {
                p.codec = Codec::ALL[ci];
                ch = true;
            }
            if param_slider(
                ui,
                Some(&mut l.bitrate),
                "Bitrate",
                &mut p.bitrate,
                6..=128,
                "k",
                opts(d.bitrate as f64, 1.0),
            ) {
                ch = true;
            }
            ui.horizontal(|ui| {
                lock_button(ui, &mut l.pix_fmt);
                ui.label("pix_fmt");
                let cur = p.pix_fmt.clone();
                let mut list: Vec<&str> = PIX_FMTS.to_vec();
                if !PIX_FMTS.contains(&cur.as_str()) {
                    list.push(cur.as_str());
                }
                let mut idx = list.iter().position(|f| *f == cur).unwrap_or(0);
                let avail = ui.available_width();
                let gap = ui.spacing;
                ui.space((avail - 118.0 - gap).max(0.0));
                if ComboBox::new(&mut idx, &list).width(118.0).show(ui) {
                    if let Some(f) = list.get(idx) {
                        p.pix_fmt = (*f).to_string();
                        ch = true;
                    }
                }
            });
            let rate_before = p.rate;
            if param_slider(
                ui,
                Some(&mut l.rate),
                "Input Rate",
                &mut p.rate,
                6000..=48000,
                " Hz",
                opts(d.rate as f64, 100.0),
            ) {
                ch = true;
                // Keep the same tilt offset when Input Rate moves.
                let new_rate = p.rate;
                if let Some(o) = &mut p.out_rate {
                    let off = (*o as i64 - rate_before as i64).clamp(-OUT_RATE_SPAN, OUT_RATE_SPAN);
                    *o = (new_rate as i64 + off).clamp(6000, 48000) as u32;
                }
            }
            let mut on = p.out_rate.is_some();
            ui.horizontal(|ui| {
                lock_button(ui, &mut l.out_rate);
                let accent = ui.ctx.theme.accent;
                let tg = ui.add(Toggle::new(&mut on).scale(0.72).tint(accent));
                if tg.changed() {
                    p.out_rate = if on { Some(p.rate) } else { None };
                    ch = true;
                    ui.ctx.request_relayout();
                }
                let lab = ui.label("Output Rate");
                let _ = lab.on_hover_text(ui, tr(Tx::OutRateTip));
            });
            let rate = p.rate;
            if let Some(o) = &mut p.out_rate {
                let lo = (rate as i64 - OUT_RATE_SPAN).max(6000) as u32;
                let hi = (rate as i64 + OUT_RATE_SPAN).min(48000) as u32;
                let clamped = (*o).clamp(lo, hi);
                if clamped != *o {
                    *o = clamped;
                    ch = true;
                }
                if param_slider(ui, None, "Output Rate", o, lo..=hi, " Hz", opts(rate as f64, 1.0)) {
                    ch = true;
                }
            }
        });
        ui.space(6.0);

        // Geometry & bytes.
        collapsible_section(ui, "geometry", tr(Tx::CardGeometry), |ui| {
            let layer = self.layers.cur_mut();
            let p = &mut layer.params;
            let l = &mut layer.locks;
            if param_slider(
                ui,
                Some(&mut l.shift),
                "Global Shift",
                &mut p.shift,
                0..=50000,
                "",
                opts(0.0, 1.0),
            ) {
                ch = true;
            }
            ui.horizontal(|ui| {
                ui.space(24.0);
                if ui.add(Button::new("−10").small()).clicked() {
                    p.shift = p.shift.saturating_sub(10);
                    ch = true;
                }
                if ui.add(Button::new("+10").small()).clicked() {
                    p.shift = (p.shift + 10).min(50000);
                    ch = true;
                }
            });
            if param_slider(
                ui,
                Some(&mut l.r_shift),
                "R Shift",
                &mut p.r_shift,
                0..=50000,
                "",
                opts(0.0, 1.0),
            ) {
                ch = true;
            }
            if param_slider(
                ui,
                Some(&mut l.g_shift),
                "G Shift",
                &mut p.g_shift,
                0..=50000,
                "",
                opts(0.0, 1.0),
            ) {
                ch = true;
            }
            if param_slider(
                ui,
                Some(&mut l.b_shift),
                "B Shift",
                &mut p.b_shift,
                0..=50000,
                "",
                opts(0.0, 1.0),
            ) {
                ch = true;
            }
            if param_slider(
                ui,
                Some(&mut l.crush),
                "Byte Crush",
                &mut p.crush,
                0..=6,
                "",
                opts(0.0, 1.0),
            ) {
                ch = true;
            }
        });
        ui.space(6.0);

        // SoX rack.
        collapsible_section(ui, "rack", tr(Tx::CardRack), |ui| {
            let layer = self.layers.cur_mut();
            let p = &mut layer.params;
            let l = &mut layer.locks;
            ch |= sox_rack(ui, &mut p.sox, &mut l.fx);
            if !p.sox.raw.is_empty() {
                ui.label(tr(Tx::RackChain));
                let r = ui.add(TextEdit::new(&mut p.sox.raw));
                if r.changed() {
                    ch = true;
                }
            }
        });

        ui.spacing = old_spacing;
        ch
    }
}
