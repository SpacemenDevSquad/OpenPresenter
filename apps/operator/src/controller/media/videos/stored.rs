//! The videos in the library: unpacking them, and deleting old copies.

use crate::controller::Controller;
use crate::controller::media::folders::carried_file;
use model::MediaState;
use protocol::Command;
use std::path::PathBuf;

impl Controller {
    /// Deletes the waiting copies of converted videos that aren't live now
    /// (ADR-0011) or open in the Playback window (ADR-0011). A live one keeps
    /// playing from its copy until its slide leaves the screen; this runs
    /// again whenever the live slide changes and when the Playback window
    /// closes.
    pub(crate) fn delete_old_copies(&mut self) {
        if self.conversions.old_copies.is_empty() {
            self.wipe_converting_folder();
            return;
        }
        let mut keep = self.live_videos();
        // The Playback window may be playing it (ADR-0011).
        keep.extend(self.playback_held_video().cloned());
        let Ok(folder) = database::media_folder() else {
            return;
        };
        self.conversions.old_copies.retain(|(id, file)| {
            if keep.contains(id) {
                return true;
            }
            media::remove_waiting_copy(&folder, file);
            false
        });
        self.wipe_converting_folder();
    }

    /// Removes the `videos` and `sounds` folders' `converting` folders with
    /// everything in them (stray files too, such as Finder's `.DS_Store`) once nothing
    /// needs it: no video being added, waiting, converting, or kept
    /// playing from its copy.
    pub(crate) fn wipe_converting_folder(&self) {
        let conversions = &self.conversions;
        let idle = conversions.adding == 0
            && conversions.current.is_none()
            && conversions.queue.is_empty()
            && conversions.old_copies.is_empty();
        if !idle {
            return;
        }
        let Ok(folder) = database::media_folder() else {
            return;
        };
        for kind in [model::MediaKind::Video, model::MediaKind::Audio] {
            let converting = folder.join(kind.folder()).join(media::CONVERTING_FOLDER);
            if converting.exists() {
                match std::fs::remove_dir_all(&converting) {
                    Ok(()) => tracing::info!("removed an empty converting folder"),
                    Err(error) => tracing::warn!(%error, "couldn't remove a converting folder"),
                }
            }
        }
    }

