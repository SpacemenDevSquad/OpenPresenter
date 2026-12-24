//! Settings → Connections → Remote Controller: whether devices may connect
//! as Controllers, pairing new ones (and their codes while they pair), the
//! paired devices, and doing what they ask.

use crate::controller::Controller;
use crate::ui;
use network::{Event, Identity, RemoteAction, RemoteSettings};
use protocol::Command;
use slint::{ComponentHandle, VecModel};
use std::rc::Rc;

/// "true" while devices may connect as Controllers.
const CONTROLLER_SETTING: &str = "remote.allow_controller";
/// "true" while new devices may pair.
const ALLOW_NEW_SETTING: &str = "remote.allow_new";
/// "true" while new devices must give the password to pair.
const REQUIRE_PASSWORD_SETTING: &str = "remote.require_password";
/// What a new device must give to pair, as typed.
const PASSWORD_SETTING: &str = "remote.password";
/// OpenPresenter's signing key for remotes, as hex: made the first time
/// networking starts, so paired devices know it is the same OpenPresenter.
const IDENTITY_SETTING: &str = "remote.identity";

/// A device pairing now, and the code it shows.
pub(crate) struct Pairing {
    connection: u64,
    name: String,
    code: String,
}

impl Controller {
    fn saved_setting(&self, key: &str) -> Option<String> {
        self.database()
            .and_then(|database| database.setting(key).ok().flatten())
    }

    /// The Remote Controller settings, as saved.
    pub(crate) fn remote_settings(&self) -> RemoteSettings {
        RemoteSettings {
            allow_controller: self.setting_on(CONTROLLER_SETTING),
            allow_new_devices: self.setting_on(ALLOW_NEW_SETTING),
            require_password: self.setting_on(REQUIRE_PASSWORD_SETTING),
            password: self.saved_setting(PASSWORD_SETTING).unwrap_or_default(),
        }
    }

    /// The secrets and names of the paired devices.
    pub(crate) fn remote_devices(&self) -> Vec<(String, String)> {
        self.paired_devices()
            .into_iter()
            .map(|device| (device.key, device.name))
            .collect()
    }

    /// OpenPresenter's signing key for remotes, made and saved the first
    /// time. A damaged one is replaced: paired devices then refuse it and
    /// must pair again, which is safer than signing with nothing.
    pub(crate) fn remote_identity(&self) -> Result<Identity, network::IdentityError> {
        let saved = self
            .saved_setting(IDENTITY_SETTING)
            .and_then(|text| Identity::from_text(&text).ok());
        if let Some(identity) = saved {
            return Ok(identity);
        }
        let identity = Identity::generate()?;
        self.save_setting(IDENTITY_SETTING, &identity.to_text());
        Ok(identity)
    }

    fn paired_devices(&self) -> Vec<database::RemoteDevice> {
        self.database()
            .and_then(|database| database.remote_devices().ok())
            .unwrap_or_default()
    }

    /// The "Allow Controller" switch.
    pub fn set_allow_controller(&mut self, on: bool) {
        self.save_setting(CONTROLLER_SETTING, if on { "true" } else { "false" });
        self.remote_settings_changed();
    }

    /// The "Require password for new devices" switch.
    pub fn set_require_remote_password(&mut self, on: bool) {
        self.save_setting(REQUIRE_PASSWORD_SETTING, if on { "true" } else { "false" });
        self.remote_settings_changed();
    }

    /// The "Allow new devices" switch.
    pub fn set_allow_new_devices(&mut self, on: bool) {
        self.save_setting(ALLOW_NEW_SETTING, if on { "true" } else { "false" });
        self.remote_settings_changed();
    }

    /// The password field was left or Enter was pressed in it. Devices
    /// already paired stay paired.
    pub fn set_remote_password_text(&mut self, text: &str) {
        self.save_setting(PASSWORD_SETTING, text.trim());
        self.remote_settings_changed();
    }

    fn remote_settings_changed(&mut self) {
        if let Some(server) = &self.network.server {
            server.set_remote(self.remote_settings());
        }
        self.show_remote_settings();
    }

    /// A device's name was changed. An empty name puts it back; a long
    /// one is cut, as names devices give are.
    pub fn rename_remote_device(&mut self, id: i64, name: &str) {
        if !name.trim().is_empty() {
            let name = network::clean_name(name);
            let key = self
                .paired_devices()
                .into_iter()
                .find(|device| device.id == id)
                .map(|device| device.key);
            if let Some(database) = self.database()
                && let Err(error) = database.rename_remote_device(id, &name)
            {
                tracing::warn!(%error, "couldn't rename a remote device");
            } else if let (Some(server), Some(key)) = (&self.network.server, key) {
                server.rename_device(&key, &name);
            }
        }
        self.show_remote_devices();
    }

