//! Keyboard, pointer and text input.
//!
//! The window host turns platform events into [`Event`]s. The state of the
//! current frame is in [`Context::input`](crate::Context::input).

use crate::accessibility::Action;
use crate::context::Id;
use crate::geometry::{Vec2, vec2};

/// How far the pointer may move between a secondary press and release and
/// still count as a click rather than a drag.
const DRAG_THRESHOLD: f32 = 5.0;

/// A key that widgets react to. Letters arrive lowercase in [`Key::Char`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// A character key, lowercase.
    Char(char),
    /// A function key, numbered from 1: F1 is `F(1)`, F12 is `F(12)`.
    F(u8),
}

/// Modifier keys held during a key press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt, or Option on macOS.
    pub alt: bool,
    /// The key for shortcuts: Command on macOS, Control elsewhere.
    pub command: bool,
}

/// Something that happened since the last frame. Positions are in points.
#[derive(Clone, Debug)]
pub enum Event {
    /// The pointer moved to this position.
    PointerMoved(Vec2),
    /// The pointer left the window.
    PointerLeft,
    /// The primary button or a touch went down.
    PointerDown,
    /// The primary button or a touch went up.
    PointerUp,
    /// The middle button went down.
    MiddleDown,
    /// The middle button went up.
    MiddleUp,
    /// The secondary button went down.
    SecondaryDown,
    /// The secondary button went up.
    SecondaryUp,
    /// A pinch gesture by this zoom factor (above 1 zooms in, below 1 zooms
    /// out). Factors of several events in one frame multiply.
    Pinch(f32),
    /// The wheel or touchpad scrolled by this many points.
    Scroll(Vec2),
    /// A key was pressed.
    Key(Key),
    /// A key was released.
    KeyUp(Key),
    /// Text was typed.
    Text(String),
    /// The modifier keys changed.
    Modifiers(Modifiers),
    /// The window gained (`true`) or lost focus.
    Focus(bool),
    /// Text was pasted from the clipboard.
    Paste(String),
    /// Text an input method is composing and has not committed yet. The
    /// range is the cursor or selection inside it, in bytes. An empty string
    /// ends the composition.
    Preedit(String, Option<(usize, usize)>),
    /// A request from assistive technology, such as a screen reader.
    Access(Id, Action),
}

/// Text an input method is composing, shown at the caret of the focused
/// field.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preedit {
    /// The text so far.
    pub text: String,
    /// The cursor or selection inside the text, in bytes.
    pub cursor: Option<(usize, usize)>,
}

/// Input state of the current frame.
#[derive(Clone, Debug)]
pub struct Input {
    /// Pointer position, or `None` outside the window.
    pub pointer: Option<Vec2>,
    /// How far the pointer moved since the last frame.
    pub delta: Vec2,
    /// The primary button is down.
    pub down: bool,
    /// The primary button went down this frame.
    pub pressed: bool,
    /// The primary button went up this frame.
    pub released: bool,
    /// The middle button is down.
    pub middle_down: bool,
    /// The middle button went down this frame.
    pub middle_pressed: bool,
    /// The middle button went up this frame.
    pub middle_released: bool,
    /// The secondary button is down.
    pub secondary_down: bool,
    /// The secondary button went down this frame.
    pub secondary_pressed: bool,
    /// The secondary button went up this frame.
    pub secondary_released: bool,
    /// The secondary button was clicked: pressed and released without
    /// dragging. Set on release, not on press.
    pub secondary_clicked: bool,
    /// This frame's press is the second of a double click.
    pub double_clicked: bool,
    /// Where the last primary press started.
    pub press_origin: Vec2,
    /// Wheel movement this frame. Shift turns vertical movement sideways.
    pub scroll: Vec2,
    /// Pinch zoom factor this frame: 1 when there is no pinch, above 1 zooms
    /// in and below 1 zooms out.
    pub zoom_delta: f32,
    /// Keys pressed this frame. Widgets remove the ones they handle with
    /// [`Input::take_key`].
    pub keys: Vec<(Key, Modifiers)>,
    /// Text typed or pasted this frame.
    pub text: String,
    /// Modifier keys held now.
    pub modifiers: Modifiers,
    /// The window has keyboard focus.
    pub focused: bool,
    /// Text an input method is composing. Persists across frames.
    pub preedit: Option<Preedit>,
    last_press: f64,
    /// A press and its release in the same frame: the release waits one frame.
    deferred_up: bool,
    deferred_middle_up: bool,
    deferred_secondary_up: bool,
    /// The secondary press moved past the click distance.
    secondary_dragged: bool,
    /// Where the secondary press started.
    secondary_press_origin: Vec2,
    /// Keys held down, including keys that auto-repeat.
    down_keys: Vec<Key>,
    /// The interface scale used to convert the last frame's coordinates.
    ui_scale: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            pointer: None,
            delta: Vec2::ZERO,
            down: false,
            pressed: false,
            released: false,
            middle_down: false,
            middle_pressed: false,
            middle_released: false,
            secondary_down: false,
            secondary_pressed: false,
            secondary_released: false,
            secondary_clicked: false,
            double_clicked: false,
            press_origin: Vec2::ZERO,
            scroll: Vec2::ZERO,
            zoom_delta: 1.0,
            keys: Vec::new(),
            text: String::new(),
            modifiers: Modifiers::default(),
            focused: false,
            preedit: None,
            last_press: -10.0,
            deferred_up: false,
            deferred_middle_up: false,
            deferred_secondary_up: false,
            secondary_dragged: false,
            secondary_press_origin: Vec2::ZERO,
            down_keys: Vec::new(),
            ui_scale: 1.0,
        }
    }
}

