//! Adding and converting videos (ADR-0037, ADR-0038, ADR-0039).
//!
//! A video added in the editor is copied into the media folder at once and
//! put on its slide, so it can already play. With video conversion on
//! (Settings → Video, the default), the copy waits in the media folder's
//! `converting` folder while it is converted to H.264 MP4 in the
//! background, one video at a time, with a small progress bar beside the
//! output's status. When it is done, the waiting copy is deleted and the
//! output engine is told, so a live slide switches to the converted video.
//! With conversion off, the video is kept as it was added.

use super::Controller;
use super::editor::EditorPlace;
use model::{MediaState, StoredMedia};
use protocol::Command;
use std::collections::VecDeque;
use std::path::PathBuf;

/// Settings key: "false" turns video conversion off (ADR-0039).
const CONVERT_SETTING: &str = "video.convert";

/// The videos being converted.
#[derive(Default)]
pub(super) struct Conversions {
    /// Waiting, in order.
    queue: VecDeque<StoredMedia>,
    /// The one converting now, its name for the progress details, and its
    /// progress (0.0 to 1.0).
    current: Option<(model::MediaId, String, f32)>,
    /// Finished since the queue was last empty, and how many in all.
    done: usize,
    total: usize,
    /// Display names of the files being converted, by video.
    names: std::collections::HashMap<model::MediaId, String>,
}

impl Controller {
    // ---------------------------------------------------------------------
    // Settings → Video
    // ---------------------------------------------------------------------

