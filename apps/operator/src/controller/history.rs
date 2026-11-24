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
pub(super) struct History<T> {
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
    /// stored, ADR-0023).
    pub(super) fn states(&self) -> impl Iterator<Item = &T> {
        self.undo.iter().chain(&self.redo)
    }

    pub(super) fn reset(&mut self, state: T) {
        self.committed = state;
        self.undo.clear();
        self.redo.clear();
    }

    /// Records `current` as a finished change. Nothing happens if it is the
    /// same as the last committed state.
    pub(super) fn commit(&mut self, current: &T) {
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
    pub(super) fn undo(&mut self, current: &T) -> Option<T> {
        self.commit(current);
        let previous = self.undo.pop()?;
        let undone = std::mem::replace(&mut self.committed, previous.clone());
        self.redo.push(undone);
        Some(previous)
    }

    /// The state the last undo went back from, if any.
    pub(super) fn redo(&mut self, current: &T) -> Option<T> {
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
mod tests {
    use super::*;

    fn history() -> History<u32> {
        let mut history = History::default();
        history.reset(0);
        history
    }

    #[test]
    fn undo_and_redo_step_through_changes() {
        let mut history = history();
        history.commit(&1);
        history.commit(&2);
        assert_eq!(history.undo(&2), Some(1));
        assert_eq!(history.undo(&1), Some(0));
        assert_eq!(history.undo(&0), None);
        assert_eq!(history.redo(&0), Some(1));
        assert_eq!(history.redo(&1), Some(2));
        assert_eq!(history.redo(&2), None);
    }

    #[test]
    fn unchanged_commits_add_nothing() {
        let mut history = history();
        history.commit(&0);
        assert_eq!(history.undo(&0), None);
    }

    #[test]
    fn a_change_in_progress_is_undone_too() {
        let mut history = history();
        // A drag moved things to 5 but hasn't been committed yet.
        assert_eq!(history.undo(&5), Some(0));
        assert_eq!(history.redo(&0), Some(5));
    }

    #[test]
    fn a_new_change_clears_redo() {
        let mut history = history();
        history.commit(&1);
        assert_eq!(history.undo(&1), Some(0));
        history.commit(&7);
        assert_eq!(history.redo(&7), None);
        assert_eq!(history.undo(&7), Some(0));
    }

    #[test]
    fn reset_forgets_everything() {
        let mut history = history();
        history.commit(&1);
        history.reset(9);
        assert_eq!(history.undo(&9), None);
    }

    #[test]
    fn old_steps_are_dropped_past_the_limit() {
        let mut history = history();
        for state in 1..=(MAX_STEPS as u32 + 10) {
            history.commit(&state);
        }
        let mut steps = 0;
        let mut current = MAX_STEPS as u32 + 10;
        while let Some(previous) = history.undo(&current) {
            current = previous;
            steps += 1;
        }
        assert_eq!(steps, MAX_STEPS);
        assert_eq!(current, 10);
    }
}