impl Input {
    /// Creates the state of a focused window without input.
    pub fn new() -> Self {
        Self { focused: true, ..Default::default() }
    }

    /// Starts a frame: clears what lasted one frame and applies `events`.
    #[allow(dead_code)]
    pub(crate) fn begin(&mut self, events: &[Event], time: f64) {
        self.begin_scaled(events, time, 1.0);
    }

    /// Starts a frame whose event positions are divided by `ui_scale`. Stored
    /// coordinates from the previous frame are rescaled when the interface
    /// scale changed, so the pointer stays on the same physical spot.
    pub(crate) fn begin_scaled(&mut self, events: &[Event], time: f64, ui_scale: f32) {
        let scale = if ui_scale.is_finite() && ui_scale > 0.0 { ui_scale } else { 1.0 };
        if (self.ui_scale - scale).abs() > 1e-6 {
            let k = self.ui_scale / scale;
            if let Some(p) = &mut self.pointer {
                *p = *p * k;
            }
            self.press_origin = self.press_origin * k;
            self.secondary_press_origin = self.secondary_press_origin * k;
            self.ui_scale = scale;
        }
        self.delta = Vec2::ZERO;
        self.pressed = false;
        self.released = false;
        self.middle_pressed = false;
        self.middle_released = false;
        self.secondary_pressed = false;
        self.secondary_released = false;
        self.secondary_clicked = false;
        self.double_clicked = false;
        self.scroll = Vec2::ZERO;
        self.zoom_delta = 1.0;
        self.keys.clear();
        self.text.clear();
        if std::mem::take(&mut self.deferred_up) {
            self.released = true;
            self.down = false;
        }
        if std::mem::take(&mut self.deferred_middle_up) {
            self.middle_released = true;
            self.middle_down = false;
        }
        if std::mem::take(&mut self.deferred_secondary_up) {
            self.secondary_released = true;
            self.secondary_down = false;
            self.secondary_clicked = !self.secondary_dragged;
        }
        for e in events {
            match e {
                Event::PointerMoved(p) => {
                    let p = *p / scale;
                    if let Some(old) = self.pointer {
                        self.delta += p - old;
                    }
                    self.pointer = Some(p);
                    if self.secondary_down
                        && (p - self.secondary_press_origin).length() >= DRAG_THRESHOLD
                    {
                        self.secondary_dragged = true;
                    }
                }
                Event::PointerLeft => {
                    if !self.down && !self.middle_down && !self.secondary_down {
                        self.pointer = None;
                    }
                }
                Event::PointerDown => {
                    self.pressed = true;
                    self.down = true;
                    let p = self.pointer.unwrap_or(vec2(-1.0, -1.0));
                    self.double_clicked =
                        time - self.last_press < 0.35 && (p - self.press_origin).length() < 5.0;
                    self.last_press = if self.double_clicked { -10.0 } else { time };
                    self.press_origin = p;
                }
                Event::PointerUp => {
                    if self.pressed {
                        self.deferred_up = true;
                    } else {
                        self.released = true;
                        self.down = false;
                    }
                }
                Event::MiddleDown => {
                    self.middle_pressed = true;
                    self.middle_down = true;
                }
                Event::MiddleUp => {
                    if self.middle_pressed {
                        self.deferred_middle_up = true;
                    } else if self.middle_down {
                        self.middle_released = true;
                        self.middle_down = false;
                    }
                }
                Event::SecondaryDown => {
                    self.secondary_pressed = true;
                    self.secondary_down = true;
                    self.secondary_dragged = false;
                    self.secondary_press_origin = self.pointer.unwrap_or(vec2(-1.0, -1.0));
                }
                Event::SecondaryUp => {
                    if self.secondary_pressed {
                        self.deferred_secondary_up = true;
                    } else if self.secondary_down {
                        self.secondary_released = true;
                        self.secondary_down = false;
                        self.secondary_clicked = !self.secondary_dragged;
                    }
                }
                Event::Pinch(factor) => {
                    if factor.is_finite() && *factor > 0.0 {
                        self.zoom_delta *= *factor;
                    }
                }
                Event::Scroll(d) => self.scroll += *d / scale,
                Event::Key(k) => {
                    if !self.down_keys.contains(k) {
                        self.down_keys.push(*k);
                    }
                    self.keys.push((*k, self.modifiers));
                }
                Event::KeyUp(k) => self.down_keys.retain(|x| x != k),
                Event::Text(t) => self.text.push_str(t),
                Event::Paste(t) => self.text.push_str(t),
                Event::Preedit(t, c) => {
                    self.preedit = (!t.is_empty()).then(|| Preedit { text: t.clone(), cursor: *c });
                }
                Event::Access(..) => {}
                Event::Modifiers(m) => self.modifiers = *m,
                Event::Focus(f) => {
                    self.focused = *f;
                    if !*f {
                        if self.down {
                            self.down = false;
                            self.released = true;
                        }
                        if self.middle_down {
                            self.middle_down = false;
                            self.middle_released = true;
                        }
                        if self.secondary_down {
                            self.secondary_down = false;
                            self.secondary_released = true;
                            self.secondary_clicked = false;
                        }
                        self.deferred_up = false;
                        self.deferred_middle_up = false;
                        self.deferred_secondary_up = false;
                        self.down_keys.clear();
                        self.modifiers = Modifiers::default();
                    }
                }
            }
        }
        // Shift turns a mouse wheel sideways.
        if self.modifiers.shift && self.scroll.x == 0.0 {
            self.scroll = vec2(self.scroll.y, 0.0);
        }
    }

