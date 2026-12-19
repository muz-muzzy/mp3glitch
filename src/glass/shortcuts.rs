use super::*;

// Stable on-disk names from releases before 1.2. Text input uses the host's
// layout; shortcut matching deliberately does not compare localized labels.
const SYMBOLS: &[(char, &str)] = &[
    ('[', "OpenBracket"),
    (']', "CloseBracket"),
    ('{', "OpenCurlyBracket"),
    ('}', "CloseCurlyBracket"),
    ('=', "Equals"),
    ('+', "Plus"),
    ('-', "Minus"),
    (':', "Colon"),
    (',', "Comma"),
    ('.', "Period"),
    (';', "Semicolon"),
    ('\\', "Backslash"),
    ('/', "Slash"),
    ('|', "Pipe"),
    ('?', "Questionmark"),
    ('!', "Exclamationmark"),
    ('`', "Backtick"),
    ('\'', "Quote"),
];
fn binding(k: Key, m: Modifiers) -> Shortcut {
    let key = match k {
        Key::Char(c) => SYMBOLS
            .iter()
            .find(|s| s.0 == c)
            .map_or_else(|| c.to_uppercase().to_string(), |s| s.1.into()),
        Key::Left | Key::Right | Key::Up | Key::Down => format!("Arrow{k:?}"),
        Key::F(n) => format!("F{n}"),
        _ => format!("{k:?}"),
    };
    Shortcut {
        key,
        cmd: m.command,
        shift: m.shift,
        alt: m.alt,
        ctrl: m.ctrl && !m.command,
    }
}
fn key_for(s: &str) -> Option<Key> {
    if let Some(&(c, _)) = SYMBOLS.iter().find(|t| t.1 == s) {
        return Some(Key::Char(c));
    }
    if s.chars().count() == 1 {
        return Some(Key::Char(s.chars().next()?.to_ascii_lowercase()));
    }
    if let Some(n) = s.strip_prefix('F').and_then(|n| n.parse().ok()) {
        return Some(Key::F(n));
    }
    [
        Key::Space,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Backspace,
        Key::Delete,
        Key::Enter,
        Key::Tab,
        Key::Escape,
    ]
    .into_iter()
    .find(|&k| binding(k, Modifiers::default()).key == s)
}
pub fn held(ctx: &Context, s: Shortcut) -> bool {
    key_for(&s.key).is_some_and(|k| ctx.input.key_down(k) && binding(k, ctx.input.modifiers) == s)
}
pub fn handle(e: &mut Editor, ctx: &mut Context, typing: bool, focus: &mut bool) -> bool {
    if let Some(a) = e.capturing {
        if let Some(&(k, m)) = ctx.input.keys.first() {
            if k != Key::Escape || m != Modifiers::default() {
                e.settings.bind(a, binding(k, m));
            }
            e.capturing = None;
            ctx.input.keys.clear();
            ctx.input.text.clear();
            ctx.request_repaint();
        }
        return false;
    }
    if e.modal_open() || typing || !ctx.input.focused {
        return false;
    }
    let mut changed = false;
    for (k, m) in ctx.input.keys.clone() {
        let b = binding(k, m);
        if let Some(a) = Action::ALL.into_iter().find(|&a| e.settings.shortcut(a) == b) {
            if a == Action::Copy && e.layers_focus && b == Action::Copy.default_shortcut() {
                e.copy_layers();
            } else {
                e.run_action(a, &mut changed);
            }
        } else {
            match k {
                Key::Escape if *focus => *focus = false,
                Key::F(6) => *focus = !*focus,
                Key::Char('v') if m.command => {
                    if e.layers_focus && !e.layer_clip.is_empty() {
                        e.paste_layers()
                    } else {
                        e.paste_from_clipboard()
                    }
                }
                Key::Char('d') if m.command && !m.shift => e.dup_layers(&e.selected_idx()),
                Key::Delete | Key::Backspace if !m.command => e.delete_layers(&e.selected_idx()),
                Key::Char('y') if m.command => changed |= e.redo(),
                Key::Char(c @ ('+' | '=' | '-' | '0')) if m.command => {
                    let value = match c {
                        '0' => 1.,
                        '-' => e.settings.ui_scale - UI_SCALE_STEP,
                        _ => e.settings.ui_scale + UI_SCALE_STEP,
                    };
                    e.settings.ui_scale = ((value * 100.).round() / 100.).clamp(UI_SCALE_MIN, UI_SCALE_MAX);
                    e.info(trf(Tx::UiScaleMsg, &[&format!("{:.0}", 100. * e.settings.ui_scale)]));
                }
                _ => continue,
            }
        }
        ctx.input.take_key(k);
        ctx.request_repaint();
    }
    changed
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_keys() {
        for a in Action::ALL {
            let s = a.default_shortcut();
            let m = Modifiers {
                command: s.cmd,
                shift: s.shift,
                ..Default::default()
            };
            assert_eq!(binding(key_for(&s.key).unwrap(), m), s);
        }
    }
}
