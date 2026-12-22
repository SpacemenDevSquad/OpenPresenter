//! Settings → Saving: autosaving (ADR-0004).
//!
//! Every few seconds (15 by default; on by default), the open playlist is
//! saved to its file if it has unsaved changes. Only a playlist that has a
//! file is autosaved: a new one that was never saved isn't, and neither is
//! one whose file's folder is gone (an external drive that isn't plugged
//! in). Nothing is said when it is skipped or fails: it is tried again at
//! the next tick, and File → Save still says what went wrong.
//!
//! The file is written on a background thread, so the window never waits.
//! Changes made while it writes keep the playlist unsaved, for the next
//! tick.

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

/// Settings key: "false" turns autosaving off (on unless turned off).
const AUTOSAVE_SETTING: &str = "save.autosave";

/// Settings key: seconds between autosaves.
const AUTOSAVE_SECONDS_SETTING: &str = "save.autosave_seconds";

/// Seconds between autosaves unless changed.
const DEFAULT_SECONDS: u32 = 15;

/// The shortest and longest times between autosaves.
const MIN_SECONDS: u32 = 5;

const MAX_SECONDS: u32 = 3600;

impl Controller {
    /// Whether autosaving is on.
    fn autosave_on(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(AUTOSAVE_SETTING).ok().flatten())
            .is_none_or(|value| value != "false")
    }

    /// Seconds between autosaves.
    fn autosave_seconds(&self) -> u32 {
        self.database()
            .and_then(|database| database.setting(AUTOSAVE_SECONDS_SETTING).ok().flatten())
            .and_then(|seconds| seconds.parse().ok())
            .map_or(DEFAULT_SECONDS, clamp_seconds)
    }

    /// Starts (or stops) the autosave timer as the settings say.
    pub(crate) fn restart_autosave(&self) {
        if !self.autosave_on() {
            self.autosave_timer.stop();
            return;
        }
        self.autosave_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(u64::from(self.autosave_seconds())),
            || {
                // Not while the controller is busy (a dialog is open): the
                // next tick tries again.
                crate::controller::try_with_controller(|controller| controller.autosave());
            },
        );
    }

    /// Shows the Saving settings.
    pub fn show_saving_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let saving_settings = ui.global::<ui::SavingSettings>();
            saving_settings.set_autosave_on(self.autosave_on());
            saving_settings.set_autosave_seconds(self.autosave_seconds().to_string().into());
        }
    }

    /// Settings → Saving → Autosave was ticked or unticked.
    pub fn set_autosave(&mut self, on: bool) {
        self.save_autosave_setting(AUTOSAVE_SETTING, if on { "true" } else { "false" });
        self.restart_autosave();
        self.show_saving_settings();
    }

    /// The seconds field was typed in (applied on Enter or when left).
    /// Something that isn't a number puts the old value back.
    pub fn set_autosave_seconds_text(&mut self, text: &str) {
        if let Ok(seconds) = text.trim().parse::<u32>() {
            self.set_autosave_seconds(seconds);
        }
        self.show_saving_settings();
    }

    /// The seconds field's arrows: a second more or less.
    pub fn step_autosave_seconds(&mut self, step: i32) {
        let seconds = self.autosave_seconds().saturating_add_signed(step);
        self.set_autosave_seconds(seconds);
        self.show_saving_settings();
    }

    fn set_autosave_seconds(&mut self, seconds: u32) {
        self.save_autosave_setting(
            AUTOSAVE_SECONDS_SETTING,
            &clamp_seconds(seconds).to_string(),
        );
        self.restart_autosave();
    }

    fn save_autosave_setting(&self, key: &str, value: &str) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(key, value)
        {
            tracing::warn!(%error, "couldn't save the autosave setting");
        }
    }

    /// A tick: saves the playlist in the background if it has unsaved
    /// changes and a file whose folder is there.
    fn autosave(&mut self) {
        if !self.unsaved || self.autosaving {
            return;
        }
        let Some(path) = self.file.clone() else {
            return; // Never saved: nowhere to autosave to.
        };
        if !path.parent().is_some_and(std::path::Path::is_dir) {
            return; // Its drive isn't plugged in (or the folder is gone).
        }
        let presentation = self.presentation.clone();
        let images = self.images_of(presentation.slides());
        // Sounds go inside (ADR-0012), read on the thread.
        let sound_files = self.sound_files(presentation.slides());
        // Its fonts too (ADR-0002), found on the thread.
        let families = model::font_families_used(presentation.slides());
        self.autosaving = true;
        let spawned = std::thread::Builder::new()
            .name("autosave".into())
            .spawn(move || {
                let sounds = crate::controller::media::sounds::read_sounds(sound_files);
                let (fonts, left_out) = crate::controller::media::fonts::fonts_to_carry(&families);
                if !left_out.is_empty() {
                    tracing::info!(fonts = ?left_out, "autosaved without fonts that can't be shared");
                }
                let attachments = presentation_file::Attachments {
                    images,
                    sounds,
                    fonts,
                };
                let result = presentation_file::save(&path, &presentation, &attachments)
                    .map_err(|error| error.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.autosaved(path, presentation, result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.autosaving = false;
            tracing::warn!(%error, "couldn't start autosaving");
        }
    }

    /// An autosave finished: if nothing changed meanwhile (the same file,
    /// the same playlist), the playlist is saved.
    fn autosaved(&mut self, path: PathBuf, saved: model::Presentation, result: Result<(), String>) {
        self.autosaving = false;
        match result {
            Ok(()) => {
                tracing::debug!(file = %path.display(), "autosaved");
                if self.file.as_deref() == Some(path.as_path()) && self.presentation == saved {
                    self.unsaved = false;
                    self.show_title();
                }
            }
            Err(error) => {
                tracing::warn!(%error, file = %path.display(), "couldn't autosave");
            }
        }
    }
}

/// `seconds`, kept between [`MIN_SECONDS`] and [`MAX_SECONDS`].
fn clamp_seconds(seconds: u32) -> u32 {
    seconds.clamp(MIN_SECONDS, MAX_SECONDS)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/saving.rs"]
mod tests;
