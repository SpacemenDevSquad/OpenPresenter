//! Which displays are used, and adding, trying and removing them.

use crate::app::presentation::AUDIENCE_SCREEN;
use crate::app::running::Running;
use crate::displays::connected::{self, ConnectedDisplay, Geometry};
use database::{Database, DisplaySetup};
use protocol::{DISPLAY_TRIAL_SECONDS, DisplayInfo};
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;

/// How often connected displays and the database are checked.
pub(crate) const CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Which outputs to close and which displays to open outputs on.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct OutputChanges {
    /// Labels of open outputs to close.
    pub(crate) close: Vec<String>,
    /// Labels of displays that need a new output.
    pub(crate) open: Vec<String>,
}

/// Works out the changes needed so that exactly the wanted, connected
/// displays have an output. An output whose display moved or changed size
/// is closed and opened again, which also re-requests fullscreen on Wayland.
pub(crate) fn plan_output_changes(
    wanted: &[String],
    connected: &[(String, Geometry)],
    open: &[(String, Geometry)],
) -> OutputChanges {
    let target: Vec<&(String, Geometry)> = connected
        .iter()
        .filter(|(label, _)| wanted.contains(label))
        .collect();
    let close: Vec<String> = open
        .iter()
        .filter(|output| !target.contains(output))
        .map(|(label, _)| label.clone())
        .collect();
    let open_after_close: Vec<&String> = open
        .iter()
        .map(|(label, _)| label)
        .filter(|label| !close.contains(label))
        .collect();
    let open = target
        .iter()
        .map(|(label, _)| label)
        .filter(|label| !open_after_close.contains(label))
        .cloned()
        .collect();
    OutputChanges { close, open }
}

/// A connected display, reduced to what clients are told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplaySummary {
    pub(crate) label: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) refresh_hz: Option<u32>,
    pub(crate) primary: bool,
    /// How display capture finds it (ADR-0013).
    pub(crate) capture: Option<protocol::CaptureSpot>,
}

/// The display list sent to clients: connected displays in the OS's order,
/// then assigned displays that aren't connected.
pub(crate) fn display_infos(
    connected: &[DisplaySummary],
    setup: &DisplaySetup,
    trials: &[&str],
    with_output: &[&str],
) -> Vec<DisplayInfo> {
    let mut infos: Vec<DisplayInfo> = connected
        .iter()
        .map(|display| {
            let on_trial = trials.contains(&display.label.as_str());
            DisplayInfo {
                label: display.label.clone(),
                width: display.width,
                height: display.height,
                refresh_hz: display.refresh_hz,
                primary: display.primary,
                connected: true,
                added: on_trial || setup.screen_of(&display.label).is_some(),
                on_trial,
                has_output: with_output.contains(&display.label.as_str()),
                capture: display.capture,
            }
        })
        .collect();
    for label in setup.labels() {
        if !connected.iter().any(|display| display.label == label) {
            infos.push(DisplayInfo {
                label,
                width: 0,
                height: 0,
                refresh_hz: None,
                primary: false,
                connected: false,
                added: true,
                on_trial: false,
                has_output: false,
                capture: None,
            });
        }
    }
    infos
}

impl Running {
    /// Starts showing the output on a display for a trial period. Unless
    /// it's confirmed in time, `check_for_changes` removes it again, so a
    /// display that hides the operator's screen can't lock anyone out
    /// (ADR-0003).
    pub(crate) fn add_display_on_trial(&mut self, label: String) {
        if self.setup.screen_of(&label).is_some()
            || self.trials.iter().any(|(trial, _)| *trial == label)
        {
            return;
        }
        tracing::info!(display = %label, seconds = DISPLAY_TRIAL_SECONDS, "display added on trial");
        let ends = Instant::now() + Duration::from_secs(DISPLAY_TRIAL_SECONDS);
        self.trials.push((label, ends));
        self.next_check = Instant::now();
    }

