use super::*;

/// Three aligned strips share the same scale so coincident channels remain visible.
pub(super) fn analyzer(ui: &mut Ui, s: Option<&Scope>, wave: &mut bool) {
    let mut mode = usize::from(*wave);
    ui.add(Segmented::new(&mut mode, &[tr(Tx::ScopeRgb), tr(Tx::ScopeWave)]).width(ui.available_width()))
        .on_hover_text(ui, tr(Tx::ScopeTip));
    *wave = mode == 1;
    let Some(s) = s else { return };
    let dark = ui.ctx.theme.dark;
    let (bg, fg, colors) = if dark {
        (Color::hex(0x191919), Color::WHITE, [0xdb3e55, 0x31b974, 0x5482fb])
    } else {
        (Color::WHITE, Color::BLACK, [0xab1f33, 0x15955b, 0x3269de])
    };
    let r = ui.allocate_response(vec2(ui.available_width(), if *wave { 64. } else { 88. }), Sense::Hover);
    ui.painter().fill(r.rect, 8., bg);
    let mut plot = r.rect.shrink(5.);
    if *wave && s.wave.is_empty() {
        return;
    }
    if !*wave {
        plot.min.x += 17.;
    }
    let n = if *wave { s.wave.len() } else { 128 };
    let step = plot.width() / n as f32;
    let at = |i: usize| plot.left() + (i as f32 + 0.5) * step;
    let clip = if *wave { s.clip_wave } else { s.clip_px };
    if *wave {
        let y = |v: u8| plot.bottom() - v as f32 / 255. * plot.height();
        let mut p = ui.painter();
        p.line(
            vec2(plot.left(), y(128)),
            vec2(plot.right(), y(128)),
            1.,
            fg.alpha(0.22),
        );
        for (i, &(lo, hi)) in s.wave.iter().enumerate() {
            p.line(
                vec2(at(i), y(hi)),
                vec2(at(i), y(lo).max(y(hi) + 1.)),
                step.max(1.),
                Color::hex(colors[2]),
            );
            for v in [lo, hi] {
                if v == 0 || v == 255 {
                    p.fill(
                        Rect::from_center_size(vec2(at(i), y(v)), Vec2::splat(3.)),
                        1.,
                        Color::RED,
                    );
                }
            }
        }
    } else {
        let peak = s
            .hist
            .iter()
            .flat_map(|c| {
                c.chunks_exact(2).enumerate().map(|(i, p)| match i {
                    0 => p[1],
                    127 => p[0],
                    _ => p[0] + p[1],
                })
            })
            .max()
            .unwrap_or(0)
            .max(1) as f32;
        for (j, hist) in s.hist.iter().enumerate() {
            let height = plot.height() / 3.;
            let y = plot.top() + (j + 1) as f32 * height;
            let label = ui.layout_text(["R", "G", "B"][j], &TextStyle::new(11.).weight(Weight::Bold));
            let mut p = ui.painter();
            p.text(vec2(plot.left() - 15., y - height / 2. - label.size.y / 2.), &label, fg);
            p.line(vec2(plot.left(), y), vec2(plot.right(), y), 1., fg.alpha(0.1));
            for (i, pair) in hist.chunks_exact(2).enumerate() {
                let h = (((pair[0] + pair[1]) as f32 / peak).min(1.)).sqrt() * (height - 3.);
                if h > 0. {
                    p.fill(rect(at(i) - step / 2., y - h, step, h), 0., Color::hex(colors[j]));
                }
            }
        }
    }
    if let Some(pointer) = r.pointer.filter(|_| r.hovered) {
        let i = (((pointer.x - plot.left()) / step) as usize).min(n - 1);
        ui.painter()
            .line(vec2(at(i), plot.top()), vec2(at(i), plot.bottom()), 1., fg);
        let msg = if *wave {
            let (lo, hi) = s.wave[i];
            format!("#{}   {lo} … {hi}", i + 1)
        } else {
            let k = i * 2;
            let [red, green, blue] = std::array::from_fn(|c| s.hist[c][k] + s.hist[c][k + 1]);
            format!("{k}–{}\nR  {red}\nG  {green}\nB  {blue}", k + 1)
        };
        r.on_hover_text(ui, &msg);
    }
    if clip > 0.01 {
        ui.caption(&format!("⚠ clip {:.1}%", clip * 100.));
    }
}
