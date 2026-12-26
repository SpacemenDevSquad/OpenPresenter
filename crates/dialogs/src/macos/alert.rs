//! A message as an AppKit alert.
//!
//! An informational alert shows the app's icon. A warning or an error uses
//! the critical style: macOS draws its caution triangle with the app's
//! icon on the corner.

// The AppKit calls are `unsafe` in objc2; each block says why it is sound.
#![allow(unsafe_code)]

use crate::{Answer, Level, Message};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertStyle};
use objc2_foundation::{MainThreadMarker, NSString};

/// Shows `message` and waits for a button. Off the main thread nothing is
/// shown and the answer is the last button, the safe one.
pub(crate) fn show(message: &Message) -> Answer {
    let labels = message.buttons.labels();
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!(title = %message.title, "a message can only be shown on the main thread");
        return Answer::of_button(usize::MAX, labels.len());
    };
    let style = match message.level {
        Level::Information => NSAlertStyle::Informational,
        Level::Warning | Level::Error => NSAlertStyle::Critical,
    };
    // SAFETY: on the main thread (checked above). The alert is created,
    // filled in and run there, and the strings live until the alert has
    // copied them. `runModal` returns after the alert is closed.
    let response = unsafe {
        let alert = NSAlert::new(main_thread);
        alert.setAlertStyle(style);
        alert.setMessageText(&NSString::from_str(&message.title));
        alert.setInformativeText(&NSString::from_str(&message.text));
        let mut last = None;
        for label in &labels {
            last = Some(alert.addButtonWithTitle(&NSString::from_str(label)));
        }
        // AppKit gives Return to the first button, but Escape only to a
        // button named "Cancel". Our last button is always the way out.
        if labels.len() > 1
            && let Some(last) = last
        {
            last.setKeyEquivalent(&NSString::from_str("\u{1b}"));
        }
        alert.runModal()
    };
    let index = usize::try_from(response - NSAlertFirstButtonReturn).unwrap_or(usize::MAX);
    Answer::of_button(index, labels.len())
}
