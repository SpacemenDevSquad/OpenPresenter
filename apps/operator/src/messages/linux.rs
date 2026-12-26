//! Linux: messages drawn by the operator, one at a time, in the order they
//! were asked. Over the operator window once it is open (dimming it, like
//! its other dialogs), and before that in a small window of their own.

use super::{Answer, Level, Message};
use crate::ui::{AppWindow, MessageDialog, MessageWindow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::VecDeque;

/// What happens with the answer.
pub(super) type Then = Box<dyn FnOnce(Answer)>;

/// The message being shown.
struct Showing {
    buttons: usize,
    then: Then,
    /// Its own window, when the operator window wasn't open.
    window: Option<MessageWindow>,
}

thread_local! {
    static UI: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
    static WAITING: RefCell<VecDeque<(Message, Then)>> = const { RefCell::new(VecDeque::new()) };
    static SHOWING: RefCell<Option<Showing>> = const { RefCell::new(None) };
}

/// From now on messages show over `ui`.
pub(crate) fn watch(ui: &AppWindow) {
    UI.set(Some(ui.as_weak()));
    ui.global::<MessageDialog>().on_answer(answered);
}

/// Shows `message` once the ones before it are answered.
pub(super) fn show(message: Message, then: Then) {
    WAITING.with_borrow_mut(|waiting| waiting.push_back((message, then)));
    show_next();
}

fn show_next() {
    if SHOWING.with_borrow(Option::is_some) {
        return;
    }
    let Some((message, then)) = WAITING.with_borrow_mut(VecDeque::pop_front) else {
        return;
    };
    let labels: Vec<SharedString> = message
        .buttons
        .labels()
        .into_iter()
        .map(SharedString::from)
        .collect();
    let buttons = labels.len();
    let labels = ModelRc::new(VecModel::from(labels));
    let warning = message.level != Level::Information;
    let ui = UI.with_borrow(|ui| ui.as_ref().and_then(slint::Weak::upgrade));
    let window = if let Some(ui) = ui {
        let dialog = ui.global::<MessageDialog>();
        dialog.set_warning(warning);
        dialog.set_title(message.title.as_str().into());
        dialog.set_text(message.text.as_str().into());
        dialog.set_buttons(labels);
        dialog.set_open(true);
        None
    } else {
        match own_window(&message, warning, labels) {
            Ok(window) => Some(window),
            Err(error) => {
                tracing::warn!(%error, title = %message.title, "couldn't show a message");
                then(Answer::of_button(usize::MAX, buttons));
                return show_next();
            }
        }
    };
    SHOWING.set(Some(Showing {
        buttons,
        then,
        window,
    }));
}

/// A window for `message`, shown.
fn own_window(
    message: &Message,
    warning: bool,
    labels: ModelRc<SharedString>,
) -> Result<MessageWindow, slint::PlatformError> {
    let window = MessageWindow::new()?;
    window.set_warning(warning);
    window.set_heading(message.title.as_str().into());
    window.set_text(message.text.as_str().into());
    window.set_buttons(labels);
    window.on_answer(answered);
    // Closing the window chooses the last button, the way out.
    window.window().on_close_requested(|| {
        answered(i32::MAX);
        slint::CloseRequestResponse::HideWindow
    });
    window.show()?;
    Ok(window)
}

/// The button at `index` was chosen (`i32::MAX`: the message was closed).
fn answered(index: i32) {
    let Some(showing) = SHOWING.take() else {
        return;
    };
    match showing.window {
        Some(window) => {
            let _ = window.hide();
            // Not dropped inside its own callback: a moment later.
            slint::Timer::single_shot(std::time::Duration::ZERO, move || drop(window));
        }
        None => {
            if let Some(ui) = UI.with_borrow(|ui| ui.as_ref().and_then(slint::Weak::upgrade)) {
                ui.global::<MessageDialog>().set_open(false);
            }
        }
    }
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    (showing.then)(Answer::of_button(index, showing.buttons));
    show_next();
}

#[cfg(test)]
#[path = "../../tests/unit/messages/linux.rs"]
mod tests;
