//! Settings → Video.

use crate::controller::Controller;
use crate::controller::media::folders::{ask_to_purge, format_size, open_folder};
use crate::ui;
use protocol::Command;
use slint::ComponentHandle;

/// Settings key: "false" turns video conversion off (ADR-0011).
const CONVERT_SETTING: &str = "video.convert";

/// Settings keys (ADR-0011): "true" when imported videos are limited to a
/// smaller resolution than 4K, and that limit's lines (1080, 720…), kept
/// while the limit is off so turning it on again restores it.
const MAX_RESOLUTION_ON_SETTING: &str = "video.max_resolution.on";

const MAX_RESOLUTION_SETTING: &str = "video.max_resolution";

/// The limit offered first when the box is ticked: 1080p.
const DEFAULT_MAX_LINES: u32 = 1080;

/// Settings key: "true" shows the output's frame-time overlay (ADR-0011).
const DEBUG_OVERLAY_SETTING: &str = "debug.output_overlay";

impl Controller {
    /// Whether videos are converted to H.264 MP4 (on unless turned off).
    pub(crate) fn video_conversion(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(CONVERT_SETTING).ok().flatten())
            .is_none_or(|value| value != "false")
    }

    /// Settings → Video → Convert videos was ticked or unticked.
    pub fn set_video_conversion(&mut self, on: bool) {
        if let Some(database) = self.database()
            && let Err(error) =
                database.set_setting(CONVERT_SETTING, if on { "true" } else { "false" })
        {
            tracing::warn!(%error, "couldn't save the video conversion setting");
        }
        self.show_video_settings();
    }

    /// The chosen limit's lines, whether or not it is on.
    fn max_resolution_choice(&self) -> media::MaxResolution {
        self.database()
            .and_then(|database| database.setting(MAX_RESOLUTION_SETTING).ok().flatten())
            .and_then(|lines| lines.parse().ok())
            .and_then(media::MaxResolution::from_lines)
            .or_else(|| media::MaxResolution::from_lines(DEFAULT_MAX_LINES))
            .unwrap_or(media::MaxResolution::UHD)
    }

    /// Whether imported videos are limited to the chosen resolution.
    fn max_resolution_on(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(MAX_RESOLUTION_ON_SETTING).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// The largest a video is converted to (ADR-0011): the chosen limit
    /// when it is on, else 4K.
    pub(crate) fn max_resolution(&self) -> media::MaxResolution {
        if self.max_resolution_on() {
            self.max_resolution_choice()
        } else {
            media::MaxResolution::UHD
        }
    }

    /// Settings → Video → Set max imported video resolution, and its
    /// dropdown (`index` into [`media::MaxResolution::CHOICES`]). Used by
    /// conversions from the next one on.
    pub fn set_max_resolution(&mut self, on: bool, index: i32) {
        let choice = usize::try_from(index)
            .ok()
            .and_then(|index| media::MaxResolution::CHOICES.get(index).copied())
            .unwrap_or_else(|| self.max_resolution_choice());
        if let Some(database) = self.database() {
            let saved = database
                .set_setting(MAX_RESOLUTION_ON_SETTING, if on { "true" } else { "false" })
                .and_then(|()| {
                    database.set_setting(MAX_RESOLUTION_SETTING, &choice.lines().to_string())
                });
            if let Err(error) = saved {
                tracing::warn!(%error, "couldn't save the video resolution limit");
            }
        }
        self.show_video_settings();
    }

    /// Shows the Video settings page's values: the switches, and how much
    /// the video folder holds.
    pub fn show_video_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let video_settings = ui.global::<ui::VideoSettings>();
            video_settings.set_conversion(self.video_conversion());
            video_settings.set_max_on(self.max_resolution_on());
            let choice = self.max_resolution_choice();
            let index = media::MaxResolution::CHOICES
                .iter()
                .position(|known| *known == choice)
                .unwrap_or(0);
            video_settings.set_max_index(index as i32);
            let bytes = database::media_folder()
                .map(|folder| video_folder_size(&folder))
                .unwrap_or(0);
            video_settings.set_folder_size(format_size(bytes).into());
        }
        self.show_video_decoder();
    }

    /// Settings → Video → Open Video Folder: shows it in Finder (or the
    /// file manager).
    pub fn open_video_folder(&mut self) {
        open_folder(database::media_folder(), "video");
    }

    /// Settings → Video → Purge Videos… (ADR-0011): after asking, deletes
    /// the videos no library deck, prop, theme or screen uses and the
    /// operator doesn't have open. Videos aren't removed automatically,
    /// since a saved playlist may still need one; slides that used a
    /// purged video show a placeholder until it is added again.
    pub fn purge_videos(&mut self) {
        if self.conversions.current.is_some() || !self.conversions.queue.is_empty() {
            crate::controller::window::show_error(
                "Videos are converting",
                "Wait until the videos being converted are done, then purge.",
            );
            return;
        }
        if !ask_to_purge(
            "Purge unused videos?",
            "Videos that no library deck and not the open playlist use are deleted. Saved \
             playlists that use one show a placeholder until it is added again.",
        ) {
            return;
        }
        let old_copies = std::mem::take(&mut self.conversions.old_copies);
        let Some(database) = self.database() else {
            return;
        };
        let in_use = self.with_slides_in_use(|slides| model::media_used(slides.iter().copied()));
        let removed = match database.purge_videos(&in_use) {
            Ok(removed) => removed,
            Err(error) => {
                crate::controller::window::show_error(
                    "Couldn't purge the videos",
                    &error.to_string(),
                );
                return;
            }
        };
        if let Ok(folder) = database::media_folder() {
            for video in &removed {
                let _ = std::fs::remove_file(folder.join(&video.file));
            }
            // Copies of converted videos kept for the screen, and leftovers.
            for (_, file) in old_copies {
                media::remove_waiting_copy(&folder, &file);
            }
            media::tidy_media_folder(&folder, |id| {
                database.media(id).ok().flatten().map(|media| media.file)
            });
        }
        tracing::info!(videos = removed.len(), "purged unused videos");
        for video in removed {
            self.link.send(Command::MediaChanged { media: video.id });
        }
        self.show_video_settings();
    }

    /// Whether the output shows its frame-time overlay (off unless turned
    /// on).
    fn debug_overlay(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(DEBUG_OVERLAY_SETTING).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// Settings → Developer → Show frame times on the displays.
    pub fn set_debug_overlay(&mut self, on: bool) {
        if let Some(database) = self.database()
            && let Err(error) =
                database.set_setting(DEBUG_OVERLAY_SETTING, if on { "true" } else { "false" })
        {
            tracing::warn!(%error, "couldn't save the debug overlay setting");
        }
        self.send_debug_overlay();
    }

    /// Tells the output engine whether to show the overlay (after
    /// connecting, and when it changes), and shows the setting.
    pub(crate) fn send_debug_overlay(&self) {
        let on = self.debug_overlay();
        self.link.send(Command::SetDebugOverlay { on });
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::DeveloperSettings>().set_debug_overlay(on);
        }
    }
}

/// How many bytes the videos and sounds take: the media folder's own
/// files and its `converting` folder, without the pictures' and fonts'
/// folders.
fn video_folder_size(folder: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_file() => metadata.len(),
            Ok(_) if entry.file_name() == media::CONVERTING_FOLDER => {
                crate::controller::media::folders::folder_size(&entry.path())
            }
            _ => 0,
        })
        .sum()
}