    /// The names of the videos `slides` use whose file isn't in the videos'
    /// folder (purged, or never recorded), to warn about before exporting.
    pub(crate) fn missing_videos<'a>(
        &self,
        slides: impl IntoIterator<Item = &'a model::Slide>,
    ) -> Vec<String> {
        let Ok(folder) = database::media_folder() else {
            return Vec::new();
        };
        model::videos_used(slides)
            .into_iter()
            .filter_map(|id| {
                let stored = self
                    .database()
                    .and_then(|database| database.media(&id).ok().flatten());
                match stored {
                    Some(stored) if folder.join(&stored.file).is_file() => None,
                    Some(stored) if !stored.name.is_empty() => Some(stored.name),
                    Some(stored) => Some(stored.file),
                    None => Some(format!("a video ({})", &id.as_str()[..8])),
                }
            })
            .collect()
    }

    /// The videos `slides` use, each with its file, for exporting a
    /// library or a bundle. Videos whose file is missing are left out
    /// (logged). Sounds travel inside files instead (ADR-0012).
    pub(crate) fn library_videos<'a>(
        &self,
        slides: impl IntoIterator<Item = &'a model::Slide>,
    ) -> Vec<(presentation_file::PackedVideo, PathBuf)> {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return Vec::new();
        };
        model::media_used(slides)
            .into_iter()
            .filter_map(|id| {
                let media = database
                    .media(&id)
                    .ok()
                    .flatten()
                    .filter(|media| media.kind == model::MediaKind::Video)?;
                let file = folder.join(&media.file);
                if !file.is_file() {
                    tracing::warn!(file = media.file, "a video to export isn't there");
                    return None;
                }
                let poster = database.media_poster(&id).ok().flatten();
                Some((presentation_file::PackedVideo { media, poster }, file))
            })
            .collect()
    }

    /// Copies the videos of an imported library or an opened bundle
    /// (ADR-0004) into the videos' folder in the background, one at a time;
    /// those already there are skipped.
    pub(crate) fn unpack_videos<T: Send + 'static>(
        &mut self,
        file: presentation_file::PackedFile<T>,
    ) {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return;
        };
        let wanted: Vec<usize> = file
            .videos
            .iter()
            .enumerate()
            .filter(|(_, packed)| {
                let stored = database.media(&packed.media.id).ok().flatten();
                stored.is_none_or(|stored| !folder.join(stored.file).is_file())
            })
            .map(|(index, _)| index)
            .collect();
        if wanted.is_empty() {
            return;
        }
        // Copies may land in the converting folder: it stays meanwhile.
        self.conversions.adding += 1;
        let spawned = std::thread::Builder::new()
            .name("import-videos".into())
            .spawn(move || {
                for index in wanted {
                    let mut packed = file.videos[index].clone();
                    let result = match carried_file(&packed.media) {
                        Some(place) => {
                            packed.media.file = place;
                            file.copy_video(index, &folder.join(&packed.media.file))
                                .map_err(|error| error.to_string())
                        }
                        None => Err("it has no file name".to_string()),
                    };
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::controller::with_controller(|controller| {
                            controller.library_video_unpacked(packed, result);
                        });
                    });
                }
                let _ = slint::invoke_from_event_loop(|| {
                    crate::controller::with_controller(|controller| {
                        controller.conversions.adding =
                            controller.conversions.adding.saturating_sub(1);
                        controller.wipe_converting_folder();
                        // The videos' folder grew: Settings → Media
                        // shows its new size.
                        controller.show_video_settings();
                    });
                });
            });
        if let Err(error) = spawned {
            self.conversions.adding = self.conversions.adding.saturating_sub(1);
            tracing::warn!(%error, "couldn't start copying the library's videos");
        }
    }

    /// An imported library's video is in the videos' folder: recorded, with
    /// its poster, and shown where it is used. One still waiting to be
    /// converted is converted now.
    fn library_video_unpacked(
        &mut self,
        packed: presentation_file::PackedVideo,
        result: Result<(), String>,
    ) {
        let presentation_file::PackedVideo { media, poster } = packed;
        if let Err(error) = result {
            crate::controller::window::show_error(
                "Couldn't import a video",
                &format!("{}: {error}", media.name),
            );
            return;
        }
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.put_media(&media) {
            tracing::warn!(%error, "couldn't record an imported video");
            return;
        }
        if let Some(poster) = &poster
            && let Err(error) = database.set_media_poster(&media.id, poster)
        {
            tracing::warn!(%error, "couldn't store an imported video's poster");
        }
        tracing::info!(file = media.file, "imported a video");
        self.show_video_settings();
        self.link.send(Command::MediaChanged {
            media: media.id.clone(),
        });
        if media.state == MediaState::Converting && !self.is_queued(&media) {
            self.conversions
                .names
                .insert(media.id.clone(), media.name.clone());
            self.queue_conversion(media);
        }
        self.show_grid();
        self.editor_refresh();
    }

    /// Quitting: the output engine closes too, so converted videos' copies
    /// kept for the screen go now, and the `converting` folder with them
    /// if nothing else waits there. (A conversion cut short keeps its copy:
    /// it starts again next time.)
    pub(crate) fn delete_copies_on_quit(&mut self) {
        if let Ok(folder) = database::media_folder() {
            for (_, file) in self.conversions.old_copies.drain(..) {
                media::remove_waiting_copy(&folder, &file);
            }
        }
        self.wipe_converting_folder();
    }

    /// The videos on screen now: on the live slide, or on a display's
    /// screen while a slide is live.
    fn live_videos(&self) -> Vec<model::MediaId> {
        let Some(index) = self.live.slide else {
            return Vec::new();
        };
        let mut slides: Vec<&model::Slide> =
            self.presentation.slides().nth(index).into_iter().collect();
        slides.extend(
            self.display_screens
                .iter()
                .map(|chosen| &chosen.screen.slide),
        );
        model::media_used(slides)
    }
}
