//! Minimal vector icons drawn with `egui::Painter` (no font glyphs).

use crate::*;
use egui::{Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Eye,
    EyeOff,
    Gear,
    Plus,
    Copy,
    Trash,
    Up,
    Down,
    Undo,
    Redo,
    ChevronRight,
    ChevronDown,
    Grip,
    MaskFull,
    MaskRect,
    MaskLasso,
    MaskBrush,
    Pan,
    SplitV,
    SplitH,
}

fn arc(c: Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Pos2> {
    (0..=n).map(|i| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        c + Vec2::new(r * a.cos(), r * a.sin())
    }).collect()
}

/// Draw `icon` centred in `rect` (designed on a 16×16 grid, scaled to the rect's shorter side).
pub fn paint_icon(p: &egui::Painter, rect: Rect, icon: Icon, col: Color32) {
    let k = rect.width().min(rect.height()) / 16.0;
    let c = rect.center();
    let pt = |x: f32, y: f32| c + Vec2::new(x, y) * k;
    let st = Stroke::new(1.5 * k.max(0.8), col);
    let line = |pts: Vec<Pos2>| { p.add(Shape::line(pts, st)); };
    let seg = |a: Pos2, b: Pos2| { p.line_segment([a, b], st); };
    let pi = std::f32::consts::PI;
    match icon {
        Icon::Eye | Icon::EyeOff => {
            let outline: Vec<Pos2> = (0..=16).map(|i| {
                let t = i as f32 / 8.0 - 1.0;
                pt(t * 7.0, -(1.0 - t * t) * 4.2)
            }).chain((0..=16).rev().map(|i| {
                let t = i as f32 / 8.0 - 1.0;
                pt(t * 7.0, (1.0 - t * t) * 4.2)
            })).collect();
            line(outline);
            if icon == Icon::Eye {
                p.circle_filled(c, 2.2 * k, col);
            } else {
                seg(pt(-6.0, 6.0), pt(6.0, -6.0));
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 3.0 * k, st);
            p.circle_stroke(c, 5.2 * k, Stroke::new(1.3 * k.max(0.8), col));
            for i in 0..8 {
                let a = i as f32 * pi / 4.0;
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([c + d * 5.2 * k, c + d * 7.2 * k], Stroke::new(2.0 * k.max(0.8), col));
            }
        }
        Icon::Plus => {
            seg(pt(-5.0, 0.0), pt(5.0, 0.0));
            seg(pt(0.0, -5.0), pt(0.0, 5.0));
        }
        Icon::Copy => {
            p.rect_stroke(Rect::from_min_max(pt(-2.0, -2.0), pt(6.0, 6.0)), 1.5 * k, st, egui::StrokeKind::Inside);
            line(vec![pt(-2.0, 3.0), pt(-6.0, 3.0), pt(-6.0, -6.0), pt(3.0, -6.0), pt(3.0, -2.0)]);
        }
        Icon::Trash => {
            seg(pt(-6.0, -4.0), pt(6.0, -4.0));
            line(vec![pt(-2.0, -4.0), pt(-2.0, -6.5), pt(2.0, -6.5), pt(2.0, -4.0)]);
            line(vec![pt(-4.5, -4.0), pt(-3.7, 6.0), pt(3.7, 6.0), pt(4.5, -4.0)]);
            seg(pt(-1.2, -1.0), pt(-1.2, 3.5));
            seg(pt(1.2, -1.0), pt(1.2, 3.5));
        }
        Icon::Up => {
            seg(pt(0.0, 6.0), pt(0.0, -6.0));
            line(vec![pt(-4.5, -1.5), pt(0.0, -6.0), pt(4.5, -1.5)]);
        }
        Icon::Down => {
            seg(pt(0.0, -6.0), pt(0.0, 6.0));
            line(vec![pt(-4.5, 1.5), pt(0.0, 6.0), pt(4.5, 1.5)]);
        }
        Icon::Undo | Icon::Redo => {
            let m = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let q = |x: f32, y: f32| pt(x * m, y);
            let mut path = vec![q(-4.0, -3.5), q(1.0, -3.5)];
            path.extend(arc(Vec2::new(1.0, 0.5).to_pos2(), 4.0, -pi / 2.0, pi / 2.0, 10).into_iter()
                .map(|v| q(v.x, v.y)));
            path.push(q(-4.0, 4.5));
            line(path);
            line(vec![q(-1.5, -6.5), q(-5.0, -3.5), q(-1.5, -0.5)]);
        }
        Icon::ChevronRight => line(vec![pt(-2.5, -4.5), pt(2.5, 0.0), pt(-2.5, 4.5)]),
        Icon::ChevronDown => line(vec![pt(-4.5, -2.5), pt(0.0, 2.5), pt(4.5, -2.5)]),
        Icon::Grip => {
            for row in 0..3 {
                for col_i in 0..2 {
                    p.circle_filled(pt(col_i as f32 * 4.5 - 2.25, row as f32 * 5.0 - 5.0), 1.3 * k, col);
                }
            }
        }
        Icon::MaskFull => {
            let r = Rect::from_min_max(pt(-6.0, -5.0), pt(6.0, 5.0));
            p.rect_filled(r, 2.0 * k, col.gamma_multiply(0.45));
            p.rect_stroke(r, 2.0 * k, st, egui::StrokeKind::Inside);
        }
        Icon::MaskRect => {
            let r = Rect::from_min_max(pt(-6.0, -5.0), pt(6.0, 5.0));
            p.rect_stroke(r, 0.0, Stroke::new(1.3 * k.max(0.8), col), egui::StrokeKind::Inside);
            for corner in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                p.rect_filled(Rect::from_center_size(corner, Vec2::splat(3.2 * k)), 0.0, col);
            }
        }
        Icon::MaskLasso => {
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let a = i as f32 / 24.0 * 2.0 * pi;
                let r = 1.0 + 0.16 * (3.0 * a).sin();
                pt(a.cos() * 6.2 * r, -1.5 + a.sin() * 4.0 * r)
            }).collect();
            p.add(Shape::dashed_line(&pts, st, 2.6 * k, 1.8 * k));
            line(vec![pt(-3.0, 3.0), pt(-5.0, 5.5), pt(-3.5, 7.0)]);
        }
        Icon::MaskBrush => {
            seg(pt(6.0, -6.0), pt(0.0, 0.0));
            p.line_segment([pt(1.0, -1.0), pt(-0.5, 0.5)], Stroke::new(3.0 * k.max(0.8), col));
            p.circle_filled(pt(-3.2, 3.2), 2.8 * k, col);
        }
        Icon::Pan => {
            seg(pt(-6.0, 0.0), pt(6.0, 0.0));
            seg(pt(0.0, -6.0), pt(0.0, 6.0));
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tip = pt(dx * 6.5, dy * 6.5);
                let (ox, oy) = (-dx * 2.2, -dy * 2.2);
                let (px, py) = (-dy * 2.2, dx * 2.2);
                line(vec![tip + Vec2::new(ox + px, oy + py) * k, tip, tip + Vec2::new(ox - px, oy - py) * k]);
            }
        }
        Icon::SplitV | Icon::SplitH => {
            let r = Rect::from_min_max(pt(-6.5, -5.5), pt(6.5, 5.5));
            p.rect_stroke(r, 2.0 * k, st, egui::StrokeKind::Inside);
            if icon == Icon::SplitV {
                seg(pt(0.0, -5.5), pt(0.0, 5.5));
                p.rect_filled(Rect::from_min_max(pt(-6.0, -5.0), pt(0.0, 5.0)), 1.0 * k, col.gamma_multiply(0.4));
            } else {
                seg(pt(-6.5, 0.0), pt(6.5, 0.0));
                p.rect_filled(Rect::from_min_max(pt(-6.0, -5.0), pt(6.0, 0.0)), 1.0 * k, col.gamma_multiply(0.4));
            }
        }
    }
}

/// Square-ish icon button. `active` shows the accent state; returns the click response.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
    let enabled = ui.is_enabled();
    let hot = resp.hovered() && enabled;
    let bg = if active { pal().accent } else if hot { pal().btn_hover } else { pal().btn };
    let col = if active { Color32::WHITE } else if !enabled { pal().icon_off.gamma_multiply(0.6) } else if hot { pal().text } else { pal().text_dim };
    ui.painter().rect_filled(rect, 6.0, bg);
    paint_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(16.0)), icon, col);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    if hot { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}