    /// Keeps a display that was added on trial, and saves it.
    pub(crate) fn confirm_display(&mut self, label: &str) {
        let before = self.trials.len();
        self.trials.retain(|(trial, _)| trial != label);
        if self.trials.len() == before {
            tracing::warn!(display = %label, "can't confirm a display that isn't on trial");
            return;
        }
        self.change_setup(|database| database.add_display(label, AUDIENCE_SCREEN));
        tracing::info!(display = %label, "display confirmed");
    }

    /// Stops showing the output on a display, and saves that.
    pub(crate) fn remove_display(&mut self, label: &str) {
        self.trials.retain(|(trial, _)| trial != label);
        self.change_setup(|database| database.remove_display(label).map(|_| ()));
        tracing::info!(display = %label, "display removed");
    }

    /// Changes the saved display setup and applies it right away.
    fn change_setup(&mut self, change: impl FnOnce(&Database) -> Result<(), database::DbError>) {
        match &self.database {
            Some(database) => {
                if let Err(error) = change(database) {
                    tracing::error!(%error, "could not save the display setup");
                }
            }
            None => tracing::error!("can't save the display setup: the database isn't open"),
        }
        self.load_assignments();
        self.next_check = Instant::now();
    }

    /// Reads which displays should be used, opening the database first if
    /// needed. A database that can't be opened or read is reported and
    /// treated as "nothing added", so nothing is shown by mistake.
    pub(crate) fn load_assignments(&mut self) {
        if self.database.is_none() {
            match database::library_path().and_then(|path| Database::open(&path)) {
                Ok(database) => {
                    // A write must never stall frames for long (reads never
                    // wait in WAL mode).
                    if let Err(error) = database.set_busy_timeout(Duration::from_millis(200)) {
                        tracing::warn!(%error, "could not shorten the database timeout");
                    }
                    self.database = Some(database);
                }
                Err(error) => {
                    tracing::error!(%error, "can't open the database; showing nothing");
                }
            }
        }
        let Some(database) = &self.database else {
            self.setup = DisplaySetup::default();
            return;
        };
        self.data_version = database.data_version().ok();
        self.setup = database.display_setup().unwrap_or_else(|error| {
            tracing::error!(%error, "can't read the display setup; showing nothing");
            DisplaySetup::default()
        });
    }

    /// Re-reads the display setup if the database changed, then matches the
    /// output windows to the connected displays and tells clients about
    /// changes.
    pub(crate) fn check_for_changes(&mut self, event_loop: &ActiveEventLoop) {
        let version = self
            .database
            .as_ref()
            .and_then(|database| database.data_version().ok());
        if self.database.is_none() || version != self.data_version {
            self.load_assignments();
        }
        let now = Instant::now();
        self.trials.retain(|(label, ends)| {
            let keep = *ends > now;
            if !keep {
                tracing::warn!(display = %label, "display wasn't confirmed in time; removed");
            }
            keep
        });
        let connected = connected::connected(event_loop);
        self.refresh_outputs(event_loop, &connected);
        self.refresh_ring(event_loop, &connected);
    }
}

/// How the system's capture source finds `display` (ADR-0013). Must be
/// called on the main thread (macOS reads its screen list there).
pub(crate) fn screen_of(
    display: &ConnectedDisplay,
    pointer: bool,
) -> Option<crate::live_input::Screen> {
    let geometry = display.geometry();
    #[cfg(target_os = "macos")]
    let index = crate::displays::macos::screen_index(&display.monitor)? as u64;
    #[cfg(target_os = "windows")]
    let index = {
        use winit::platform::windows::MonitorHandleExtWindows;
        display.monitor.hmonitor() as u64
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let index = 0;
    Some(crate::live_input::Screen {
        index,
        rect: (geometry.x, geometry.y, geometry.width, geometry.height),
        pointer,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/app/display_setup.rs"]
mod tests;
