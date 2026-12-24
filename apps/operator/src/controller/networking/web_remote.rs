//! Settings → Connections → Networking → Web remote: downloading the
//! remote's pages from GitHub, checking for newer ones, deleting them, and
//! whether browsers are given them (ADR-0023). Nothing goes online unless
//! the user clicks, or turns on the check at launch.

use crate::controller::media::folders::{folder_size, format_size};
use crate::controller::window::show_error;
use crate::controller::{Controller, with_controller};
use crate::ui;
use network::web_remote::{self, Progress, Release, WebRemoteError};
use slint::ComponentHandle;
use std::path::PathBuf;

/// "true" while browsers are given the Web Remote's pages.
pub(crate) const HOST_SETTING: &str = "network.host_web_remote";
/// Look for a newer Web Remote a minute after launch: on unless "false".
const CHECK_ON_LAUNCH_SETTING: &str = "web_remote.check_on_launch";
/// "true" when pre-releases of the Web Remote count too.
const PRE_RELEASES_SETTING: &str = "web_remote.pre_releases";

/// What a download or check found.
pub(crate) enum Fetched {
    /// Nothing newer than what is installed.
    UpToDate,
    /// This version is installed now.
    Installed(String),
}

impl Controller {
    /// The web-files folder, or `None` (and a message) when it can't be
    /// found.
    fn web_files(&self) -> Option<PathBuf> {
        match database::web_files_folder() {
            Ok(folder) => Some(folder),
            Err(error) => {
                show_error("Couldn't find the Web Remote's folder", &error.to_string());
                None
            }
        }
    }

    /// The version of the Web Remote downloaded, if any.
    fn web_remote_version(&self) -> Option<String> {
        database::web_files_folder()
            .ok()
            .and_then(|folder| web_remote::installed_version(&folder))
    }

    /// The "Host Web Remote" switch. It stays off until the Web Remote is
    /// downloaded.
    pub fn set_host_web_remote(&mut self, on: bool) {
        let on = on && self.web_remote_version().is_some();
        self.save_setting(HOST_SETTING, if on { "true" } else { "false" });
        if let Some(server) = &self.network.server {
            server.set_hosting(on);
        }
        self.show_web_remote_settings();
    }

    /// The "Check for updates on launch" switch.
    pub fn set_check_web_remote_on_launch(&mut self, on: bool) {
        self.save_setting(CHECK_ON_LAUNCH_SETTING, if on { "true" } else { "false" });
        self.show_web_remote_settings();
    }

    /// The "Include pre-releases" switch.
    pub fn set_web_remote_pre_releases(&mut self, on: bool) {
        self.save_setting(PRE_RELEASES_SETTING, if on { "true" } else { "false" });
        self.show_web_remote_settings();
    }

    /// Download, or Check for Updates once downloaded: fetches the newest
    /// release on a thread of its own and installs it if it is newer.
    pub fn fetch_web_remote(&mut self) {
        if self.network.fetching_web_remote {
            return;
        }
        let Some(folder) = self.web_files() else {
            return;
        };
        let installed = web_remote::installed_version(&folder);
        let pre_releases = self.setting_on(PRE_RELEASES_SETTING);
        self.network.fetching_web_remote = true;
        self.show_web_remote_status(if installed.is_some() {
            "Checking…"
        } else {
            "Downloading…"
        });
        let spawned = std::thread::Builder::new()
            .name("web-remote".into())
            .spawn(move || {
                let fetched = web_remote::latest_release(pre_releases).and_then(|release| {
                    if installed
                        .as_deref()
                        .is_some_and(|installed| !updates::is_newer(&release.version, installed))
                    {
                        Ok(Fetched::UpToDate)
                    } else {
                        // Only whole percents are sent to the window.
                        let mut sent = None;
                        web_remote::install(&release, &folder, |step| {
                            let percent = (bar_progress(step) * 100.0) as u32;
                            if sent != Some(percent) {
                                sent = Some(percent);
                                let _ = slint::invoke_from_event_loop(move || {
                                    with_controller(|controller| {
                                        controller.web_remote_progressed(percent as f32 / 100.0);
                                    });
                                });
                            }
                        })
                        .map(Fetched::Installed)
                    }
                });
                let _ = slint::invoke_from_event_loop(move || {
                    with_controller(|controller| controller.web_remote_fetched(fetched));
                });
            });
        if let Err(error) = spawned {
            self.network.fetching_web_remote = false;
            self.show_web_remote_status(&error.to_string());
        }
    }

    /// How far downloading and unpacking the Web Remote is, while it is.
    pub(crate) fn web_remote_progress(&self) -> Option<f32> {
        self.network.web_remote_progress
    }

    fn web_remote_progressed(&mut self, progress: f32) {
        if self.network.fetching_web_remote {
            self.network.web_remote_progress = Some(progress);
            self.show_downloads();
        }
    }

    fn web_remote_fetched(&mut self, fetched: Result<Fetched, WebRemoteError>) {
        self.network.fetching_web_remote = false;
        self.network.web_remote_progress = None;
        self.show_downloads();
        let status = match fetched {
            Ok(Fetched::UpToDate) => "Up to date.".to_owned(),
            Ok(Fetched::Installed(version)) => format!("Version {version} downloaded."),
            Err(error) => {
                tracing::warn!(%error, "couldn't fetch the Web Remote");
                fetch_problem(&error)
            }
        };
        self.show_web_remote_settings();
        self.show_web_remote_status(&status);
    }

