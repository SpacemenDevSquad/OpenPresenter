//! Who may pair, sign in and stay: decided from the settings and the keys
//! of the paired devices, without the network.

use super::RemoteState;
use super::messages::Refusal;

/// Longest device name kept, in characters.
const LONGEST_NAME: usize = 40;

/// Whether a new device that gave `password` may pair.
pub(crate) fn may_pair(state: &RemoteState, password: &str) -> Result<(), Refusal> {
    let settings = &state.settings;
    if !settings.enabled {
        Err(Refusal::RemoteOff)
    } else if !settings.allow_new_devices {
        Err(Refusal::NewDevicesOff)
    } else if settings.password.is_empty() {
        Err(Refusal::NoPassword)
    } else if !same_text(&settings.password, password) {
        Err(Refusal::WrongPassword)
    } else {
        Ok(())
    }
}

/// Whether the device with `key` may sign in, or stay signed in.
pub(crate) fn may_stay(state: &RemoteState, key: &str) -> Result<(), Refusal> {
    if !state.settings.enabled {
        Err(Refusal::RemoteOff)
    } else if !state.keys.contains(key) {
        Err(Refusal::UnknownDevice)
    } else {
        Ok(())
    }
}

/// A new device's key: 32 random bytes, as hex.
pub(crate) fn new_key() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The name a device gave, without control characters or extra spaces, and
/// not too long to show. A device that gave none is called "Remote".
pub(crate) fn clean_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let cleaned: String = words
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .take(LONGEST_NAME)
        .collect();
    if cleaned.is_empty() {
        "Remote".to_owned()
    } else {
        cleaned
    }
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
