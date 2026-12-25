//! Undo and redo: whole drawings, which share their unchanged objects.

use crate::drawing::Drawing;

/// Steps that can be undone. Each holds one pointer per object, so this is about how far
/// back is useful, not memory.
const MAX_STEPS: usize = 500;

/// The drawings before and after the one shown.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Drawing>,
    redo: Vec<Drawing>,
}

impl History {
    /// Keeps the drawing from before a change. What was undone can't be redone after it.
    pub fn push(&mut self, before: Drawing) {
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
    }

    /// Goes back one step; `false` if there's none.
    pub fn undo(&mut self, now: &mut Drawing) -> bool {
        step(&mut self.undo, &mut self.redo, now)
    }

    /// Goes forward one step; `false` if there's none.
    pub fn redo(&mut self, now: &mut Drawing) -> bool {
        step(&mut self.redo, &mut self.undo, now)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

fn step(from: &mut Vec<Drawing>, to: &mut Vec<Drawing>, now: &mut Drawing) -> bool {
    let Some(d) = from.pop() else {
        return false;
    };
    to.push(std::mem::replace(now, d));
    true
}
