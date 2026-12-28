//! Settings → Connections → Networking: whether OpenPresenter listens on
//! the network, and on which port.

use crate::controller::window::show_error;
use crate::controller::{Controller, with_controller_later};
use crate::ui;
use network::{NetworkError, Server};
use slint::ComponentHandle;

/// "true" while OpenPresenter should listen on the network, also at launch.
const ENABLED_SETTING: &str = "network.enabled";

/// The port to listen on, as digits.
const PORT_SETTING: &str = "network.port";

/// The port used until another is chosen.
pub(crate) const DEFAULT_PORT: u16 = 8543;

impl Controller {
    /// The port chosen in Settings.
    pub(crate) fn network_port(&self) -> u16 {
        self.database()
            .and_then(|database| database.setting(PORT_SETTING).ok().flatten())
            .and_then(|digits| parse_port(&digits))
            .unwrap_or(DEFAULT_PORT)
    }

    /// At launch: listens again if networking was left on. The server
    /// starts on a thread of its own, so the window isn't kept waiting.
    pub fn start_network_if_on(&mut self) {
        if self.setting_on(ENABLED_SETTING) {
            self.start_network();
        }
    }

    /// The Networking switch. It can't be changed while mirroring.
    pub fn set_networking(&mut self, on: bool) {
        if self.network.paused {
            self.show_network_settings();
            return;
        }
        self.save_setting(ENABLED_SETTING, if on { "true" } else { "false" });
        if on {
            self.start_network();
        } else {
            self.stop_network();
        }
        self.show_network_settings();
    }

    /// The port field was left or Enter was pressed in it. A port that
    /// isn't allowed, or any change while listening, puts the field back.
    pub fn set_network_port_text(&mut self, text: &str) {
        let listening = self.network.server.is_some() || self.network.starting;
        if !listening && let Some(port) = parse_port(text) {
            self.save_setting(PORT_SETTING, &port.to_string());
        }
        self.show_network_settings();
    }

    /// Mirroring another OpenPresenter: networking stops until it ends, so
    /// nobody mirrors a mirror (ADR-0024). Remotes connected here are let
    /// go.
    pub(crate) fn pause_network(&mut self) {
        self.network.paused = true;
        self.stop_network();
        self.show_network_settings();
    }

    /// Mirroring ended: networking comes back if its switch is on.
    pub(crate) fn resume_network(&mut self) {
        if !std::mem::take(&mut self.network.paused) {
            return;
        }
        self.start_network_if_on();
        self.show_network_settings();
    }

    fn start_network(&mut self) {
        if self.network.server.is_some() || self.network.starting || self.network.paused {
            return;
        }
        let web_files = match database::web_files_folder() {
            Ok(folder) => folder,
            Err(error) => {
                self.network_failed(&error.to_string());
                return;
            }
        };
        let port = self.network_port();
        let host_web_remote = self.setting_on(super::web_remote::HOST_SETTING);
        let identity = match self.remote_identity() {
            Ok(identity) => identity,
            Err(error) => {
                self.network_failed(&error.to_string());
                return;
            }
        };
        let remote = self.remote_settings();
        let devices = self.remote_devices();
        let stopping = self.network.stopping.take();
        self.network.starting = true;
        let spawned = std::thread::Builder::new()
            .name("network-start".into())
            .spawn(move || {
                if let Some(stopping) = stopping {
                    let _ = stopping.join();
                }
                // Only once its files are there.
                let hosting =
                    host_web_remote && network::web_remote::installed_version(&web_files).is_some();
                let started = Server::start(
                    port,
                    web_files,
                    hosting,
                    identity,
                    remote,
                    devices,
                    |event| {
                        with_controller_later(move |controller| controller.network_event(event));
                    },
                );
                with_controller_later(move |controller| controller.network_started(started));
            });
        if let Err(error) = spawned {
            self.network.starting = false;
            self.network_failed(&error.to_string());
        }
    }

