use crate::*;

impl App {
    // ── canvas ──

    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        let Some(src) = self.src.clone() else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Перетащи картинку сюда\nCmd+V — вставить, или кнопка «Открыть…»",
                egui::FontId::proportional(16.0), TEXT_DIM);
            return;
        };
        let img = Vec2::new(src.full.w as f32, src.full.h as f32);
        let fit_zoom = (rect.width() / img.x).min(rect.height() / img.y).max(0.01);

        if resp.double_clicked() {
            self.fit = true;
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
        if resp.dragged() {
            self.offset += resp.drag_delta();
            self.fit = false;
        }

        let so = self.settings.shortcut(Action::ShowOriginal);
        let show_orig = resp.hovered() && !self.settings_open && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| so.is_held(i));
        let tex = if show_orig { self.orig_tex.as_ref() } else { self.tex.as_ref().or(self.orig_tex.as_ref()) };
        if let Some(t) = tex {
            let r = Rect::from_min_size(rect.min + self.offset, img * self.zoom);
            painter.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let badge = if show_orig { Some("ОРИГИНАЛ") } else if self.busy { Some("рендер…") } else { None };
        if let Some(b) = badge {
            let pos = rect.left_top() + Vec2::new(12.0, 10.0);
            let g = painter.layout_no_wrap(b.into(), egui::FontId::proportional(13.0), TEXT);
            painter.rect_filled(Rect::from_min_size(pos, g.size()).expand2(Vec2::new(8.0, 4.0)), 6.0, PANEL);
            painter.galley(pos, g, Color32::WHITE);
        }
    }
}
