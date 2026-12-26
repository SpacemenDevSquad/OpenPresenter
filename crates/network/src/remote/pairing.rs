//! Who may pair, sign in and stay: decided from the settings and the
//! paired devices, without the network.

use super::RemoteState;
use super::messages::{Refusal, Reply};

/// Longest device name kept, in characters.
pub(crate) const LONGEST_NAME: usize = 20;

/// What a device not yet signed in is told it may do.
pub(crate) fn options(state: &RemoteState) -> Reply {
    let settings = &state.settings;
    Reply::Options {
        controller: settings.allow_controller,
        new_devices: settings.allow_controller && settings.allow_new_devices,
        password: settings.require_password,
    }
}

/// Whether a new device may start pairing, before its password is asked.
pub(crate) fn may_start_pairing(state: &RemoteState) -> Result<(), Refusal> {
    let settings = &state.settings;
    if !settings.allow_controller {
        Err(Refusal::ControllerOff)
    } else if !settings.allow_new_devices {
        Err(Refusal::NewDevicesOff)
    } else if settings.require_password && settings.password.is_empty() {
        Err(Refusal::NoPassword)
    } else {
        Ok(())
    }
}

/// Whether a new device that gave `password` may pair.
pub(crate) fn may_pair(state: &RemoteState, password: &str) -> Result<(), Refusal> {
    may_start_pairing(state)?;
    let settings = &state.settings;
    if settings.require_password && !same_text(&settings.password, password) {
        Err(Refusal::WrongPassword)
    } else {
        Ok(())
    }
}

/// Whether the device with `secret` may sign in, or stay signed in.
pub(crate) fn may_stay(state: &RemoteState, secret: &str) -> Result<(), Refusal> {
    if !state.settings.allow_controller {
        Err(Refusal::ControllerOff)
    } else if !state.devices.contains_key(secret) {
        Err(Refusal::UnknownDevice)
    } else {
        Ok(())
    }
}

/// A new device's secret: 32 random bytes, as hex.
pub(crate) fn new_secret() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(super::secure::to_hex(&bytes))
}

/// The name a device gave, or one typed in OpenPresenter: plain text of at
/// most 20 characters, without control or invisible characters or extra
/// spaces. A device that gave none is called "Remote". The web remote
/// cleans names the same way (`ts/remote/device_name.ts`).
///
/// Names are only ever shown as text, never read as markup, so nothing in
/// one can run; this keeps them honest to look at.
pub fn clean_name(name: &str) -> String {
    let visible: String = name
        .chars()
        .filter(|character| !character.is_control() && !is_hidden(*character))
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let cleaned: String = words.join(" ").chars().take(LONGEST_NAME).collect();
    let cleaned = cleaned.trim_end();
    if cleaned.is_empty() {
        "Remote".to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// Characters that show nothing, or turn the text around it backward, so
/// a name could pass for another: soft hyphens, zero-width spaces, marks
/// that set the direction of text, and fillers. The joiners emoji and some
/// languages need (U+200C, U+200D) are kept.
fn is_hidden(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'
            | '\u{1160}'
            | '\u{17B4}'
            | '\u{17B5}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// Compares two texts in a time that doesn't depend on where they differ,
/// so the password can't be guessed a character at a time.
fn same_text(expected: &str, given: &str) -> bool {
    let (expected, given) = (expected.as_bytes(), given.as_bytes());
    expected.len() == given.len()
        && expected
            .iter()
            .zip(given)
            .fold(0u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

#[cfg(test)]
#[path = "../../tests/unit/remote/pairing.rs"]
mod tests;
