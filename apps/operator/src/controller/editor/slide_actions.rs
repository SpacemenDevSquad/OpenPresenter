//! The Slides tab's SLIDE ACTIONS (ADR-0005): the triggers a slide runs
//! when it goes live, added from the library's macros, props and timers.

use crate::controller::Controller;
use crate::ui::{SlideActions, TriggerRow};
use database::{Keyed, KeyedEntry};
use model::{SlideAction, TimerAction};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

/// The kinds in the Add Trigger menu's order.
const KINDS: [Keyed; 3] = [Keyed::Macro, Keyed::Prop, Keyed::Timer];

impl Controller {
    /// The Add Trigger menu opened: lists the library's macros, props and
    /// timers as they are now.
    pub fn editor_list_triggers(&mut self) {
        let Some(database) = self.database() else {
            return;
        };
        let lists = KINDS.map(|kind| {
            database.keyed(kind).unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't list what a trigger can run");
                Vec::new()
            })
        });
        if let Some(ui) = self.ui.upgrade() {
            let names = |list: &[KeyedEntry]| -> ModelRc<SharedString> {
                ModelRc::new(VecModel::from(
                    list.iter()
                        .map(|entry| SharedString::from(entry.name.as_str()))
                        .collect::<Vec<_>>(),
                ))
            };
            let triggers = ui.global::<SlideActions>();
            triggers.set_macros(names(&lists[0]));
            triggers.set_props(names(&lists[1]));
            triggers.set_timers(names(&lists[2]));
        }
        self.editor.trigger_choices = lists;
    }

    /// Entry `index` of kind `kind` (0 macros, 1 props, 2 timers) of the
    /// Add Trigger menu was chosen: the slide gets it as its last trigger.
    /// A prop is shown and a timer started until another choice is made.
    pub fn editor_add_trigger(&mut self, kind: usize, index: usize) {
        let Some(entry) = self
            .editor
            .trigger_choices
            .get(kind)
            .and_then(|list| list.get(index))
            .cloned()
        else {
            return;
        };
        let action = new_trigger(KINDS[kind], entry);
        self.change_slide_actions(|actions| actions.push(action));
    }

    /// Trigger `row`'s menu chose `choice`: Show or Hide for a prop; Start,
    /// Stop or Reset for a timer.
    pub fn editor_set_trigger_does(&mut self, row: usize, choice: usize) {
        self.change_slide_actions(|actions| {
            if let Some(action) = actions.get_mut(row) {
                choose_does(action, choice);
            }
        });
    }

    /// Trigger `row` was removed.
    pub fn editor_remove_trigger(&mut self, row: usize) {
        self.change_slide_actions(|actions| {
            if row < actions.len() {
                actions.remove(row);
            }
        });
    }

    /// Changes the edited slide's triggers with `change`; saved (and so
    /// undoable) only if they changed.
    fn change_slide_actions(&mut self, change: impl FnOnce(&mut Vec<SlideAction>)) {
        // A prop or theme's slide isn't a deck's: it never goes live.
        if self.editor.overlays_mode {
            return;
        }
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let before = slide.actions.clone();
        change(&mut slide.actions);
        let has_actions = !slide.actions.is_empty();
        if slide.actions != before {
            self.save_edits();
            // The slide lists mark slides that have actions.
            if let Some(index) = self.editor.slide
                && let Some((model, row)) = self.locate(index)
                && let Some(mut data) = model.row_data(row)
            {
                data.has_actions = has_actions;
                model.set_row_data(row, data);
            }
        }
        self.show_editor_slide_actions();
    }

    /// Shows the edited slide's triggers, each by its name in this library
    /// now, or by the name it had, marked missing, when this library has
    /// none with its key.
    pub(crate) fn show_editor_slide_actions(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let actions = (!self.editor.overlays_mode)
            .then(|| self.editor_slide().map(|slide| slide.actions.clone()))
            .flatten()
            .unwrap_or_default();
        let lists = if actions.is_empty() {
            Default::default()
        } else {
            self.database()
                .map(|database| KINDS.map(|kind| database.keyed(kind).unwrap_or_default()))
                .unwrap_or_default()
        };
        let rows: Vec<TriggerRow> = actions
            .iter()
            .map(|action| trigger_row(action, &lists))
            .collect();
        ui.global::<SlideActions>()
            .set_rows(ModelRc::new(VecModel::from(rows)));
    }
}

/// A trigger for `entry`, a macro, prop or timer (`kind`). A prop is
/// shown and a timer started until another choice is made.
pub(crate) fn new_trigger(kind: Keyed, entry: KeyedEntry) -> SlideAction {
    let (key, name) = (entry.key, entry.name);
    match kind {
        Keyed::Macro => SlideAction::Macro { key, name },
        Keyed::Prop => SlideAction::Prop {
            key,
            name,
            show: true,
        },
        Keyed::Timer => SlideAction::Timer {
            key,
            name,
            does: TimerAction::Start,
        },
    }
}

/// Makes `action` do its menu's `choice`: Show or Hide for a prop; Start,
/// Stop or Reset for a timer. A macro only runs.
pub(crate) fn choose_does(action: &mut SlideAction, choice: usize) {
    match action {
        SlideAction::Prop { show, .. } => *show = choice == 0,
        SlideAction::Timer { does, .. } => {
            if let Some(chosen) = TimerAction::ALL.get(choice) {
                *does = *chosen;
            }
        }
        SlideAction::Macro { .. } => {}
    }
}

/// How `action` is shown: by the name its key has in `lists` (this
/// library's macros, props and timers), or by the name it had, missing.
pub(crate) fn trigger_row(action: &SlideAction, lists: &[Vec<KeyedEntry>; 3]) -> TriggerRow {
    let (kind, does) = match action {
        SlideAction::Macro { .. } => (0, 0),
        SlideAction::Prop { show, .. } => (1, i32::from(!show)),
        SlideAction::Timer { does, .. } => (
            2,
            TimerAction::ALL
                .iter()
                .position(|each| each == does)
                .unwrap_or_default() as i32,
        ),
    };
    let found = lists[kind as usize]
        .iter()
        .find(|entry| entry.key == action.key());
    TriggerRow {
        kind,
        name: found.map_or(action.name(), |entry| &entry.name).into(),
        missing: found.is_none(),
        does,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/slide_actions.rs"]
mod tests;
