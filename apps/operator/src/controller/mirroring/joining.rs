//! A mirror connecting to its master (ADR-0024): Connection → Mirror
//! OpenPresenter Instance… asks for the master's address, compares the
//! pairing code, asks for the password if needed, and remembers the
//! master once paired, to sign in straight away next time.

use super::wire::{self, ToMaster};
use crate::controller::networking::listening::DEFAULT_PORT;
use crate::controller::networking::remote::dashed_code;
use crate::controller::{Controller, with_controller_later};
use crate::ui;
use network::{Master, MirrorClient, MirrorEnd, MirrorUpdate, Refusal};
use slint::ComponentHandle;

/// The last master, a line: its address, port, public key and the secret
/// it gave, with tabs between.
const MASTER_SETTING: &str = "mirroring.master";

/// How far joining has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Connecting,
    Pairing,
    SignedIn,
    /// The master's playlist has arrived: this OpenPresenter is a mirror.
    Welcomed,
}

/// The master this OpenPresenter mirrors, or is connecting to.
pub(crate) struct Joined {
    pub(super) client: MirrorClient,
    /// The master's address and port, as the top bar shows them.
    pub(super) address: String,
    /// Tells this connection's updates from an earlier one's.
    serial: u64,
    pub(crate) stage: Stage,
    /// Who this mirror's person is among the people editing.
    pub(crate) me: u64,
    /// The people editing, as the master last said.
    pub(crate) people: Vec<super::wire::Person>,
    /// This OpenPresenter's own playlist, until mirroring ends.
    pub(super) set_aside: Option<super::following::SetAside>,
    /// The master's quick menu, and its props' pictures by id.
    pub(super) quick: super::wire::QuickMenu,
    pub(super) prop_pictures: std::collections::HashMap<i64, slint::Image>,
    /// The master lets this mirror change what is live.
    pub(super) live_control: bool,
    /// The master's displays, as last listed for a Live Input.
    pub(super) displays: Vec<super::wire::MasterDisplay>,
    /// The preview asked of the master, and its number.
    pub(super) preview: std::cell::RefCell<Option<(u64, super::wire::PreviewWish)>>,
}

impl Joined {
    /// True once the master's playlist has arrived.
    pub(crate) fn welcomed(&self) -> bool {
        self.stage == Stage::Welcomed
    }

    /// Sends `message` to the master's operator.
    pub(crate) fn send(&self, message: &ToMaster) {
        if let Some(bytes) = wire::encode(message) {
            self.client.send(bytes);
        }
    }
}

/// The master remembered: address, port, public key and secret.
pub(crate) fn read_master(text: &str) -> Option<Master> {
    let mut parts = text.split('\t');
    let host = parts.next()?.to_owned();
    let port = parts.next()?.parse().ok()?;
    let filled = |part: Option<&str>| part.filter(|text| !text.is_empty()).map(str::to_owned);
    Some(Master {
        host,
        port,
        identity: filled(parts.next()),
        secret: filled(parts.next()),
    })
}

/// `master` as it is remembered.
pub(crate) fn write_master(master: &Master) -> String {
    format!(
        "{}\t{}\t{}\t{}",
        master.host,
        master.port,
        master.identity.as_deref().unwrap_or_default(),
        master.secret.as_deref().unwrap_or_default()
    )
}

/// `host` and `port` as people write them: an IPv6 address in brackets.
pub(crate) fn master_address(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// What a refusal means, for the dialog.
fn refusal_text(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Off => "Mirroring is off there.",
        Refusal::NewDevicesOff => "New mirrors aren't allowed there.",
        Refusal::NoPassword | Refusal::WrongPassword => "Wrong password.",
        Refusal::UnknownDevice | Refusal::NotSignedIn => {
            "It no longer knows this computer. Try again."
        }
        Refusal::PairingStopped => "Pairing was stopped there.",
        Refusal::DifferentVersion => "It runs another version of OpenPresenter.",
    }
}

/// Why the connection ended, for the dialog.
fn end_text(end: MirrorEnd) -> &'static str {
    match end {
        MirrorEnd::Unreachable => "Couldn't reach it.",
        MirrorEnd::NotOpenPresenter => "That isn't OpenPresenter.",
        MirrorEnd::DifferentOpenPresenter => "Another OpenPresenter answered than before.",
        MirrorEnd::Closed => "The connection closed.",
    }
}

impl Controller {
    fn remembered_master(&self) -> Option<Master> {
        read_master(&self.text_setting(MASTER_SETTING))
    }

    /// Connection → Mirror OpenPresenter Instance….
    pub fn open_mirror_dialog(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let mirroring = ui.global::<ui::Mirroring>();
        let master = self.remembered_master();
        mirroring.set_host(
            master
                .as_ref()
                .map(|master| master.host.clone())
                .unwrap_or_default()
                .into(),
        );
        let port = master.as_ref().map_or(DEFAULT_PORT, |master| master.port);
        mirroring.set_port(port.to_string().into());
        mirroring.set_status("".into());
        mirroring.set_code("".into());
        mirroring.set_password("".into());
        mirroring.set_busy(false);
        mirroring.set_dialog_open(true);
    }

