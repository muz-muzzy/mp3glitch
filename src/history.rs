use crate::*;

pub const HISTORY_MAX: usize = 100;

/// One undo step: slider values plus the preset list (so preset deletes/renames are undoable too).
#[derive(Clone, PartialEq)]
pub struct Snap {
    pub params: Params,
    pub presets: Vec<Preset>,
}

pub struct History {
    pub stack: Vec<Snap>,
    pub idx: usize,
}

impl History {
    pub fn new(p: &Params, presets: &[Preset]) -> Self {
        History { stack: vec![Snap { params: p.clone(), presets: presets.to_vec() }], idx: 0 }
    }
    /// Record the state as a new step (dropping any redo tail). Returns false if nothing changed.
    pub fn commit(&mut self, p: &Params, presets: &[Preset]) -> bool {
        let cur = &self.stack[self.idx];
        if cur.params == *p && cur.presets == presets {
            return false;
        }
        self.stack.truncate(self.idx + 1);
        self.stack.push(Snap { params: p.clone(), presets: presets.to_vec() });
        if self.stack.len() > HISTORY_MAX {
            self.stack.remove(0);
        }
        self.idx = self.stack.len() - 1;
        true
    }
    pub fn can_undo(&self) -> bool { self.idx > 0 }
    pub fn can_redo(&self) -> bool { self.idx + 1 < self.stack.len() }
    pub fn undo(&mut self) -> Option<Snap> {
        self.can_undo().then(|| { self.idx -= 1; self.stack[self.idx].clone() })
    }
    pub fn redo(&mut self) -> Option<Snap> {
        self.can_redo().then(|| { self.idx += 1; self.stack[self.idx].clone() })
    }
}
