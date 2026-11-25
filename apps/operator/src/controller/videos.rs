//! Converting videos in the background (ADR-0037): videos added in the
//! editor are stored as H.264 MP4 by the `media` crate, one at a time, on
//! a background thread, while the user keeps working. A small progress bar
//! beside the output's status shows how far it is (details on hover).

use super::Controller;
use super::editor::EditorPlace;
use std::collections::VecDeque;
use std::path::PathBuf;

/// A video waiting to be converted, and where it goes.
struct Job {
    path: PathBuf,
    place: EditorPlace,
}

/// The videos being converted.
#[derive(Default)]
pub(super) struct Conversions {
    /// Waiting, in order.
    queue: VecDeque<Job>,
    /// The one converting now: its file name and progress (0.0 to 1.0).
    current: Option<(String, f32)>,
    /// Finished since the queue was last empty, and how many in all.
    done: usize,
    total: usize,
}

impl Controller {
    /// Queues videos to convert, each to go on `place`'s slide.
    pub(super) fn queue_videos(&mut self, paths: Vec<PathBuf>, place: EditorPlace) {
        for path in paths {
            self.conversions.queue.push_back(Job {
                path,
                place: place.clone(),
            });
            self.conversions.total += 1;
        }
        self.convert_next();
        self.show_conversions();
    }

    /// Starts converting the next video, unless one is converting already.
    fn convert_next(&mut self) {
        if self.conversions.current.is_some() {
            return;
        }
        let Some(job) = self.conversions.queue.pop_front() else {
            // All done: the next batch counts from one again.
            self.conversions.done = 0;
            self.conversions.total = 0;
            return;
        };
        let folder = match database::media_folder() {
            Ok(folder) => folder,
            Err(error) => {
                super::show_error("Couldn't add the video", &error.to_string());
                return;
            }
        };
        let name = job
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.conversions.current = Some((name, 0.0));
        let spawned = std::thread::Builder::new()
            .name("convert-video".into())
            .spawn(move || {
                // Its own connection: a video already made from the same
                // file is found instead of converted again.
                let database = database::default_path()
                    .and_then(|path| database::Database::open(&path))
                    .ok();
                let known = |source: &model::MediaId| {
                    database.as_ref()?.media_from_source(source).ok().flatten()
                };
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
                let result = media::import_video(&job.path, &folder, known, progress);
                let place = job.place;
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| {
                        controller.conversion_finished(place, result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.conversions.current = None;
            tracing::error!(%error, "couldn't start converting a video");
        }
    }

    fn conversion_progress(&mut self, progress: f32) {
        if let Some((_, current)) = &mut self.conversions.current {
            *current = progress;
        }
        self.show_conversions();
    }

    /// A video is converted: records it, puts it on its slide, and starts
    /// the next.
    fn conversion_finished(
        &mut self,
        place: EditorPlace,
        result: Result<model::StoredMedia, media::MediaError>,
    ) {
        let name = self
            .conversions
            .current
            .take()
            .map(|(name, _)| name)
            .unwrap_or_default();
        self.conversions.done += 1;
        match result {
            Ok(video) => {
                tracing::info!(file = video.file, "video converted");
                let recorded = self.database().map(|database| database.put_media(&video));
                match recorded {
                    Some(Err(error)) => {
                        super::show_error("Couldn't add the video", &error.to_string())
                    }
                    _ if !self.editor_put_video(&place, &video) => super::show_error(
                        "Video ready",
                        &format!(
                            "{name} is converted, but the deck it was added to isn't open in \
                             the editor any more, so it wasn't placed. Add it again."
                        ),
                    ),
                    _ => {}
                }
            }
            Err(error) => super::show_error("Couldn't add the video", &format!("{name}: {error}")),
        }
        self.convert_next();
        self.show_conversions();
    }

    /// Shows the progress bar while videos convert, with its details.
    fn show_conversions(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let conversions = &self.conversions;
        ui.set_converting(conversions.current.is_some());
        if let Some((name, progress)) = &conversions.current {
            ui.set_converting_progress(*progress);
            ui.set_converting_details(
                conversion_details(name, *progress, conversions.done, conversions.total).into(),
            );
        }
    }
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
