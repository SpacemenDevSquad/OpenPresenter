//! Settings → Connections → Mirroring (ADR-0024): whether mirrors may
//! connect, pairing new ones, the paired ones, and the name and highlight
//! color this OpenPresenter's person shows to others.

use super::people::{PALETTE, color_from_hex, color_to_hex};
use crate::controller::Controller;
use crate::controller::networking::remote::dashed_code;
use crate::ui;
use network::PairingSettings;
use slint::{ComponentHandle, VecModel};
use std::rc::Rc;

/// "true" while mirrors may connect.
const ALLOWED_SETTING: &str = "mirroring.allowed";
/// "true" while new mirrors may pair.
const ALLOW_NEW_SETTING: &str = "mirroring.allow_new";
/// "true" while new mirrors must give the password.
const REQUIRE_PASSWORD_SETTING: &str = "mirroring.require_password";
/// What a new mirror must give to pair, as typed.
const PASSWORD_SETTING: &str = "mirroring.password";
/// "false" while mirrors may not change what is live; on otherwise.
const LIVE_CONTROL_SETTING: &str = "mirroring.live_control";
/// The paired mirrors: a line each, the secret and the name with a tab
/// between (names never hold tabs or line breaks, `network::clean_name`).
const DEVICES_SETTING: &str = "mirroring.devices";
/// The name this OpenPresenter's person shows to others.
const NAME_SETTING: &str = "mirroring.name";
/// Their highlight color, as `#rrggbb`.
const COLOR_SETTING: &str = "mirroring.color";

/// A paired mirror, as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PairedMirror {
    pub(crate) key: String,
    pub(crate) name: String,
}

/// The paired mirrors kept in `text` (a line each).
pub(crate) fn read_devices(text: &str) -> Vec<PairedMirror> {
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(key, name)| PairedMirror {
            key: key.to_owned(),
            name: name.to_owned(),
        })
        .collect()
}