    /// Another frame is needed to deliver everything.
    pub(crate) fn pending(&self) -> bool {
        self.deferred_up || self.deferred_middle_up || self.deferred_secondary_up
    }

    /// Returns `true` if `key` was pressed this frame and no widget took it.
    pub fn key(&self, key: Key) -> bool {
        self.keys.iter().any(|x| x.0 == key)
    }

    /// Returns `true` while `key` is held down.
    pub fn key_down(&self, key: Key) -> bool {
        self.down_keys.contains(&key)
    }

    /// Returns `true` if `key` was pressed this frame, and removes it so
    /// widgets drawn later do not see it.
    pub fn take_key(&mut self, key: Key) -> bool {
        let n = self.keys.len();
        self.keys.retain(|x| x.0 != key);
        n != self.keys.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_within_one_frame_is_not_lost() {
        let mut i = Input::new();
        i.begin(&[Event::PointerMoved(vec2(1.0, 1.0)), Event::PointerDown, Event::PointerUp], 0.0);
        assert!(i.pressed && i.down && !i.released && i.pending());
        i.begin(&[], 0.016);
        assert!(!i.pressed && !i.down && i.released);
    }

    #[test]
    fn double_click() {
        let mut i = Input::new();
        for (t, want) in [(0.0, false), (0.2, true), (0.3, false)] {
            i.begin(&[Event::PointerMoved(vec2(1.0, 1.0)), Event::PointerDown], t);
            assert_eq!(i.double_clicked, want);
            i.begin(&[Event::PointerUp], t + 0.05);
        }
    }

    #[test]
    fn middle_and_secondary_buttons_track_press_hold_and_release() {
        let mut i = Input::new();
        i.begin(&[Event::PointerMoved(vec2(10.0, 10.0)), Event::MiddleDown], 0.0);
        assert!(i.middle_pressed && i.middle_down && !i.middle_released);
        i.begin(&[], 0.016);
        assert!(!i.middle_pressed && i.middle_down && !i.middle_released);
        i.begin(&[Event::MiddleUp], 0.032);
        assert!(i.middle_released && !i.middle_down);
        i.begin(&[], 0.048);
        assert!(!i.middle_released);

        i.begin(&[Event::SecondaryDown], 0.064);
        assert!(i.secondary_pressed && i.secondary_down && !i.secondary_released);
        assert!(!i.secondary_clicked, "a click is reported on release");
        i.begin(&[Event::SecondaryUp], 0.080);
        assert!(i.secondary_released && !i.secondary_down && i.secondary_clicked);
        i.begin(&[], 0.096);
        assert!(!i.secondary_released && !i.secondary_clicked);
    }

    #[test]
    fn a_secondary_drag_is_not_a_click() {
        let mut i = Input::new();
        i.begin(&[Event::PointerMoved(vec2(10.0, 10.0)), Event::SecondaryDown], 0.0);
        i.begin(&[Event::PointerMoved(vec2(40.0, 10.0))], 0.016);
        i.begin(&[Event::SecondaryUp], 0.032);
        assert!(i.secondary_released && !i.secondary_clicked);
        // A tiny wobble still counts as a click.
        i.begin(&[Event::SecondaryDown], 0.048);
        i.begin(&[Event::PointerMoved(vec2(42.0, 10.0))], 0.064);
        i.begin(&[Event::SecondaryUp], 0.080);
        assert!(i.secondary_released && i.secondary_clicked);
    }

    #[test]
    fn a_quick_secondary_click_is_delivered_next_frame() {
        let mut i = Input::new();
        i.begin(
            &[Event::PointerMoved(vec2(10.0, 10.0)), Event::SecondaryDown, Event::SecondaryUp],
            0.0,
        );
        assert!(i.secondary_pressed && i.secondary_down && !i.secondary_clicked && i.pending());
        i.begin(&[], 0.016);
        assert!(!i.secondary_down && i.secondary_released && i.secondary_clicked);
    }

    #[test]
    fn losing_focus_releases_buttons_and_keys() {
        let mut i = Input::new();
        i.begin(
            &[
                Event::PointerMoved(vec2(10.0, 10.0)),
                Event::MiddleDown,
                Event::SecondaryDown,
                Event::Key(Key::Space),
            ],
            0.0,
        );
        assert!(i.middle_down && i.secondary_down && i.key_down(Key::Space));
        i.begin(&[Event::Focus(false)], 0.016);
        assert!(!i.middle_down && i.middle_released);
        assert!(!i.secondary_down && i.secondary_released && !i.secondary_clicked);
        assert!(!i.key_down(Key::Space));
    }

    #[test]
    fn pinch_factors_multiply_and_reset() {
        let mut i = Input::new();
        i.begin(&[Event::Pinch(1.25), Event::Pinch(1.2)], 0.0);
        assert!((i.zoom_delta - 1.5).abs() < 1e-5);
        i.begin(&[], 0.016);
        assert_eq!(i.zoom_delta, 1.0);
    }

    #[test]
    fn ui_scale_scales_pointer_and_scroll() {
        let mut i = Input::new();
        i.begin_scaled(
            &[Event::PointerMoved(vec2(100.0, 80.0)), Event::Scroll(vec2(10.0, -20.0))],
            0.0,
            2.0,
        );
        assert_eq!(i.pointer, Some(vec2(50.0, 40.0)));
        assert_eq!(i.scroll, vec2(5.0, -10.0));
        // Without a new move, the pointer stays at the same physical spot
        // when the scale changes.
        i.begin_scaled(&[], 0.016, 1.0);
        assert_eq!(i.pointer, Some(vec2(100.0, 80.0)));
    }
}