    /// Stops a device's pairing; it is told so.
    pub fn stop_remote_pairing(&mut self, connection: u64) {
        if let Some(server) = &self.network.server {
            server.stop_pairing(connection);
        }
    }

    /// Forgets a device and signs it out. It must pair again to come back.
    pub fn remove_remote_device(&mut self, id: i64) {
        let key = self
            .paired_devices()
            .into_iter()
            .find(|device| device.id == id)
            .map(|device| device.key);
        if let Some(database) = self.database()
            && let Err(error) = database.remove_remote_device(id)
        {
            tracing::warn!(%error, "couldn't remove a remote device");
            return;
        }
        if let (Some(server), Some(key)) = (&self.network.server, key) {
            server.forget_device(&key);
        }
        self.show_remote_devices();
    }

    /// Something happened on the network.
    pub(crate) fn network_event(&mut self, event: Event) {
        match event {
            Event::Pairing {
                connection,
                name,
                code,
            } => {
                // Sent again when the device changes its name.
                let pairing = &mut self.network.pairing;
                match pairing
                    .iter_mut()
                    .find(|known| known.connection == connection)
                {
                    Some(known) => known.name = name,
                    None => pairing.push(Pairing {
                        connection,
                        name,
                        code,
                    }),
                }
            }
            Event::PairingEnded { connection } => self
                .network
                .pairing
                .retain(|pairing| pairing.connection != connection),
            Event::Unpaired { key } => {
                if let Some(database) = self.database()
                    && let Ok(Some(id)) = database.remote_device_with_key(&key)
                    && let Err(error) = database.remove_remote_device(id)
                {
                    tracing::warn!(%error, "couldn't forget a remote device");
                }
            }
            Event::Paired { name, key } => {
                if let Some(database) = self.database()
                    && let Err(error) = database.add_remote_device(&name, &key, seconds_now())
                {
                    tracing::warn!(%error, "couldn't keep a paired remote");
                }
                tracing::info!(name, "a remote paired");
            }
            Event::Connected { key } => {
                *self.network.connected.entry(key.clone()).or_default() += 1;
                if let Some(database) = self.database()
                    && let Ok(Some(id)) = database.remote_device_with_key(&key)
                {
                    let _ = database.saw_remote_device(id, seconds_now());
                }
            }
            Event::Disconnected { key } => {
                if let Some(count) = self.network.connected.get_mut(&key) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        self.network.connected.remove(&key);
                    }
                }
            }
            Event::Action { action, .. } => self.perform_remote_action(action),
        }
        self.show_remote_devices();
    }

    /// Does what a remote asked, as the keys and macros do.
    fn perform_remote_action(&mut self, action: RemoteAction) {
        match action {
            RemoteAction::Next => self.next(),
            RemoteAction::Previous => self.previous(),
            RemoteAction::Black => self.link.send(Command::SetBlack { on: true }),
            RemoteAction::Clear => self.link.send(Command::SetBlack { on: false }),
        }
    }

    /// Shows the Remote Controller section.
    pub fn show_remote_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let settings = ui.global::<ui::NetworkSettings>();
            let remote = self.remote_settings();
            settings.set_controller(remote.allow_controller);
            settings.set_allow_new(remote.allow_new_devices);
            settings.set_require_password(remote.require_password);
            settings.set_password(remote.password.into());
        }
        self.show_remote_devices();
    }

    /// Lists the paired devices, connected ones marked, and the devices
    /// pairing now with their codes.
    pub(crate) fn show_remote_devices(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let pairing = self
            .network
            .pairing
            .iter()
            .map(|pairing| ui::RemoteDeviceRow {
                id: -1,
                name: pairing.name.as_str().into(),
                connected: false,
                pairing_code: dashed_code(&pairing.code).into(),
                connection: i32::try_from(pairing.connection).unwrap_or(i32::MAX),
            });
        let paired = self
            .paired_devices()
            .into_iter()
            .map(|device| ui::RemoteDeviceRow {
                id: device.id as i32,
                connected: self.network.connected.contains_key(&device.key),
                name: device.name.into(),
                pairing_code: Default::default(),
                connection: -1,
            });
        let rows: Vec<ui::RemoteDeviceRow> = pairing.chain(paired).collect();
        ui.global::<ui::NetworkSettings>()
            .set_devices(Rc::new(VecModel::from(rows)).into());
    }
}

/// "123456" as "123-456", easier to compare at a glance, as the device
/// shows it.
pub(crate) fn dashed_code(code: &str) -> String {
    if code.len() == 6 && code.is_ascii() {
        format!("{}-{}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    }
}

/// Seconds since 1970.
fn seconds_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/remote.rs"]
mod tests;
