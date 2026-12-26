use crate::controller::history::{History, MAX_STEPS};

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

#[test]
fn someone_elses_change_stays_through_undo_and_redo() {
    // Our changes add 1 each; theirs adds 100 to every state kept.
    let mut history = history();
    history.commit(&1);
    history.commit(&2);
    assert_eq!(history.undo(&2), Some(1));
    history.change_every_state(|state| *state += 100);
    assert_eq!(history.undo(&101), Some(100));
    assert_eq!(history.redo(&100), Some(101));
    assert_eq!(history.redo(&101), Some(102));
}