/// `devices` as kept in the settings.
pub(crate) fn write_devices(devices: &[PairedMirror]) -> String {
    devices
        .iter()
        .map(|device| format!("{}\t{}", device.key, device.name.replace(['\t', '\n'], " ")))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Controller {
    /// The Mirroring settings, as saved.
    pub(crate) fn mirroring_settings(&self) -> PairingSettings {
        PairingSettings {
            allowed: self.setting_on(ALLOWED_SETTING),
            allow_new_devices: self.setting_on(ALLOW_NEW_SETTING),
            require_password: self.setting_on(REQUIRE_PASSWORD_SETTING),
            password: self.text_setting(PASSWORD_SETTING),
        }
    }

    /// Whether mirrors may change what is live: slides, clear, black and
    /// the quick menu.
    pub(crate) fn mirrors_control_live(&self) -> bool {
        self.text_setting(LIVE_CONTROL_SETTING) != "false"
    }

    /// "Allow mirrored users to control live slides".
    pub fn set_mirrors_control_live(&mut self, on: bool) {
        self.save_setting(LIVE_CONTROL_SETTING, if on { "true" } else { "false" });
        self.send_live_control(None);
        self.show_mirroring_settings();
    }

    /// The paired mirrors.
    pub(crate) fn paired_mirrors(&self) -> Vec<PairedMirror> {
        read_devices(&self.text_setting(DEVICES_SETTING))
    }

    pub(super) fn text_setting(&self, key: &str) -> String {
        self.database()
            .and_then(|database| database.setting(key).ok().flatten())
            .unwrap_or_default()
    }

    /// Keeps a newly paired mirror, or renames one paired again.
    pub(crate) fn keep_paired_mirror(&self, key: &str, name: &str) {
        let mut devices = self.paired_mirrors();
        devices.retain(|device| device.key != key);
        devices.push(PairedMirror {
            key: key.to_owned(),
            name: name.to_owned(),
        });
        self.save_setting(DEVICES_SETTING, &write_devices(&devices));
    }

    /// The name this OpenPresenter's person goes by: as set, or the
    /// computer's name.
    pub(crate) fn person_name(&self) -> String {
        let saved = self.text_setting(NAME_SETTING);
        if saved.trim().is_empty() {
            super::computer_name::computer_name()
        } else {
            saved
        }
    }

    /// Their highlight color: as set, or one of the palette's, the same
    /// each time for the same name.
    pub(crate) fn person_color(&self) -> slint::Color {
        color_from_hex(&self.text_setting(COLOR_SETTING)).unwrap_or_else(|| {
            let name = self.person_name();
            let pick = name.bytes().map(usize::from).sum::<usize>() % PALETTE.len();
            PALETTE[pick]
        })
    }

    /// The Mirroring switch.
    pub fn set_mirroring_allowed(&mut self, on: bool) {
        self.save_setting(ALLOWED_SETTING, if on { "true" } else { "false" });
        self.mirroring_settings_changed();
    }

    /// "Allow new mirrors".
    pub fn set_allow_new_mirrors(&mut self, on: bool) {
        self.save_setting(ALLOW_NEW_SETTING, if on { "true" } else { "false" });
        self.mirroring_settings_changed();
    }

    /// "Require password for new mirrors".
    pub fn set_require_mirror_password(&mut self, on: bool) {
        self.save_setting(REQUIRE_PASSWORD_SETTING, if on { "true" } else { "false" });
        self.mirroring_settings_changed();
    }

    /// The password field was left or Enter was pressed in it.
    pub fn set_mirror_password_text(&mut self, text: &str) {
        self.save_setting(PASSWORD_SETTING, text.trim());
        self.mirroring_settings_changed();
    }

    /// The "Your name" field was left or Enter was pressed in it.
    pub fn set_person_name(&mut self, text: &str) {
        self.save_setting(NAME_SETTING, &network::clean_name(text));
        self.person_changed();
        self.show_mirroring_settings();
    }

    /// A color swatch was clicked.
    pub fn set_person_color(&mut self, color: slint::Color) {
        self.save_setting(COLOR_SETTING, &color_to_hex(color));
        self.person_changed();
        self.show_mirroring_settings();
    }

    /// Forgets a mirror and signs it out. It must pair again to come back.
    pub fn remove_mirror(&mut self, index: usize) {
        let mut devices = self.paired_mirrors();
        if index >= devices.len() {
            return;
        }
        devices.remove(index);
        self.save_setting(DEVICES_SETTING, &write_devices(&devices));
        self.mirroring_settings_changed();
    }

    /// Stops a mirror's pairing; it is told so.
    pub fn stop_mirror_pairing(&mut self, connection: u64) {
        if let Some(server) = &self.network.server {
            server.stop_mirror_pairing(connection);
        }
    }

    /// Hands the server the settings and paired mirrors, which signs out
    /// those that may no longer stay.
    pub(crate) fn mirroring_settings_changed(&mut self) {
        self.send_mirroring_to_server();
        self.show_mirroring_settings();
    }

    pub(crate) fn send_mirroring_to_server(&self) {
        if let Some(server) = &self.network.server {
            let devices = self
                .paired_mirrors()
                .into_iter()
                .map(|device| (device.key, device.name));
            server.set_mirroring(self.mirroring_settings(), devices);
        }
    }

    /// Shows the Mirroring section.
    pub fn show_mirroring_settings(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::MirroringSettings>();
        let saved = self.mirroring_settings();
        settings.set_allowed(saved.allowed);
        settings.set_allow_new(saved.allow_new_devices);
        settings.set_require_password(saved.require_password);
        settings.set_password(saved.password.into());
        settings.set_live_control(self.mirrors_control_live());
        settings.set_your_name(self.person_name().into());
        settings.set_your_color(self.person_color());
        settings.set_palette(Rc::new(VecModel::from(PALETTE.to_vec())).into());
        self.show_mirror_devices();
    }

    /// Lists the mirrors pairing now with their codes, then the paired
    /// ones, connected ones marked.
    pub(crate) fn show_mirror_devices(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let hosting = &self.mirroring.hosting;
        let pairing = hosting.pairing.iter().map(|pairing| ui::RemoteDeviceRow {
            id: -1,
            name: pairing.name.as_str().into(),
            connected: false,
            pairing_code: dashed_code(&pairing.code).into(),
            connection: i32::try_from(pairing.connection).unwrap_or(i32::MAX),
        });
        let paired = self
            .paired_mirrors()
            .into_iter()
            .enumerate()
            .map(|(index, device)| ui::RemoteDeviceRow {
                id: i32::try_from(index).unwrap_or(i32::MAX),
                connected: hosting
                    .mirrors
                    .iter()
                    .any(|mirror| mirror.key == device.key),
                name: device.name.into(),
                pairing_code: Default::default(),
                connection: -1,
            });
        let rows: Vec<ui::RemoteDeviceRow> = pairing.chain(paired).collect();
        ui.global::<ui::MirroringSettings>()
            .set_devices(Rc::new(VecModel::from(rows)).into());
        self.show_people();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/settings.rs"]
mod tests;
