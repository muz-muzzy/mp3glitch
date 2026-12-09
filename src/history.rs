use crate::*;

pub const HISTORY_MAX: usize = 100;

/// The opened photo (shared pixel buffer, never copied) and its display name.
#[derive(Clone)]
pub struct SrcRef {
    pub src: Arc<Source>,
    pub name: String,
}

impl PartialEq for SrcRef {
    fn eq(&self, o: &Self) -> bool { self.src.id == o.src.id }
}

/// One undo step: layers (parameters, masks), the preset list (so preset deletes/renames are undoable too) and the source photo.
#[derive(Clone, PartialEq)]
pub struct Snap {
    pub layers: Layers,
    pub presets: Vec<Preset>,
    pub src: Option<SrcRef>,
}

pub struct History {
    pub stack: Vec<Snap>,
    pub idx: usize,
}

impl History {
    pub fn new(p: &Layers, presets: &[Preset]) -> Self {
        History { stack: vec![Snap { layers: p.clone(), presets: presets.to_vec(), src: None }], idx: 0 }
    }
    /// Record the state as a new step (dropping any redo tail). Returns false if nothing changed.
    pub fn commit(&mut self, p: &Layers, presets: &[Preset], src: Option<SrcRef>) -> bool {
        let cur = &self.stack[self.idx];
        if cur.layers == *p && cur.presets == presets && cur.src == src {
            return false;
        }
        self.stack.truncate(self.idx + 1);
        self.stack.push(Snap { layers: p.clone(), presets: presets.to_vec(), src });
        if self.stack.len() > HISTORY_MAX {
            self.stack.remove(0);
        }
        self.idx = self.stack.len() - 1;
        true
    }
    /// The first photo ever opened belongs to every step so far (undo never "closes" the image).
    pub fn adopt_first_source(&mut self, s: &SrcRef) {
        for sn in self.stack.iter_mut().filter(|sn| sn.src.is_none()) {
            sn.src = Some(s.clone());
        }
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