    /// Whether videos are converted to H.264 MP4 (on unless turned off).
    pub(super) fn video_conversion(&self) -> bool {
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

    /// Shows the Video settings page's values.
    pub fn show_video_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_video_conversion(self.video_conversion());
        }
    }

    // ---------------------------------------------------------------------
    // Adding
    // ---------------------------------------------------------------------

    /// Adds video files to `place`'s slide: each is copied into the media
    /// folder on its own thread (quick), put on the slide, then converted
    /// in the background if conversion is on.
    pub(super) fn add_videos(&mut self, paths: Vec<PathBuf>, place: EditorPlace) {
        let folder = match database::media_folder() {
            Ok(folder) => folder,
            Err(error) => {
                super::show_error("Couldn't add the video", &error.to_string());
                return;
            }
        };
        let convert = self.video_conversion();
        for path in paths {
            let folder = folder.clone();
            let place = place.clone();
            let name = file_name(&path);
            let spawned = std::thread::Builder::new()
                .name("add-video".into())
                .spawn(move || {
                    let database = own_database();
                    let known = |id: &model::MediaId| database.as_ref()?.media(id).ok().flatten();
                    let result = media::add_video(&path, &folder, convert, known);
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::with_controller(|controller| {
                            controller.video_added(place, name, result);
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "couldn't start adding a video");
            }
        }
    }

    /// A video is copied: records it, puts it on its slide, and queues its
    /// conversion if it waits for one.
    fn video_added(
        &mut self,
        place: EditorPlace,
        name: String,
        result: Result<StoredMedia, media::MediaError>,
    ) {
        let video = match result {
            Ok(video) => video,
            Err(error) => {
                super::show_error("Couldn't add the video", &format!("{name}: {error}"));
                return;
            }
        };
        if let Some(database) = self.database()
            && let Err(error) = database.put_media(&video)
        {
            super::show_error("Couldn't add the video", &error.to_string());
            return;
        }
        if !self.editor_put_video(&place, &video) {
            super::show_error(
                "Video not placed",
                &format!(
                    "{name} is added, but the deck it was dropped on isn't open in the editor \
                     any more, so it wasn't placed. Add it again."
                ),
            );
        }
        if video.state == MediaState::Converting && !self.is_queued(&video) {
            self.conversions.names.insert(video.id.clone(), name);
            self.queue_conversion(video);
        }
    }

    // ---------------------------------------------------------------------
    // Converting
    // ---------------------------------------------------------------------

    /// Carries on converting videos left waiting when OpenPresenter last
    /// quit (run once the output engine is connected).
    pub(super) fn resume_conversions(&mut self) {
        let waiting = self
            .database()
            .and_then(|database| database.media_converting().ok())
            .unwrap_or_default();
        for video in waiting {
            if !self.is_queued(&video) {
                self.queue_conversion(video);
            }
        }
    }

    fn is_queued(&self, video: &StoredMedia) -> bool {
        self.conversions
            .queue
            .iter()
            .any(|queued| queued.id == video.id)
            || self
                .conversions
                .current
                .as_ref()
                .is_some_and(|(id, _, _)| *id == video.id)
    }

    fn queue_conversion(&mut self, video: StoredMedia) {
        self.conversions.queue.push_back(video);
        self.conversions.total += 1;
        self.convert_next();
        self.show_conversions();
    }

    /// Starts converting the next video, unless one is converting already.
    fn convert_next(&mut self) {
        if self.conversions.current.is_some() {
            return;
        }
        let Some(video) = self.conversions.queue.pop_front() else {
            // All done: the next batch counts from one again.
            self.conversions.done = 0;
            self.conversions.total = 0;
            return;
        };
        let Ok(folder) = database::media_folder() else {
            return;
        };
        let name = self
            .conversions
            .names
            .get(&video.id)
            .cloned()
            .unwrap_or_else(|| "a video".into());
        self.conversions.current = Some((video.id.clone(), name, 0.0));
        let spawned = std::thread::Builder::new()
            .name("convert-video".into())
            .spawn(move || {
                let shown = std::cell::Cell::new(-1);
                let progress = |done: f32| {
                    // Only whole percents reach the window.
                    let percent = (done * 100.0) as i32;
                    if percent != shown.replace(percent) {
                        let _ = slint::invoke_from_event_loop(move || {
                            crate::with_controller(|controller| {
                                controller.conversion_progress(percent as f32 / 100.0);
                            });
                        });
                    }
                };
                let result = media::convert_video(&video, &folder, progress);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| controller.conversion_finished(result));
                });
            });
        if let Err(error) = spawned {
            self.conversions.current = None;
            tracing::error!(%error, "couldn't start converting a video");
        }
    }

    fn conversion_progress(&mut self, progress: f32) {
        if let Some((_, _, current)) = &mut self.conversions.current {
            *current = progress;
        }
        self.show_conversions();
    }

    /// A video is converted (or couldn't be): records its new file, tells
    /// the output engine, and starts the next.
    fn conversion_finished(
        &mut self,
        result: Result<StoredMedia, (StoredMedia, media::MediaError)>,
    ) {
        let name = self
            .conversions
            .current
            .take()
            .map(|(_, name, _)| name)
            .unwrap_or_default();
        self.conversions.done += 1;
        let video = match result {
            Ok(video) => {
                tracing::info!(file = video.file, "video converted");
                video
            }
            Err((kept, error)) => {
                super::show_error(
                    "Couldn't convert the video",
                    &format!("{name}: {error}. It is kept as it was."),
                );
                kept
            }
        };
        self.conversions.names.remove(&video.id);
        self.record_converted(&video);
        self.convert_next();
        self.show_conversions();
    }

    /// Saves a video's new file and state, and tells the output engine. A
    /// video removed while it converted has its new file deleted instead.
    fn record_converted(&mut self, video: &StoredMedia) {
        let Some(database) = self.database() else {
            return;
        };
        if !matches!(database.media(&video.id), Ok(Some(_))) {
            if let Ok(folder) = database::media_folder() {
                let _ = std::fs::remove_file(folder.join(&video.file));
            }
            return;
        }
        if let Err(error) = database.put_media(video) {
            tracing::warn!(%error, "couldn't record the converted video");
            return;
        }
        self.link.send(Command::MediaChanged {
            media: video.id.clone(),
        });
    }

    /// Shows the progress bar while videos convert, with its details.
    fn show_conversions(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let conversions = &self.conversions;
        ui.set_converting(conversions.current.is_some());
        if let Some((_, name, progress)) = &conversions.current {
            ui.set_converting_progress(*progress);
            ui.set_converting_details(
                conversion_details(name, *progress, conversions.done, conversions.total).into(),
            );
        }
    }
}

/// A connection of its own, for a background thread.
fn own_database() -> Option<database::Database> {
    database::default_path()
        .and_then(|path| database::Database::open(&path))
        .ok()
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The progress bar's hover text.
fn conversion_details(name: &str, progress: f32, done: usize, total: usize) -> String {
    format!(
        // Markdown (the tooltip's text): two spaces end a line.
        "Converting {name}  \nProgress: {}%  \nConverted: {done} of {total} {}",
        (progress * 100.0).round() as u32,
        if total == 1 { "video" } else { "videos" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_details_say_how_far_it_is() {
        assert_eq!(
            conversion_details("Intro.mov", 0.2, 1, 2),
            "Converting Intro.mov  \nProgress: 20%  \nConverted: 1 of 2 videos"
        );
        assert_eq!(
            conversion_details("Intro.mov", 0.0, 0, 1),
            "Converting Intro.mov  \nProgress: 0%  \nConverted: 0 of 1 video"
        );
    }
}
