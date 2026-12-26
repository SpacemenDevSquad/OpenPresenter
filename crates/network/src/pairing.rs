//! Who may pair, sign in and stay, for remotes (ADR-0023) and mirrors
//! (ADR-0024) alike: decided from the settings and the paired devices,
//! without the network.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// How devices of one kind (remotes, or mirrors) may connect, as set in
/// Settings → Connections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PairingSettings {
    /// Devices of this kind may connect. Turning it off signs every one
    /// out.
    pub allowed: bool,
    /// New devices may pair. Paired devices sign in either way.
    pub allow_new_devices: bool,
    /// New devices must give `password` to pair. With it required but none
    /// set, none can.
    pub require_password: bool,
    /// What a new device must give to pair, when required.
    pub password: String,
}

/// The settings and the paired devices' names, by their secrets. Shared by
/// every connection of one kind, which watches it to sign out when it no
/// longer may stay, and to tell its device what changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct PairingState {
    pub(crate) settings: PairingSettings,
    pub(crate) devices: HashMap<String, String>,
    /// Pairings OpenPresenter stopped, by connection, until they close.
    pub(crate) stopped_pairings: HashSet<u64>,
}

/// Why a device wasn't let in or was signed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Devices of this kind aren't allowed (the web remote knows it by its
    /// old name).
    #[serde(rename = "controller_off")]
    Off,
    /// New devices may not pair.
    NewDevicesOff,
    /// A password is required, but none is set.
    NoPassword,
    /// The password given is wrong.
    WrongPassword,
    /// The secret given isn't a paired device's.
    UnknownDevice,
    /// Asked for something before signing in.
    NotSignedIn,
    /// OpenPresenter stopped this device's pairing.
    PairingStopped,
    /// A mirror of another version of OpenPresenter.
    DifferentVersion,
}

/// Longest device name kept, in characters.
pub(crate) const LONGEST_NAME: usize = 20;

/// Whether a new device may start pairing, before its password is asked.
pub(crate) fn may_start_pairing(state: &PairingState) -> Result<(), Refusal> {
    let settings = &state.settings;
    if !settings.allowed {
        Err(Refusal::Off)
    } else if !settings.allow_new_devices {
        Err(Refusal::NewDevicesOff)
    } else if settings.require_password && settings.password.is_empty() {
        Err(Refusal::NoPassword)
    } else {
        Ok(())
    }
}

/// Whether a new device that gave `password` may pair.
pub(crate) fn may_pair(state: &PairingState, password: &str) -> Result<(), Refusal> {
    may_start_pairing(state)?;
    let settings = &state.settings;
    if settings.require_password && !same_text(&settings.password, password) {
        Err(Refusal::WrongPassword)
    } else {
        Ok(())
    }
}

/// Whether the device with `secret` may sign in, or stay signed in.
pub(crate) fn may_stay(state: &PairingState, secret: &str) -> Result<(), Refusal> {
    if !state.settings.allowed {
        Err(Refusal::Off)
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
    Ok(crate::remote::secure::to_hex(&bytes))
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
#[path = "../tests/unit/pairing.rs"]
mod tests;
