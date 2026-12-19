//! Native glass shell. Only this module and its children touch the window toolkit.
use crate::*;
use rust_glass::{
    context::{Cursor, HostCommand},
    input::{Key, Modifiers},
    prelude::*,
};
mod canvas;
mod controls;
mod dialogs;
mod inspector;
mod panels;
mod scope;
mod shortcuts;
#[cfg(test)]
mod tests;

pub fn run() -> Result<(), String> {
    let icon = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .ok()
        .map(|i| {
            let r = i.to_rgba8();
            rust_glass::WindowIcon {
                width: r.width(),
                height: r.height(),
                rgba: r.into_raw(),
            }
        });
    rust_glass::run(
        Options {
            title: "MP3Glitch".into(),
            size: (1360., 860.),
            min_size: (900., 560.),
            icon,
            ..Default::default()
        },
        Shell::default(),
    )
}

#[derive(Default)]
struct Shell {
    editor: Option<Editor>,
    canvas: canvas::Canvas,
    focus_mode: bool,
    typing: bool,
    closing: bool,
    right_front: bool,
}

impl App for Shell {
    fn setup(&mut self, ctx: &mut Context) {
        let w = ctx.waker();
        let mut e = Editor::new(Arc::new(move || {
            if let Some(w) = &w {
                w.wake()
            }
        }));
        ctx.ui_scale = e.settings.ui_scale;
        ctx.theme.control_height = 29.;
        ctx.theme.spacing = 6.;
        ctx.theme.body_size = 13.;
        ctx.theme.caption_size = 12.;
        if let Some(path) = std::env::args_os().skip(1).map(PathBuf::from).find(|p| p.is_file()) {
            e.open_path(path);
        }
        self.editor = Some(e);
    }
    fn file_dropped(&mut self, ctx: &mut Context, path: &Path) {
        if let Some(e) = &mut self.editor {
            if !e.modal_open() && !self.closing {
                e.open_path(path.into());
                ctx.request_repaint();
            }
        }
    }
    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        let Some(e) = &mut self.editor else { return true };
        if let Some(job) = &e.anim {
            job.cancel();
        }
        if e.settings_dirty {
            e.tick(false, false);
        }
        self.closing = e.anim.is_some() || e.writes.pending > 0;
        if self.closing {
            e.info(tr(Tx::Pending));
            ctx.request_repaint();
        }
        if !self.closing {
            e.gen_id.fetch_add(1, Ordering::SeqCst);
        }
        !self.closing
    }
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let Some(e) = &mut self.editor else { return };
        let prev_error = e.is_error.then(|| e.status.clone());
        e.poll();
        if self.closing {
            if e.writes.pending == 0 && e.anim.is_none() {
                self.closing = false;
                if !e.is_error {
                    ctx.host_commands.push(HostCommand::Close);
                    return;
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
                ctx.input.keys.clear();
            }
        }
        let old = e.settings.clone();
        set_lang(old.lang);
        ctx.theme.dark = old.theme.is_dark(ctx.system_dark);
        ctx.theme.accent = if ctx.theme.dark {
            Color::hex(0x53a9ff)
        } else {
            Color::hex(0x096bdf)
        };
        controls::set_scroll_needs_mod(ctx, old.scroll_needs_mod);
        let old_right = e.show_right;
        let old_left = e.show_left;
        let mut changed = shortcuts::handle(e, ctx, self.typing, &mut self.focus_mode);
        if !old_left && e.show_left {
            self.right_front = false;
        }
        if old_right != e.show_right {
            self.right_front = e.show_right;
        }
        if ctx.input.pressed {
            e.layers_focus = false;
        }
        let screen = ctx.screen;
        let compact = screen.width() < 780.;
        let mut left = e.settings.left_w;
        let mut right = e.settings.right_w;
        let one = screen.width() < left + right + 170. && e.show_left && e.show_right;
        let show_l = !self.focus_mode && e.show_left && !(one && self.right_front);
        let show_r = !self.focus_mode && e.show_right && (!one || self.right_front);
        let top = if compact { 89. } else { 53. };
        let bottom = if screen.height() < 400. && !e.is_error {
            48.
        } else {
            84.
        };
        let mut view = screen;
        if !self.focus_mode {
            view.min.y += top;
            view.max.y -= bottom;
            if show_l {
                view.min.x += left + 16.;
            }
            if show_r {
                view.max.x -= right + 16.;
            }
        }
        changed |= self.canvas.show(ctx, e, view, self.typing);
        if self.focus_mode {
            let r = rect(screen.right() - 49., 10., 39., 39.);
            Panel::new("restore", r).padding(5.).adaptive().show(ctx, |ui| {
                if icon(ui, Icon::Window, tr(Tx::Restore), false) {
                    self.focus_mode = false;
                }
            });
        } else {
            if show_l {
                let r = rect(9., top, left, screen.height() - top - 10.);
                changed |= side(ctx, "inspector", r, true, &mut left, |ui| e.inspector(ui));
            }
            if show_r {
                let r = rect(screen.right() - right - 9., top, right, screen.height() - top - 10.);
                changed |= side(ctx, "stack", r, false, &mut right, |ui| e.stack_panel(ui));
            }
            e.settings.left_w = left;
            e.settings.right_w = right;
            let bar = rect(9., 8., screen.width() - 18., top - 14.);
            Panel::new("toolbar", bar).corner(20.).padding(5.).show(ctx, |ui| {
                changed |= toolbar(
                    ui,
                    e,
                    &mut self.focus_mode,
                    &mut self.right_front,
                    &mut self.canvas,
                    compact,
                    (show_l, show_r),
                );
            });
            canvas_tools(ctx, e, view, self.canvas.zoom, bottom);
        }
        if e.tools.ffmpeg.is_none() {
            let msg = trf(Tx::FfmpegBanner, &[&install_hint()]);
            let w = view.width().min(500.);
            Panel::new("missing", rect(view.center().x - w / 2., view.top() + 8., w, 76.))
                .padding(9.)
                .show(ctx, |ui| {
                    ui.label(&msg);
                });
        }
        e.dialogs(ctx);
        self.typing = ctx.ime_area.is_some();
        let dragging = ctx.input.down;
        if e.settings != old {
            e.settings_dirty = true;
            ctx.request_repaint();
        }
        if !dragging && ctx.ui_scale != e.settings.ui_scale {
            ctx.ui_scale = e.settings.ui_scale;
            ctx.request_repaint();
        }
        if let Some(delay) = e.tick(changed, dragging) {
            ctx.request_repaint_after(delay);
        }
        if e.is_error && prev_error.as_ref() != Some(&e.status) {
            ctx.toast(Some(Icon::Warning), e.status.clone());
        }
        if changed {
            ctx.request_repaint();
        }
    }
}

