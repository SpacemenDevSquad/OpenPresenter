//! Sharing macros with other libraries as `.opm` files (ADR-0014).

use crate::controller::Controller;
use crate::controller::library::files::file_name_safe;
use crate::controller::window::show_error;
use crate::ui;
use slint::ComponentHandle;
use std::path::PathBuf;

/// The Macros tab's number in the window's top bar.
const MACROS_TAB: i32 = 4;

impl Controller {
    /// Right-click → Export Macro…: saves the macro as a `.opm` file, named
    /// after it.
    pub fn macros_export(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index) else {
            return;
        };
        let Some(shared) = self.read_macro(entry.id) else {
            return;
        };
        let extension = presentation_file::MACRO_EXTENSION;
        let Some(mut path) = dialogs::FileDialog::new()
            .set_title("Export macro")
            .add_filter("OpenPresenter macro", &[extension])
            .set_file_name(format!(
                "{}.{extension}",
                file_name_safe(&shared.name, "Macro")
            ))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none_or(|found| found != extension) {
            path.set_extension(extension);
        }
        match presentation_file::save_macro(&path, &shared) {
            Ok(()) => tracing::info!(file = %path.display(), "exported a macro"),
            Err(error) => show_error("Couldn't export the macro", &error.to_string()),
        }
    }

    /// File → Import Macro…: adds `.opm` files to the macro list.
    pub fn file_import_macro(&mut self) {
        let Some(paths) = dialogs::FileDialog::new()
            .set_title("Import macros")
            .add_filter("OpenPresenter macro", &[presentation_file::MACRO_EXTENSION])
            .pick_files()
        else {
            return;
        };
        self.import_macro_files(paths);
    }

    /// Adds `.opm` files to the end of the macro list, with their choices of
    /// prop, screen and macro cleared ([`model::Macro::imported`]), and
    /// shows the Macros tab with the last one open. A name already taken
    /// gets a number.
    pub(crate) fn import_macro_files(&mut self, paths: Vec<PathBuf>) {
        let mut added_any = false;
        for path in paths {
            match presentation_file::load_macro(&path) {
                Ok(shared) => {
                    let mut arrived = shared.imported();
                    arrived.name = self.free_macro_name(&arrived.name);
                    tracing::info!(file = %path.display(), name = %arrived.name, "imported a macro");
                    self.add_macro(arrived);
                    added_any = true;
                }
                Err(error) => show_error(
                    "Couldn't import the macro",
                    &format!("{}: {error}", path.display()),
                ),
            }
        }
        if added_any && let Some(ui) = self.ui.upgrade() {
            // Opening the tab mustn't open the first macro in place of the
            // imported one.
            self.macros.opened = true;
            ui.global::<ui::Navigation>().set_current_tab(MACROS_TAB);
        }
    }
}
