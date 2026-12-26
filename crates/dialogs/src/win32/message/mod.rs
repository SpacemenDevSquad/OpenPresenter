//! A message on Windows: a window of our own in the app's colors, since
//! Windows' own message boxes can show neither the app's look nor its
//! icon beside a warning.
//!
//! The title, text and buttons are real Windows controls that we draw
//! ourselves, so screen readers read them and the keyboard works as in
//! any dialog: Tab moves between buttons, Return presses the one with the
//! keyboard, Escape the last. It waits for an answer the way Windows' own
//! message box does, keeping the app's window from being used meanwhile.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

mod drawing;
mod fonts;
mod layout;
mod procedure;
mod window;

use crate::win32::look;
use crate::{Answer, Buttons, Message};
use drawing::Graphics;
use layout::Layout;
use windows::Win32::Graphics::Gdi::{HDC, WindowFromDC};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDNO, IDOK, IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_OKCANCEL,
    MB_YESNOCANCEL, MESSAGEBOX_STYLE, MessageBoxW,
};
use windows::core::HSTRING;

/// Shows `message` and waits for a button. If our window can't be made,
/// Windows' own message box is shown instead, with its own button words.
pub(crate) fn show(message: &Message) -> Answer {
    let labels = message.buttons.labels();
    match ask(message, &labels) {
        Ok(index) => Answer::of_button(index, labels.len()),
        Err(error) => {
            tracing::warn!(%error, "the message window couldn't be made; using Windows' own");
            fallback(message)
        }
    }
}

/// Measures, lays out and shows the message; returns the button chosen.
fn ask(message: &Message, labels: &[&str]) -> windows::core::Result<usize> {
    let graphics = Graphics::new(look::current())?;
    let text_width = Layout::text_width();
    let fonts = &graphics.fonts;
    let (_, title_height) = fonts.measure(&message.title, &fonts.title, text_width)?;
    let (_, text_height) = fonts.measure(&message.text, &fonts.body, text_width)?;
    let mut label_widths = Vec::with_capacity(labels.len());
    for (index, label) in labels.iter().enumerate() {
        let format = if index == 0 {
            &fonts.main_button
        } else {
            &fonts.button
        };
        label_widths.push(fonts.measure(label, format, f32::MAX)?.0);
    }
    let layout = Layout::new(title_height, text_height, &label_widths);
    window::run(window::Setup {
        graphics,
        layout,
        level: message.level,
        title: message.title.clone(),
        text: message.text.clone(),
        labels: labels.iter().map(|label| label.to_string()).collect(),
    })
}

/// Windows' own message box, closest to `message`.
fn fallback(message: &Message) -> Answer {
    let icon = match message.level {
        crate::Level::Information => MB_ICONINFORMATION,
        crate::Level::Warning | crate::Level::Error => MB_ICONWARNING,
    };
    let buttons: MESSAGEBOX_STYLE = match message.buttons {
        Buttons::Ok => MB_OK,
        Buttons::Two(..) => MB_OKCANCEL,
        Buttons::Three(..) => MB_YESNOCANCEL,
    };
    // SAFETY: both strings live through the call; no owner window is
    // given, so none needs to be valid.
    let result = unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message.text.as_str()),
            &HSTRING::from(message.title.as_str()),
            icon | buttons,
        )
    };
    match result {
        IDOK | IDYES => Answer::First,
        IDNO => Answer::Second,
        IDCANCEL if matches!(message.buttons, Buttons::Two(..)) => Answer::Second,
        _ => Answer::of_button(usize::MAX, message.buttons.labels().len()),
    }
}

/// The scale of the window a drawing context belongs to, in dots per inch.
pub(super) fn dpi_of_context(context: HDC) -> f32 {
    // SAFETY: both calls only read; an unknown context gives no window,
    // and an unknown window a scale of 0.
    let dpi = unsafe { GetDpiForWindow(WindowFromDC(context)) };
    if dpi == 0 { 96.0 } else { dpi as f32 }
}
