//! Saving designs, with Undo and Redo.

use crate::controller::Controller;
use crate::controller::overlays::designs::list::noun;
use database::DesignKind;
use model::Design;
use slint::Model;

impl Controller {
    /// Saves the edited design to the database (and records it for undo),
    /// and redraws its thumbnail.
    pub(crate) fn save_design(&mut self) {
        if let Some(design) = self.current_design().cloned() {
            self.designs.history.commit(&design);
        }
        self.write_design();
    }

    /// ⌘Z in the Overlays tab.
    pub(crate) fn undo_design(&mut self) {
        let Some(design) = self.current_design().cloned() else {
            return;
        };
        if let Some(previous) = self.designs.history.undo(&design) {
            self.restore_design(previous);
        }
    }

    /// ⌘⇧Z in the Overlays tab.
    pub(crate) fn redo_design(&mut self) {
        let Some(design) = self.current_design().cloned() else {
            return;
        };
        if let Some(next) = self.designs.history.redo(&design) {
            self.restore_design(next);
        }
    }

    fn restore_design(&mut self, design: Design) {
        if let Some(current) = self.current_design_mut() {
            *current = design;
        }
        self.write_design();
        self.editor_design_changed();
        self.show_current_design();
    }

    fn write_design(&mut self) {
        let Some(kind) = self.design_kind() else {
            return;
        };
        let Some(&index) = self.designs.current.get(&kind) else {
            return;
        };
        let Some((id, design)) = self.design_list().get(index).cloned() else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.save_design(kind, id, &design)
        {
            crate::controller::window::show_error(
                &format!("Couldn't save the {}", noun(kind)),
                &error.to_string(),
            );
        }
        if let Some(mut data) = self.designs.model.row_data(index) {
            data.name = design.name.clone().into();
            self.designs.model.set_row_data(index, data);
        }
        self.request_design_thumbnail(index, &design);
        self.props_changed_for_remotes();
        // Displays using this screen show the change (ADR-0010).
        if kind == DesignKind::Screen {
            self.send_screens();
        }
    }
}