    /// The server started, or couldn't.
    fn network_started(&mut self, started: Result<Server, NetworkError>) {
        self.network.starting = false;
        match started {
            // Turned off, or mirroring began, while it started.
            Ok(server) if !self.setting_on(ENABLED_SETTING) || self.network.paused => {
                self.stop_server(server)
            }
            Ok(server) => {
                self.network.server = Some(server);
                self.send_theme_to_remotes();
                self.send_mirroring_to_server();
            }
            Err(error) => self.network_failed(&port_problem(&error)),
        }
        self.show_network_settings();
    }

    /// Turns the switch off and says why.
    fn network_failed(&mut self, problem: &str) {
        self.save_setting(ENABLED_SETTING, "false");
        self.show_network_settings();
        show_error("Couldn't turn on networking", problem);
    }

    fn stop_network(&mut self) {
        if let Some(server) = self.network.server.take() {
            self.stop_server(server);
        }
        self.network.connected.clear();
        self.network.pairing.clear();
        self.network.controls_ready = false;
        self.network.playlist_id = None;
        self.network.playlist_generation += 1;
        self.show_remote_devices();
        self.mirrors_gone();
    }

    /// Stops `server` on a thread of its own: it waits for its connections.
    fn stop_server(&mut self, server: Server) {
        let previous = self.network.stopping.take();
        let stopping = std::thread::Builder::new()
            .name("network-stop".into())
            .spawn(move || {
                if let Some(previous) = previous {
                    let _ = previous.join();
                }
                server.stop();
            });
        match stopping {
            Ok(handle) => self.network.stopping = Some(handle),
            Err(error) => {
                tracing::warn!(%error, "couldn't stop the network server on its own thread")
            }
        }
    }

    /// Where browsers on the network open OpenPresenter, while it listens
    /// and the computer has an address.
    pub(crate) fn web_address(&self) -> Option<String> {
        self.network.server.as_ref()?;
        network::local_address().map(|address| address_url(address, self.network_port()))
    }

    /// Shows the Networking section: the switch, the port, and where
    /// remotes can find OpenPresenter.
    pub fn show_network_settings(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::NetworkSettings>();
        let port = self.network_port();
        settings.set_listening(self.setting_on(ENABLED_SETTING));
        settings.set_paused(self.network.paused);
        settings.set_locked(self.network.server.is_some() || self.network.starting);
        settings.set_port(port.to_string().into());
        let address = self.web_address();
        let status = if self.network.paused {
            "Off while mirroring".to_owned()
        } else if self.network.starting {
            "Starting…".to_owned()
        } else if self.network.server.is_none() {
            String::new()
        } else if address.is_some() {
            "Listening at".to_owned()
        } else {
            format!("Listening on port {port}")
        };
        settings.set_status(status.into());
        settings.set_address(address.unwrap_or_default().into());
        self.show_web_qr();
        let firewall = if self.network.server.is_some() {
            firewall_note(port)
        } else {
            String::new()
        };
        settings.set_firewall(firewall.into());
    }
}

/// A typed port: 1024 to 65535 (lower ones need an administrator), with
/// spaces allowed around it.
pub(crate) fn parse_port(text: &str) -> Option<u16> {
    text.trim().parse().ok().filter(|port| *port >= 1024)
}

/// Where remotes can reach OpenPresenter at `address`. An IPv6 address
/// goes in brackets, as browsers need.
pub(crate) fn address_url(address: std::net::IpAddr, port: u16) -> String {
    format!("http://{}", std::net::SocketAddr::new(address, port))
}

/// What to check when devices can't reach OpenPresenter.
pub(crate) fn firewall_note(port: u16) -> String {
    format!("Make sure your firewall is off or allows port {port}")
}

/// Why the server couldn't start, for people.
pub(crate) fn port_problem(error: &NetworkError) -> String {
    match error {
        NetworkError::PortTaken(port) => {
            format!("Port {port} is in use by another program. Choose another port.")
        }
        NetworkError::Listen { port, .. } => {
            format!("OpenPresenter isn't allowed to listen on port {port}. Choose another port.")
        }
        NetworkError::Threads(error) => error.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/listening.rs"]
mod tests;