fn side(
    ctx: &mut Context,
    id: &'static str,
    r: Rect,
    left: bool,
    width: &mut f32,
    f: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    Panel::new(id, r).corner(22.).padding(11.).adaptive().show(ctx, |ui| {
        let changed = ScrollArea::new().id(id).insets(4., 12.).fade(5., 8.).show(ui, |ui| {
            ui.max_rect.max.x -= 5.;
            ui.spacing = 7.;
            f(ui)
        });
        let edge = if left { r.right() } else { r.left() };
        let hit = rect(edge - 5., r.top() + 18., 10., r.height() - 36.);
        let grab = ui
            .ctx
            .interact(ui.make_id("resize"), hit, ui.ctx.screen, ui.layer, Sense::Drag);
        if grab.held || grab.hovered {
            ui.ctx.cursor = Cursor::ResizeHorizontal;
        }
        if grab.held && !grab.pressed {
            *width = if left {
                (*width + grab.delta.x).clamp(LEFT_MIN, LEFT_MAX)
            } else {
                (*width - grab.delta.x).clamp(RIGHT_MIN, RIGHT_MAX)
            };
            ui.ctx.request_repaint();
        }
        changed
    })
}

fn icon(ui: &mut Ui, ic: Icon, tip: &str, on: bool) -> bool {
    let r = ui.add(Button::icon_only(ic).selected(on).width(29.));
    ui.ctx.access_label(r.id, tip);
    r.on_hover_text(ui, tip).clicked()
}
fn toolbar(
    ui: &mut Ui,
    e: &mut Editor,
    focus: &mut bool,
    right_front: &mut bool,
    canvas: &mut canvas::Canvas,
    compact: bool,
    visible: (bool, bool),
) -> bool {
    let mut changed = false;
    let area = ui.max_rect;
    let row = |y| rect(area.left(), area.top() + y, area.width(), 29.);
    ui.row_in_rect("files", row(0.), |ui| {
        ui.spacing = 4.;
        if icon(ui, Icon::Folder, tr(Tx::Open), false) {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(
                    tr(Tx::ImageFilter),
                    &["png", "jpg", "jpeg", "webp", "heic", "bmp", "gif", "tif", "tiff"],
                )
                .pick_file()
            {
                e.open_path(path);
            }
        }
        if icon(ui, Icon::Copy, tr(Tx::Paste), false) {
            e.paste_from_clipboard();
        }
        let undo = trf(Tx::UndoTip, &[&e.settings.shortcut(Action::Undo).label()]);
        let redo = trf(Tx::RedoTip, &[&e.settings.shortcut(Action::Redo).label()]);
        if ui.add_enabled(e.hist_dirty || e.history.can_undo(), |ui| {
            icon(ui, Icon::Backward, &undo, false)
        }) {
            changed |= e.undo();
        }
        ui.caption(&format!("{}/{}", e.history.idx + 1, e.history.stack.len()));
        if ui.add_enabled(e.history.can_redo(), |ui| icon(ui, Icon::Forward, &redo, false)) {
            changed |= e.redo();
        }
    });
    let x = if compact {
        0.
    } else {
        (area.width() / 2. - 155.).max(198.)
    };
    ui.row_in_rect(
        "view",
        row(if compact { 36. } else { 0. }).translate(vec2(x, 0.)),
        |ui| {
            ui.spacing = 4.;
            if ui.add(Button::new("Pixel").selected(e.nearest)).clicked() {
                e.nearest = !e.nearest;
            }
            if ui.add(Button::new(tr(Tx::FitBtn)).selected(e.fit)).clicked() {
                e.fit = true;
            }
            if ui.button("1:1").clicked() {
                canvas.actual_size = true;
            }
            if ui
                .add(Button::new(tr(Tx::BeforeAfter)).selected(e.compare))
                .on_hover_text(ui, tr(Tx::CompareTip))
                .clicked()
            {
                e.compare = !e.compare;
            }
            if e.compare
                && icon(
                    ui,
                    if e.compare_vertical {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    },
                    tr(if e.compare_vertical {
                        Tx::WipeVertical
                    } else {
                        Tx::WipeHorizontal
                    }),
                    false,
                )
            {
                e.compare_vertical = !e.compare_vertical;
            }
        },
    );
    ui.row_in_rect("layout", rect(area.right() - 134., area.top(), 134., 29.), |ui| {
        ui.spacing = 4.;
        if icon(
            ui,
            Icon::Sliders,
            &trf(Tx::LeftPanelTip, &[&e.settings.shortcut(Action::ToggleLeft).label()]),
            visible.0,
        ) {
            e.show_left = !visible.0;
            *right_front = false;
        }
        if icon(
            ui,
            Icon::Layers,
            &trf(Tx::RightPanelTip, &[&e.settings.shortcut(Action::ToggleRight).label()]),
            visible.1,
        ) {
            e.show_right = !visible.1;
            *right_front = true;
        }
        if icon(ui, Icon::Window, tr(Tx::FocusMode), false) {
            *focus = true;
        }
        if icon(ui, Icon::Gear, tr(Tx::SettingsBtn), e.settings_open) {
            e.settings_open = true;
        }
    });
    changed
}
fn canvas_tools(ctx: &mut Context, e: &mut Editor, view: Rect, zoom: f32, bottom: f32) {
    let y = ctx.screen.bottom() - bottom + 3.;
    let w = view.width().min(348.);
    let r = rect(view.center().x - w / 2., y, w, 39.);
    Panel::new("tools", r)
        .corner(Corner::Capsule)
        .padding(5.)
        .adaptive()
        .show(ctx, |ui| {
            let tools = [
                (MaskTool::Off, Tx::ToolOff, Tx::ToolOffTip),
                (MaskTool::Rect, Tx::ToolRect, Tx::ToolRectTip),
                (MaskTool::Lasso, Tx::ToolLasso, Tx::ToolLassoTip),
                (MaskTool::Brush, Tx::ToolBrush, Tx::ToolBrushTip),
            ];
            if w < 260. {
                let mut k = e.tool as usize;
                if ComboBox::new(&mut k, &tools.map(|t| tr(t.1))).width(w - 10.).show(ui) {
                    e.tool = tools[k].0;
                    e.move_mask = false;
                }
            } else {
                ui.horizontal(|ui| {
                    ui.spacing = 2.;
                    for (tool, name, hint) in tools {
                        if ui
                            .add(Button::new(tr(name)).width((w - 16.) / 4.).selected(tool == e.tool))
                            .on_hover_text(ui, &format!("{}\n{}", tr(hint), tr(Tx::PanHint)))
                            .clicked()
                        {
                            e.tool = tool;
                            e.move_mask = false;
                        }
                    }
                });
            }
        });
    if bottom > 50. || e.is_error {
        let r = rect(view.left(), ctx.screen.bottom() - 36., view.width(), 30.);
        Panel::new("status", r).padding(6.).corner(14.).show(ctx, |ui| {
            let status = if let Some(job) = &e.anim {
                format!("GIF / MP4  {}/{}", job.progress.load(Ordering::Relaxed), job.total)
            } else {
                e.status.clone()
            };
            let metrics = trf(Tx::MsZoom, &[&e.last_ms, &format!("{:.0}", zoom * 100.)]);
            let text = if e.is_error {
                format!("⚠ {status}")
            } else if e.busy || e.loading {
                format!("◌ {status}")
            } else {
                status
            };
            let ink = if e.is_error {
                Color::RED
            } else {
                ui.surface.text_color()
            };
            let tip = format!(
                "{text}\n{}",
                trf(Tx::OriginalHint, &[&e.settings.shortcut(Action::ShowOriginal).label()])
            );
            let mut area = ui.max_rect;
            if area.width() > 250. {
                let m = ui.layout_text(&metrics, &TextStyle::new(12.));
                let p = vec2(area.right() - m.size.x - 2., area.top() + 1.);
                ui.painter().text(p, &m, ink);
                area.max.x = p.x - 9.;
            }
            let line = ui.layout_text(&text.replace('\n', " "), &TextStyle::new(12.));
            let mut p = ui.painter();
            p.clip = area;
            p.text(area.min + vec2(3., 1.), &line, ink);
            ui.interact(ui.make_id("details"), area, Sense::Hover)
                .on_hover_text(ui, &tip);
        });
    }
}