    /// The dialog's Connect button.
    pub fn connect_to_master(&mut self, host: &str, port: &str) {
        let host = host.trim().to_owned();
        let Ok(port) = port.trim().parse::<u16>() else {
            self.show_joining("That port isn't allowed.", false);
            return;
        };
        if host.is_empty() {
            return;
        }
        // Paired before: signs in with the secret it gave.
        let master = match self.remembered_master() {
            Some(known) if known.host == host && known.port == port => known,
            _ => Master {
                host,
                port,
                identity: None,
                secret: None,
            },
        };
        // Mirrors connected here can't follow this one to another master,
        // and two OpenPresenters can't mirror each other.
        if !self.mirroring.hosting.mirrors.is_empty() || !self.mirroring.hosting.pairing.is_empty()
        {
            self.show_joining("Mirrors are connected here.", false);
            return;
        }
        let address = master_address(&master.host, master.port);
        self.drop_master();
        self.pause_network();
        let serial = self.mirroring.joining_serial.wrapping_add(1);
        self.mirroring.joining_serial = serial;
        let updates = move |update| {
            with_controller_later(move |controller| controller.master_update(serial, update));
        };
        match MirrorClient::connect(master, self.person_name(), updates) {
            Ok(client) => {
                self.mirroring.joined = Some(Joined {
                    client,
                    address,
                    serial,
                    stage: Stage::Connecting,
                    me: 0,
                    people: Vec::new(),
                    set_aside: None,
                    quick: Default::default(),
                    prop_pictures: Default::default(),
                    live_control: true,
                    displays: Vec::new(),
                    preview: Default::default(),
                });
                self.show_joining("Connecting…", true);
            }
            Err(error) => {
                self.resume_network();
                self.show_joining(&error.to_string(), false);
            }
        }
    }

    /// The master's address and port, while this OpenPresenter mirrors it.
    pub(crate) fn master_address(&self) -> Option<String> {
        self.mirroring
            .joined
            .as_ref()
            .filter(|joined| joined.welcomed())
            .map(|joined| joined.address.clone())
    }

    /// The dialog's Pair button, with the password typed.
    pub fn pair_with_master(&mut self, password: &str) {
        if let Some(joined) = &self.mirroring.joined {
            joined.client.pair(password);
            self.show_joining("Pairing…", true);
        }
    }

    /// The dialog's Cancel button: stops connecting, if it was.
    pub fn cancel_mirror_dialog(&mut self) {
        if !self.is_mirror() {
            self.leave_master();
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Mirroring>().set_dialog_open(false);
        }
    }

    /// Something happened with the master.
    fn master_update(&mut self, serial: u64, update: MirrorUpdate) {
        let Some(joined) = &mut self.mirroring.joined else {
            return;
        };
        if joined.serial != serial {
            return;
        }
        match update {
            MirrorUpdate::Options {
                allowed,
                new_devices,
                password,
            } => {
                let text = if !allowed {
                    "Mirroring is off there."
                } else if !new_devices {
                    "New mirrors aren't allowed there."
                } else {
                    ""
                };
                self.show_needs_password(password);
                if !text.is_empty() {
                    self.show_joining(text, true);
                }
            }
            MirrorUpdate::Pairing { code } => {
                joined.stage = Stage::Pairing;
                if let Some(ui) = self.ui.upgrade() {
                    ui.global::<ui::Mirroring>()
                        .set_code(dashed_code(&code).into());
                }
                self.show_joining("Check this code matches the one there.", false);
            }
            MirrorUpdate::Paired { identity, secret } => {
                if let Some(mut master) = self.remembered_master_or_typed() {
                    master.identity = Some(identity);
                    master.secret = Some(secret);
                    self.save_setting(MASTER_SETTING, &write_master(&master));
                }
            }
            MirrorUpdate::SignedIn => {
                joined.stage = Stage::SignedIn;
                self.show_joining("Connected. Getting the playlist…", true);
            }
            MirrorUpdate::Refused(refusal) => self.show_joining(refusal_text(refusal), false),
            MirrorUpdate::Data(bytes) => {
                if let Some(message) = wire::decode(&bytes) {
                    self.master_said(message);
                }
            }
            MirrorUpdate::Ended(end) => {
                let was_mirror = self.is_mirror();
                self.leave_master();
                if was_mirror {
                    crate::controller::window::show_error("Mirroring ended", end_text(end));
                } else {
                    if let Some(ui) = self.ui.upgrade() {
                        ui.global::<ui::Mirroring>().set_code("".into());
                    }
                    self.show_joining(end_text(end), false);
                }
            }
        }
    }

    /// The master typed in the dialog, as it is to be remembered.
    fn remembered_master_or_typed(&self) -> Option<Master> {
        let ui = self.ui.upgrade()?;
        let mirroring = ui.global::<ui::Mirroring>();
        Some(Master {
            host: mirroring.get_host().trim().to_owned(),
            port: mirroring.get_port().trim().parse().ok()?,
            identity: None,
            secret: None,
        })
    }

    pub(super) fn show_joining(&self, status: &str, busy: bool) {
        if let Some(ui) = self.ui.upgrade() {
            let mirroring = ui.global::<ui::Mirroring>();
            mirroring.set_status(status.into());
            mirroring.set_busy(busy);
        }
    }

    fn show_needs_password(&self, needed: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Mirroring>().set_needs_password(needed);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/joining.rs"]
mod tests;
