//! Before anything opens the library (ADR-0004): finishes moving it or
//! restoring a backup, and asks what to do if its folder isn't there.

use crate::opening::restart;
use database::{LibraryChange, Place};
use std::path::Path;

const TRY_AGAIN: &str = "Try Again";
const CHOOSE_ANOTHER: &str = "Choose Another…";
const QUIT: &str = "Quit";
const CHOOSE_FOLDER: &str = "Choose Folder…";
const USE_DEFAULT: &str = "Use Default Folder";
const BACK: &str = "Back";

/// The library can be opened.
pub(crate) struct Ready {
    /// What was finished first, or why it couldn't be.
    change: Option<Result<LibraryChange, String>>,
}

impl Ready {
    /// Notes the change in the log, once there is one. Returns what to tell
    /// the user if it failed.
    pub(crate) fn log(self) -> Option<String> {
        match self.change? {
            Ok(change) => {
                tracing::info!(?change, "the library was changed");
                None
            }
            Err(problem) => Some(problem),
        }
    }
}

/// Gets the library ready to be opened. `None`: the user chose to quit.
pub(crate) fn get_ready() -> Option<Ready> {
    let mut ready = Ready { change: None };
    let Ok(place) = Place::here() else {
        return Some(ready); // Said when the library is opened.
    };
    if place.is_changing() {
        // The output engine has the library open too.
        ready.change = if restart::wait_for_output() {
            place
                .finish_change()
                .map(|result| result.map_err(|error| error.to_string()))
        } else {
            place.cancel_waiting_change();
            Some(Err("The output is still running.".into()))
        };
    }
    if place.missing_folder().is_some() && !in_event_loop(move || ask_until_found(&place)) {
        return None;
    }
    Some(ready)
}

/// Runs `ask` as the window's own dialogs run, though no window is open
/// yet: inside an event loop, here one that ends with the answer.
fn in_event_loop(ask: impl FnOnce() -> bool + 'static) -> bool {
    let answer = std::rc::Rc::new(std::cell::Cell::new(false));
    let given = answer.clone();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        given.set(ask());
        let _ = slint::quit_event_loop();
    });
    if let Err(error) = slint::run_event_loop_until_quit() {
        eprintln!("error: could not ask about the library: {error}");
        return false;
    }
    answer.get()
}

/// Asks until the library's folder is there. Nothing is made or deleted
/// before the user decides. False: quit.
fn ask_until_found(place: &Place) -> bool {
    while let Some(folder) = place.missing_folder() {
        let choice = ask(
            "The library isn't there",
            &format!(
                "{}\n\nIf it is on another drive, connect it and try again.",
                folder.display()
            ),
            [TRY_AGAIN, CHOOSE_ANOTHER, QUIT],
        );
        match choice.as_deref() {
            Some(TRY_AGAIN) => {}
            Some(CHOOSE_ANOTHER) => choose_another(place),
            _ => return false,
        }
    }
    true
}

fn choose_another(place: &Place) {
    let choice = ask(
        "Use another library folder?",
        "The default folder starts with an empty library if there is none in it.",
        [CHOOSE_FOLDER, USE_DEFAULT, BACK],
    );
    let folder = match choice.as_deref() {
        Some(CHOOSE_FOLDER) => {
            let Some(picked) = dialogs::FileDialog::new()
                .set_title("Choose the library's folder")
                .pick_folder()
            else {
                return;
            };
            place.library_folder_in(&picked)
        }
        Some(USE_DEFAULT) => place.default_folder().to_path_buf(),
        _ => return,
    };
    let chosen = if folder == place.default_folder() {
        place.choose(&folder)
    } else {
        use_library(place, &folder)
    };
    if let Err(error) = chosen {
        tell("Couldn't use this folder", &error.to_string());
    }
}

fn use_library(place: &Place, folder: &Path) -> Result<(), database::DbError> {
    if place.library_in(folder)? {
        return place.choose(folder);
    }
    tell(
        "There is no library in this folder",
        "Choose the folder with openpresenter.db in it.",
    );
    Ok(())
}

/// A question with three answers; the one chosen, if any.
fn ask(title: &str, text: &str, answers: [&str; 3]) -> Option<String> {
    let [first, second, third] = answers.map(String::from);
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(first, second, third))
        .show();
    match answer {
        rfd::MessageDialogResult::Custom(choice) => Some(choice),
        _ => None,
    }
}

fn tell(title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
