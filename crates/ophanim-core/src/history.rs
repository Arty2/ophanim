//! Undo and redo: whole drawings, which share their unchanged objects.

use crate::drawing::Drawing;
use crate::file::Background;

/// Steps that can be undone. Each holds one pointer per object, so this is about how far
/// back is useful, not memory.
const MAX_STEPS: usize = 500;

/// What a step goes back to.
#[derive(Debug, Clone)]
struct Kept {
    drawing: Drawing,
    background: Option<Behind>,
}

/// The background, if a step changed it. It's behind every version, each of which has steps
/// of its own: only where nobody changed it since does a step go back on it.
#[derive(Debug, Clone)]
struct Behind {
    before: Option<Background>,
    after: Option<Background>,
}

impl Behind {
    /// Puts back what was there before, and gives the way back from that.
    fn step(self, now: &mut Option<Background>) -> Self {
        let picture = |b: &Option<Background>| b.as_ref().map(|b| b.picture);
        // Its brightness and such aren't steps.
        let after = if picture(now) == picture(&self.after) {
            std::mem::replace(now, self.before)
        } else {
            self.after
        };
        Self {
            before: after,
            after: self.before,
        }
    }
}

/// The drawings before and after the one shown.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Kept>,
    redo: Vec<Kept>,
}

impl History {
    /// Keeps the drawing from before a change. What was undone can't be redone after it.
    pub fn push(&mut self, before: Drawing) {
        self.add(Kept {
            drawing: before,
            background: None,
        });
    }

    /// As [`Self::push`], for a change of the background as well.
    pub fn push_with(
        &mut self,
        drawing: Drawing,
        before: Option<Background>,
        after: Option<Background>,
    ) {
        self.add(Kept {
            drawing,
            background: Some(Behind { before, after }),
        });
    }

    fn add(&mut self, before: Kept) {
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
    }

    /// Goes back one step; `false` if there's none.
    pub fn undo(&mut self, now: &mut Drawing, background: &mut Option<Background>) -> bool {
        step(&mut self.undo, &mut self.redo, now, background)
    }

    /// Goes forward one step; `false` if there's none.
    pub fn redo(&mut self, now: &mut Drawing, background: &mut Option<Background>) -> bool {
        step(&mut self.redo, &mut self.undo, now, background)
    }

    /// Changes what every step goes back or forward to.
    pub fn amend(&mut self, change: impl FnMut(&mut Drawing)) {
        let kept = self.undo.iter_mut().chain(&mut self.redo);
        kept.map(|k| &mut k.drawing).for_each(change);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

fn step(
    from: &mut Vec<Kept>,
    to: &mut Vec<Kept>,
    now: &mut Drawing,
    background: &mut Option<Background>,
) -> bool {
    let Some(kept) = from.pop() else {
        return false;
    };
    to.push(Kept {
        drawing: std::mem::replace(now, kept.drawing),
        background: kept.background.map(|b| b.step(background)),
    });
    true
}
