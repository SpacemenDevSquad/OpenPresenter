//! A message with one, two or three buttons, and which one was chosen.

/// How serious a message is. It decides the picture beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Something to know: the app's icon.
    Information,
    /// Something that may go wrong, or can't be undone: the caution
    /// triangle with the app's icon on it.
    Warning,
    /// Something went wrong: the same picture as a warning.
    Error,
}

/// The buttons under a message, in order. The first is the one Return
/// presses; the last is the one Escape presses, and closing the dialog
/// counts as choosing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Buttons {
    /// One button, "OK".
    Ok,
    /// Two buttons with these words.
    Two(String, String),
    /// Three buttons with these words.
    Three(String, String, String),
}

impl Buttons {
    /// The words on the buttons, first to last.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) fn labels(&self) -> Vec<&str> {
        match self {
            Buttons::Ok => vec!["OK"],
            Buttons::Two(first, second) => vec![first, second],
            Buttons::Three(first, second, third) => vec![first, second, third],
        }
    }
}

/// Which button was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The first button (the only one, for [`Buttons::Ok`]).
    First,
    /// The second button.
    Second,
    /// The third button.
    Third,
}

impl Answer {
    /// The answer for the button at `index` of `count` buttons. Anything
    /// else (the dialog was closed, or the system answered oddly) is the
    /// last button, which is the safe one.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) fn of_button(index: usize, count: usize) -> Answer {
        let chosen = if index < count {
            index
        } else {
            count.saturating_sub(1)
        };
        match chosen {
            0 => Answer::First,
            1 => Answer::Second,
            _ => Answer::Third,
        }
    }
}

/// A message to show: its level, a short title, the text under it and the
/// buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// How serious it is.
    pub level: Level,
    /// The title, in bold.
    pub title: String,
    /// The text under the title.
    pub text: String,
    /// The buttons.
    pub buttons: Buttons,
}

impl Message {
    /// A message with just an "OK" button.
    pub fn new(level: Level, title: impl Into<String>, text: impl Into<String>) -> Message {
        Message {
            level,
            title: title.into(),
            text: text.into(),
            buttons: Buttons::Ok,
        }
    }

    /// The same message with other buttons.
    pub fn with_buttons(mut self, buttons: Buttons) -> Message {
        self.buttons = buttons;
        self
    }

    /// Shows the message and waits for a button.
    #[cfg(target_os = "macos")]
    pub fn show(&self) -> Answer {
        crate::macos::alert::show(self)
    }

    /// Shows the message and waits for a button.
    #[cfg(target_os = "windows")]
    pub fn show(&self) -> Answer {
        crate::win32::message::show(self)
    }
}

#[cfg(test)]
#[path = "../tests/unit/message.rs"]
mod tests;
