//! Settings → Library: moving the library to another folder, and everything
//! else that makes OpenPresenter close, change the library and open again
//! (ADR-0004).
//!
//! The slow part runs on a thread of its own, behind a pop-up with a
//! progress bar; the output keeps showing. Then OpenPresenter quits as
//! usual, and the next start finishes it (`opening/library.rs`).

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use database::{DbError, LibraryChange, Place};
use slint::ComponentHandle;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Work behind the progress pop-up, which nothing else can happen during.
#[derive(Default)]
pub(crate) struct LibraryWork {
    /// Set to stop the work that is running.
    pub(crate) running: Option<Arc<AtomicBool>>,
    /// OpenPresenter opens again after quitting.
    pub(crate) restart: bool,
}

impl Controller {
    /// Settings → Library → Choose Folder…: the library moves there.
    pub fn choose_library_folder(&mut self) {
        let place = match Place::here() {
            Ok(place) => place,
            Err(error) => return show_error("Couldn't move the library", &error.to_string()),
        };
        let Some(picked) = rfd::FileDialog::new()
            .set_title("Choose the library's folder")
            .set_directory(place.folder())
            .pick_folder()
        else {
            return;
        };
        let folder = place.library_folder_in(&picked);
        self.move_library(&place, folder);
    }

    /// Settings → Library → Reset to Default.
    pub fn reset_library_folder(&mut self) {
        match Place::here() {
            Ok(place) => self.move_library(&place, place.default_folder().to_path_buf()),
            Err(error) => show_error("Couldn't move the library", &error.to_string()),
        }
    }

    fn move_library(&mut self, place: &Place, folder: PathBuf) {
        if folder == place.folder() {
            return;
        }
        let change = match place.library_in(&folder) {
            Ok(true) => ask_about_other(&folder),
            Ok(false) => ask_to_move(&folder),
            Err(error) => {
                show_error("Couldn't use this folder", &error.to_string());
                None
            }
        };
        if let Some(change) = change {
            self.change_library(change, "Moving the library");
        }
    }

    /// Prepares `change` in the background, then quits to finish it.
    pub(crate) fn change_library(&mut self, change: LibraryChange, title: &str) {
        let Some(stopped) = self.start_library_work(title, "Cancel") else {
            return;
        };
        let spawned = std::thread::Builder::new()
            .name("library-change".into())
            .spawn(move || {
                let mut progress = report_progress(stopped);
                let result = Place::here().and_then(|place| place.prepare(&change, &mut progress));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|c| c.library_prepared(change, result));
                });
            });
        if let Err(error) = spawned {
            self.end_library_work();
            show_error("Couldn't change the library", &error.to_string());
        }
    }

    fn library_prepared(&mut self, change: LibraryChange, result: Result<(), DbError>) {
        self.end_library_work();
        let written = result.and_then(|()| Place::here()?.start_change(&change));
        match written {
            Ok(()) => {}
            Err(DbError::Canceled) => return,
            Err(error) => return show_error("Couldn't change the library", &error.to_string()),
        }
        self.library_work.restart = true;
        if self.quit_now() {
            let _ = slint::quit_event_loop();
            return;
        }
        // Kept working after all.
        self.library_work.restart = false;
        if let Ok(place) = Place::here() {
            place.cancel_change(&change);
        }
    }

    /// Opens the progress pop-up. `None` if something runs behind it
    /// already; else what tells the work to stop.
    pub(crate) fn start_library_work(
        &mut self,
        title: &str,
        button: &str,
    ) -> Option<Arc<AtomicBool>> {
        if self.library_work.running.is_some() {
            return None;
        }
        let stopped = Arc::new(AtomicBool::new(false));
        self.library_work.running = Some(stopped.clone());
        if let Some(ui) = self.ui.upgrade() {
            let dialog = ui.global::<ui::ProgressDialog>();
            dialog.set_title(title.into());
            dialog.set_button(button.into());
            dialog.set_progress(0.0);
            dialog.set_stopping(false);
            dialog.set_open(true);
        }
        Some(stopped)
    }

    /// Closes the progress pop-up.
    pub(crate) fn end_library_work(&mut self) {
        self.library_work.running = None;
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::ProgressDialog>().set_open(false);
        }
    }

    /// The pop-up's button: the work stops after the file it is copying.
    pub fn stop_library_work(&mut self) {
        if let Some(stopped) = &self.library_work.running {
            stopped.store(true, Ordering::Relaxed);
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::ProgressDialog>().set_stopping(true);
        }
    }

    /// The window has closed: installs a waiting update. True if
    /// OpenPresenter should start itself again (the update doesn't).
    pub fn end(&mut self) -> bool {
        let restart = self.library_work.restart;
        // The installer opens it again, once the new version is in place.
        self.update_state.restart |= restart;
        !self.install_waiting_update() && restart
    }
}

/// Moves the pop-up's bar, and stops the work once `stopped` is set.
pub(crate) fn report_progress(stopped: Arc<AtomicBool>) -> impl FnMut(f32) -> ControlFlow<()> {
    let mut shown = -1;
    move |progress| {
        // Only whole percents reach the window.
        let percent = (progress * 100.0) as i32;
        if percent != shown {
            shown = percent;
            let _ = slint::invoke_from_event_loop(move || {
                crate::controller::with_controller(|controller| {
                    if let Some(ui) = controller.ui.upgrade() {
                        ui.global::<ui::ProgressDialog>()
                            .set_progress(percent as f32 / 100.0);
                    }
                });
            });
        }
        if stopped.load(Ordering::Relaxed) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

const MOVE: &str = "Move and Reopen";
const USE: &str = "Use That Library";
const REPLACE: &str = "Replace It";

fn ask_to_move(folder: &Path) -> Option<LibraryChange> {
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title("Move the library?")
        .set_description(format!(
            "It moves to {}. OpenPresenter closes and reopens, and the displays go dark meanwhile.",
            folder.display()
        ))
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            MOVE.into(),
            "Cancel".into(),
        ))
        .show();
    matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == MOVE)
        .then(|| LibraryChange::Move(folder.to_path_buf()))
}

fn ask_about_other(folder: &Path) -> Option<LibraryChange> {
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("There is already a library in this folder")
        .set_description(
            "Use it, and leave the present library where it is? Or replace it with the present \
             one? A replaced library is kept in a folder beside it.\n\nOpenPresenter closes and \
             reopens, and the displays go dark meanwhile.",
        )
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            USE.into(),
            REPLACE.into(),
            "Cancel".into(),
        ))
        .show();
    match answer {
        rfd::MessageDialogResult::Custom(choice) if choice == USE => {
            Some(LibraryChange::Use(folder.to_path_buf()))
        }
        rfd::MessageDialogResult::Custom(choice) if choice == REPLACE => {
            Some(LibraryChange::Move(folder.to_path_buf()))
        }
        _ => None,
    }
}
