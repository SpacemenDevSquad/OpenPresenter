//! Converting videos in the background.

use crate::controller::Controller;
use crate::ui;
use model::StoredMedia;
use protocol::Command;
use slint::ComponentHandle;
use std::collections::VecDeque;

/// The videos being converted.
#[derive(Default)]
pub(crate) struct Conversions {
    /// Waiting, in order.
    pub(crate) queue: VecDeque<StoredMedia>,
    /// The one converting now, its name for the progress details, and its
    /// progress (0.0 to 1.0).
    pub(crate) current: Option<(model::MediaId, String, f32)>,
    /// Finished since the queue was last empty, and how many in all.
    done: usize,
    pub(crate) total: usize,
    /// Display names of the files being converted, by video.
    pub(crate) names: std::collections::HashMap<model::MediaId, String>,
    /// Waiting copies of converted videos, deleted once their video isn't
    /// live (the output keeps playing the copy until then, ADR-0011).
    pub(crate) old_copies: Vec<(model::MediaId, String)>,
    /// Videos being copied in (their copies may be landing in the
    /// `converting` folder).
    pub(crate) adding: usize,
}

impl Controller {
    /// Carries on converting videos left waiting when OpenPresenter last
    /// quit (run once the output engine is connected).
    pub(crate) fn resume_conversions(&mut self) {
        // Leftovers of a crash or forced quit go first: half-written files,
        // and copies and videos the database doesn't know (ADR-0011).
        if let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) {
            let removed = media::tidy_media_folder(&folder, |id| {
                database.media(id).ok().flatten().map(|video| video.file)
            });
            if removed > 0 {
                tracing::info!(removed, "tidied the videos and sounds folders");
            }
        }
        let waiting = self
            .database()
            .and_then(|database| database.media_converting().ok())
            .unwrap_or_default();
        for video in waiting {
            if !self.is_queued(&video) {
                self.queue_conversion(video);
            }
        }
        self.make_missing_posters();
        // Nothing left waiting: no converting folder either.
        self.wipe_converting_folder();
    }

    pub(crate) fn is_queued(&self, video: &StoredMedia) -> bool {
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

    pub(crate) fn queue_conversion(&mut self, video: StoredMedia) {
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
        let max = self.max_resolution();
        let spawned = std::thread::Builder::new()
            .name("convert-video".into())
            .spawn(move || {
                let shown = std::cell::Cell::new(-1);
                let progress = |done: f32| {
                    // Only whole percents reach the window.
                    let percent = (done * 100.0) as i32;
                    if percent != shown.replace(percent) {
                        let _ = slint::invoke_from_event_loop(move || {
                            crate::controller::with_controller(|controller| {
                                controller.conversion_progress(percent as f32 / 100.0);
                            });
                        });
                    }
                };
                let result =
                    media::convert_video(&video, &folder, max, progress).map_err(|failed| *failed);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.conversion_finished(video.file, result);
                    });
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
        waiting_copy: String,
        result: Result<StoredMedia, (StoredMedia, media::MediaError)>,
    ) {
        if let Ok(video) = &result {
            self.conversions
                .old_copies
                .push((video.id.clone(), waiting_copy));
        }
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
                crate::controller::window::show_error(
                    "Couldn't convert the video",
                    &format!("{name}: {error}. It is kept as it was."),
                );
                kept
            }
        };
        self.conversions.names.remove(&video.id);
        self.record_converted(&video);
        self.delete_old_copies();
        self.convert_next();
        self.show_conversions();
    }

    /// Videos and sounds being converted or waiting to be: they stay.
    pub(crate) fn media_converting_now(&self) -> Vec<model::MediaId> {
        self.conversions
            .current
            .iter()
            .map(|(id, _, _)| id.clone())
            .chain(self.conversions.queue.iter().map(|media| media.id.clone()))
            .collect()
    }

    /// Converts a stored video or sound that waits for it (it came from an
    /// opened file), unless it is converting already.
    pub(crate) fn convert_stored(&mut self, media: StoredMedia) {
        if self.is_queued(&media) {
            return;
        }
        self.conversions
            .names
            .insert(media.id.clone(), media.name.clone());
        self.queue_conversion(media);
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
        let status = ui.global::<ui::Status>();
        status.set_converting(conversions.current.is_some());
        if let Some((_, name, progress)) = &conversions.current {
            status.set_converting_progress(*progress);
            status.set_converting_details(
                conversion_details(name, *progress, conversions.done, conversions.total).into(),
            );
        }
    }
}

pub(crate) fn own_database() -> Option<database::Database> {
    database::library_path()
        .and_then(|path| database::Database::open(&path))
        .ok()
}

/// The progress bar's hover text.
pub(crate) fn conversion_details(name: &str, progress: f32, done: usize, total: usize) -> String {
    format!(
        // Markdown (the tooltip's text): two spaces end a line.
        "Converting {name}  \nProgress: {}%  \nConverted: {done} of {total} {}",
        (progress * 100.0).round() as u32,
        if total == 1 { "video" } else { "videos" }
    )
}
