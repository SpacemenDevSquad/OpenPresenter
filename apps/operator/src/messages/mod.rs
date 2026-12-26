//! Messages: the title, text and buttons that tell or ask something.
//!
//! On macOS and Windows they are the dialogs crate's (AppKit's alert, or
//! its own window in the app's look on Windows), which wait for an answer:
//! what comes next runs before `ask` returns. Linux has no system message
//! box, so there the operator draws its own (`ui/dialogs/message.slint`),
//! and what comes next runs when a button is clicked. Code after `ask`
//! must therefore not depend on the answer: it goes in `then`.

#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "windows")]
pub(crate) mod look;

use crate::controller::Controller;
pub(crate) use dialogs::{Answer, Buttons, Level, Message};

/// Shows a message with only "OK". Nothing waits for it.
pub(crate) fn tell(level: Level, title: &str, text: &str) {
    ask(Message::new(level, title, text), |_| {});
}

/// Shows `message`; `then` gets the button chosen.
pub(crate) fn ask(message: Message, then: impl FnOnce(Answer) + 'static) {
    #[cfg(target_os = "linux")]
    linux::show(message, Box::new(then));
    #[cfg(not(target_os = "linux"))]
    then(message.show());
}

impl Controller {
    /// Shows `message`; `then` gets the controller and the button chosen.
    pub(crate) fn ask(
        &mut self,
        message: Message,
        then: impl FnOnce(&mut Controller, Answer) + 'static,
    ) {
        #[cfg(target_os = "linux")]
        linux::show(
            message,
            Box::new(move |answer| crate::controller::with_controller(|c| then(c, answer))),
        );
        #[cfg(not(target_os = "linux"))]
        {
            let answer = message.show();
            then(self, answer);
        }
    }
}

/// Two buttons: one that does it, and Cancel (or another way out).
pub(crate) fn two(first: &str, second: &str) -> Buttons {
    Buttons::Two(first.into(), second.into())
}

/// Three buttons; the last is the way out.
pub(crate) fn three(first: &str, second: &str, third: &str) -> Buttons {
    Buttons::Three(first.into(), second.into(), third.into())
}