    /// Delete…: after asking, deletes the Web Remote's files and stops
    /// hosting them.
    pub fn delete_web_remote(&mut self) {
        if self.network.fetching_web_remote || !ask_to_delete() {
            return;
        }
        let Some(folder) = self.web_files() else {
            return;
        };
        self.set_host_web_remote(false);
        if let Err(error) = web_remote::delete(&folder) {
            show_error("Couldn't delete the Web Remote", &error.to_string());
        }
        self.show_web_remote_settings();
        self.show_web_remote_status("");
    }

    /// A minute after launch, with the switch on: looks for a newer web
    /// remote, and offers it if there is one.
    pub fn check_web_remote_if_asked(&mut self) {
        let Some(installed) = self.web_remote_version() else {
            return;
        };
        if !self.setting_on_by_default(CHECK_ON_LAUNCH_SETTING) {
            return;
        }
        let pre_releases = self.setting_on(PRE_RELEASES_SETTING);
        let spawned = std::thread::Builder::new()
            .name("web-remote-check".into())
            .spawn(move || {
                let newer = web_remote::latest_release(pre_releases)
                    .ok()
                    .filter(|release| updates::is_newer(&release.version, &installed));
                if let Some(release) = newer {
                    let _ = slint::invoke_from_event_loop(move || {
                        with_controller(|controller| controller.offer_web_remote(&release));
                    });
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't check for a newer Web Remote");
        }
    }

    fn offer_web_remote(&mut self, release: &Release) {
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(format!("Web Remote {} is out", release.version))
            .set_description("Download it now?")
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Download".into(),
                "Later".into(),
            ))
            .show();
        if matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Download") {
            self.fetch_web_remote();
        }
    }

    /// Shows the Web Remote's version, size and switches.
    pub fn show_web_remote_settings(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::NetworkSettings>();
        let folder = database::web_files_folder().ok();
        let version = folder
            .as_deref()
            .and_then(web_remote::installed_version)
            .unwrap_or_default();
        let size = folder.as_deref().map(folder_size).unwrap_or(0);
        settings.set_web_size(format_size(size).into());
        let browsers = folder
            .as_deref()
            .map(web_remote::installed_browsers)
            .unwrap_or_default();
        settings.set_web_browsers(works_in(&browsers).into());
        let installed = !version.is_empty();
        settings.set_host_web(installed && self.setting_on(HOST_SETTING));
        settings.set_web_version(version.into());
        settings.set_web_busy(self.network.fetching_web_remote);
        settings.set_check_web_on_launch(
            installed && self.setting_on_by_default(CHECK_ON_LAUNCH_SETTING),
        );
        settings.set_web_pre_releases(self.setting_on(PRE_RELEASES_SETTING));
    }

    fn show_web_remote_status(&self, status: &str) {
        if let Some(ui) = self.ui.upgrade() {
            let settings = ui.global::<ui::NetworkSettings>();
            settings.set_web_status(status.into());
            settings.set_web_busy(self.network.fetching_web_remote);
        }
    }
}

/// "Works in Chrome 90+, Firefox 90+ and Safari 14.1+": the oldest
/// browsers the downloaded Web Remote says it works in. "" when it says
/// nothing.
pub(crate) fn works_in(browsers: &[(String, String)]) -> String {
    let named: Vec<String> = browsers
        .iter()
        .map(|(browser, version)| {
            let name = match browser.as_str() {
                "chrome" => "Chrome".to_owned(),
                "firefox" => "Firefox".to_owned(),
                "safari" => "Safari".to_owned(),
                "edge" => "Edge".to_owned(),
                other => other.to_owned(),
            };
            format!("{name} {version}+")
        })
        .collect();
    match named.as_slice() {
        [] => String::new(),
        [only] => format!("Works in {only}"),
        [first @ .., last] => format!("Works in {} and {last}", first.join(", ")),
    }
}

/// Where an install step puts the downloads bar: downloading fills most of
/// it, unpacking (much quicker) the rest, so it never goes back.
pub(crate) fn bar_progress(step: Progress) -> f32 {
    const DOWNLOAD_SHARE: f32 = 0.9;
    match step {
        Progress::Downloading(done) => done * DOWNLOAD_SHARE,
        Progress::Unpacking(done) => DOWNLOAD_SHARE + done * (1.0 - DOWNLOAD_SHARE),
    }
}

/// Why fetching failed, for people.
pub(crate) fn fetch_problem(error: &WebRemoteError) -> String {
    match error {
        WebRemoteError::Network(_) => "Couldn't contact GitHub.".to_owned(),
        WebRemoteError::NoRelease => "No Web Remote was found to download.".to_owned(),
        WebRemoteError::Damaged(_) => "The download wasn't a Web Remote.".to_owned(),
        WebRemoteError::Files(error) => format!("Couldn't save the Web Remote: {error}"),
    }
}

/// Asks before deleting; true when the user chose Delete.
fn ask_to_delete() -> bool {
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Delete the Web Remote?")
        .set_description("Devices can't open it until it is downloaded again.")
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            "Delete".into(),
            "Cancel".into(),
        ))
        .show();
    matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Delete")
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/web_remote.rs"]
mod tests;
