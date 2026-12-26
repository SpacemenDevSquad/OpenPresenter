//! Before anything opens the library (ADR-0004): finishes moving it or
//! restoring a backup, and asks what to do if its folder isn't there.

use crate::messages::{self, Answer, Level, Message, three};
use crate::opening::restart;
use database::{LibraryChange, Place};
use std::path::Path;
use std::rc::Rc;

/// Told whether the library's folder is there now (false: quit).
type Done = Box<dyn FnOnce(bool)>;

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
    if place.missing_folder().is_some()
        && !in_event_loop(move |done| ask_until_found(Rc::new(place), done))
    {
        return None;
    }
    Some(ready)
}

/// Runs `ask` as the window's own dialogs run, though no window is open
/// yet: inside an event loop, here one that ends with the answer.
fn in_event_loop(ask: impl FnOnce(Done) + 'static) -> bool {
    let answer = Rc::new(std::cell::Cell::new(false));
    let given = answer.clone();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        ask(Box::new(move |found| {
            given.set(found);
            let _ = slint::quit_event_loop();
        }));
    });
    if let Err(error) = slint::run_event_loop_until_quit() {
        eprintln!("error: could not ask about the library: {error}");
        return false;
    }
    answer.get()
}

/// Asks until the library's folder is there. Nothing is made or deleted
/// before the user decides.
fn ask_until_found(place: Rc<Place>, done: Done) {
    let Some(folder) = place.missing_folder() else {
        return done(true);
    };
    let message = Message::new(
        Level::Warning,
        "The library isn't there",
        format!(
            "{}\n\nIf it is on another drive, connect it and try again.",
            folder.display()
        ),
    )
    .with_buttons(three("Try Again", "Choose Another…", "Quit"));
    messages::ask(message, move |answer| match answer {
        Answer::First => ask_until_found(place, done),
        Answer::Second => {
            let again = place.clone();
            choose_another(&place, move || ask_until_found(again, done));
        }
        Answer::Third => done(false),
    });
}

/// Offers another folder; `back` asks again, whatever was chosen.
fn choose_another(place: &Rc<Place>, back: impl FnOnce() + 'static) {
    let message = Message::new(
        Level::Warning,
        "Use another library folder?",
        "The default folder starts with an empty library if there is none in it.",
    )
    .with_buttons(three("Choose Folder…", "Use Default Folder", "Back"));
    let place = place.clone();
    messages::ask(message, move |answer| {
        let folder = match answer {
            Answer::First => dialogs::FileDialog::new()
                .set_title("Choose the library's folder")
                .pick_folder()
                .map(|picked| place.library_folder_in(&picked)),
            Answer::Second => Some(place.default_folder().to_path_buf()),
            Answer::Third => None,
        };
        if let Some(folder) = folder {
            let chosen = if folder == place.default_folder() {
                place.choose(&folder)
            } else {
                use_library(&place, &folder)
            };
            if let Err(error) = chosen {
                messages::tell(Level::Error, "Couldn't use this folder", &error.to_string());
            }
        }
        back();
    });
}

fn use_library(place: &Place, folder: &Path) -> Result<(), database::DbError> {
    if place.library_in(folder)? {
        return place.choose(folder);
    }
    messages::tell(
        Level::Error,
        "There is no library in this folder",
        "Choose the folder with openpresenter.db in it.",
    );
    Ok(())
}
