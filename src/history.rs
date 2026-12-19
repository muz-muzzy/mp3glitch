use crate::*;

pub const HISTORY_MAX: usize = 100;

/// The opened photo (shared pixel buffer, never copied) and its display name.
#[derive(Clone)]
pub struct SrcRef {
    pub src: Arc<Source>,
    pub name: String,
}

impl PartialEq for SrcRef {
    fn eq(&self, o: &Self) -> bool {
        self.src.id == o.src.id
    }
}

/// One undo step: layers (parameters, masks), the preset list (so preset deletes/renames are undoable too) and the source photo.
#[derive(Clone, PartialEq)]
pub struct Snap {
    pub layers: Layers,
    pub presets: Arc<Vec<Preset>>,
    pub src: Option<SrcRef>,
}

pub struct History {
    pub stack: Vec<Snap>,
    pub idx: usize,
}

impl History {
    pub fn new(p: &Layers, presets: &Arc<Vec<Preset>>) -> Self {
        History {
            stack: vec![Snap {
                layers: p.clone(),
                presets: presets.clone(),
                src: None,
            }],
            idx: 0,
        }
    }
    /// Record the state as a new step (dropping any redo tail). Returns false if nothing changed.
    pub fn commit(&mut self, p: &Layers, presets: &Arc<Vec<Preset>>, src: Option<SrcRef>) -> bool {
        let cur = &self.stack[self.idx];
        if cur.layers == *p && &cur.presets == presets && cur.src == src {
            return false;
        }
        self.stack.truncate(self.idx + 1);
        self.stack.push(Snap {
            layers: p.clone(),
            presets: presets.clone(),
            src,
        });
        while self.stack.len() > HISTORY_MAX
            || (self.stack.len() > 1 && retained_bytes(&self.stack) > 768 * 1024 * 1024)
        {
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
    pub fn can_undo(&self) -> bool {
        self.idx > 0
    }
    pub fn can_redo(&self) -> bool {
        self.idx + 1 < self.stack.len()
    }
    pub fn undo(&mut self) -> Option<Snap> {
        self.can_undo().then(|| {
            self.idx -= 1;
            self.stack[self.idx].clone()
        })
    }
    pub fn redo(&mut self) -> Option<Snap> {
        self.can_redo().then(|| {
            self.idx += 1;
            self.stack[self.idx].clone()
        })
    }
}

// Count shared allocations only once. Never discard the current edit.
fn retained_bytes(stack: &[Snap]) -> usize {
    let mut seen = std::collections::HashSet::new();
    let mut bytes = 0;
    for sn in stack {
        if let Some(s) = &sn.src {
            if seen.insert(Arc::as_ptr(&s.src.full).cast::<()>()) {
                bytes += s.src.full.data.capacity();
            }
        }
        for l in &sn.layers.list {
            if let Shape::Bitmap(b) = &l.mask.shape {
                if seen.insert(Arc::as_ptr(b).cast()) {
                    bytes += b.data.capacity();
                }
            }
        }
        if seen.insert(Arc::as_ptr(&sn.presets).cast()) {
            bytes += sn
                .presets
                .iter()
                .flat_map(|p| &p.layers)
                .map(|l| l.mask.rle.capacity() * 4)
                .sum::<usize>();
        }
    }
    bytes
}
