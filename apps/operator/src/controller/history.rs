//! Undo and redo.
//!
//! Every finished change to the open playlist (or to the opened library
//! deck) is *committed*: the state before it goes onto the undo stack.
//! Changes in progress, such as a drag, aren't committed until they end, so
//! one drag is one undo step. Whole copies are kept: a playlist is
//! kilobytes of text, and copying it is simpler and safer than recording
//! each kind of change.

/// How many steps can be undone.
const MAX_STEPS: usize = 200;

/// The undo history of one document.
#[derive(Debug, Default)]
pub(crate) struct History<T> {
    /// The state after the last committed change.
    committed: T,
    /// Earlier states, oldest first.
    undo: Vec<T>,
    /// States undone, most recently undone last.
    redo: Vec<T>,
}

impl<T: Clone + PartialEq> History<T> {
    /// Starts a new history at `state` (a document was opened).
    /// Every state kept for undo and redo (the pictures they use stay
    /// stored, ADR-0009).
    pub(crate) fn states(&self) -> impl Iterator<Item = &T> {
        self.undo.iter().chain(&self.redo)
    }

    pub(crate) fn reset(&mut self, state: T) {
        self.committed = state;
        self.undo.clear();
        self.redo.clear();
    }

    /// Records `current` as a finished change. Nothing happens if it is the
    /// same as the last committed state.
    pub(crate) fn commit(&mut self, current: &T) {
        if *current == self.committed {
            return;
        }
        let previous = std::mem::replace(&mut self.committed, current.clone());
        self.undo.push(previous);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The state before the last change, if any. `current` is committed
    /// first, so a change still in progress is undone too.
    pub(crate) fn undo(&mut self, current: &T) -> Option<T> {
        self.commit(current);
        let previous = self.undo.pop()?;
        let undone = std::mem::replace(&mut self.committed, previous.clone());
        self.redo.push(undone);
        Some(previous)
    }

    /// Changes every state kept, the current one included: someone else's
    /// change (ADR-0024), which undo and redo keep.
    pub(crate) fn change_every_state(&mut self, change: impl Fn(&mut T)) {
        change(&mut self.committed);
        self.undo.iter_mut().chain(&mut self.redo).for_each(change);
    }

    /// The state the last undo went back from, if any.
    pub(crate) fn redo(&mut self, current: &T) -> Option<T> {
        if *current != self.committed {
            // Something changed since the undo: there's nothing to redo.
            self.commit(current);
            return None;
        }
        let next = self.redo.pop()?;
        let previous = std::mem::replace(&mut self.committed, next.clone());
        self.undo.push(previous);
        Some(next)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/controller/history.rs"]
mod tests;
