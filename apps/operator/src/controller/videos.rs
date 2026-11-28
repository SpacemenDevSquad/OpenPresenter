//! Adding and converting videos (ADR-0037, ADR-0038, ADR-0039).
//!
//! A video added in the editor is copied into the media folder at once and
//! put on its slide, so it can already play. With video conversion on
//! (Settings → Video, the default), the copy waits in the media folder's
//! `converting` folder while it is converted to H.264 MP4 in the
//! background, one video at a time, with a small progress bar beside the
//! output's status. When it is done, the output engine is told. A live
//! video keeps playing its copy until its slide leaves the screen; the
//! copy is deleted then (ADR-0040). With conversion off, the video is kept
//! as it was added. Videos are never removed automatically (a saved
//! playlist may need one): Settings → Video shows the folder's size, opens
//! it, and purges it.

use super::Controller;
use super::show_drops::MediaTarget;
use model::{MediaState, StoredMedia};
use protocol::Command;
use std::collections::VecDeque;
use std::path::PathBuf;

/// Settings key: "false" turns video conversion off (ADR-0039).
const CONVERT_SETTING: &str = "video.convert";

/// Settings keys (ADR-0048): "true" when imported videos are limited to a
/// smaller resolution than 4K, and that limit's lines (1080, 720…), kept
/// while the limit is off so turning it on again restores it.
const MAX_RESOLUTION_ON_SETTING: &str = "video.max_resolution.on";
const MAX_RESOLUTION_SETTING: &str = "video.max_resolution";

/// The limit offered first when the box is ticked: 1080p.
const DEFAULT_MAX_LINES: u32 = 1080;

/// Settings key: "true" shows the output's frame-time overlay (ADR-0040).
const DEBUG_OVERLAY_SETTING: &str = "debug.output_overlay";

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
    /// Waiting copies of converted videos, deleted once their video isn't
    /// live (the output keeps playing the copy until then, ADR-0040).
    old_copies: Vec<(model::MediaId, String)>,
    /// Videos being copied in (their copies may be landing in the
    /// `converting` folder).
    adding: usize,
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

    /// The largest a video is converted to (ADR-0048): the chosen limit
    /// when it is on, else 4K.
    fn max_resolution(&self) -> media::MaxResolution {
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
            ui.set_video_conversion(self.video_conversion());
            ui.set_video_max_on(self.max_resolution_on());
            let choice = self.max_resolution_choice();
            let index = media::MaxResolution::CHOICES
                .iter()
                .position(|known| *known == choice)
                .unwrap_or(0);
            ui.set_video_max_index(index as i32);
            let bytes = database::media_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            ui.set_video_folder_size(format_size(bytes).into());
        }
    }

    /// Settings → Video → Open Video Folder: shows it in Finder (or the
    /// file manager).
    pub fn open_video_folder(&mut self) {
        let opened = database::media_folder()
            .map_err(|error| error.to_string())
            .and_then(|folder| {
                std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
                super::powerpoint::open_link(&folder.to_string_lossy())
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = opened {
            super::show_error("Couldn't open the video folder", &error);
        }
    }

    /// Settings → Video → Purge Videos… (ADR-0040): after asking, deletes
    /// every video. Videos aren't removed automatically, since a saved
    /// playlist may still need one; slides that used a purged video show a
    /// placeholder until it is added again.
    pub fn purge_videos(&mut self) {
        if self.conversions.current.is_some() || !self.conversions.queue.is_empty() {
            super::show_error(
                "Videos are converting",
                "Wait until the videos being converted are done, then purge.",
            );
            return;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Purge all videos?")
            .set_description(
                "Every video in OpenPresenter's video folder is deleted. Slides, decks and saved \
                 playlists that use one show a placeholder until it is added again.",
            )
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Purge".into(),
                "Cancel".into(),
            ))
            .show();
        if !matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Purge") {
            return;
        }
        let removed = match self.database().map(database::Database::clear_media) {
            Some(Ok(removed)) => removed,
            Some(Err(error)) => {
                super::show_error("Couldn't purge the videos", &error.to_string());
                return;
            }
            None => return,
        };
        if let Ok(folder) = database::media_folder() {
            // Everything in the folder: recorded videos, waiting copies and
            // leftovers alike.
            if let Ok(entries) = std::fs::read_dir(&folder) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let _ = if path.is_dir() {
                        std::fs::remove_dir_all(&path)
                    } else {
                        std::fs::remove_file(&path)
                    };
                }
            }
        }
        self.conversions.old_copies.clear();
        tracing::info!(videos = removed.len(), "purged the video folder");
        for (id, _) in removed {
            self.link.send(Command::MediaChanged { media: id });
        }
        self.show_video_settings();
    }

    // ---------------------------------------------------------------------
    // Settings → Debug
    // ---------------------------------------------------------------------

    /// Whether the output shows its frame-time overlay (off unless turned
    /// on).
    fn debug_overlay(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(DEBUG_OVERLAY_SETTING).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// Settings → Debug → Show frame times on the displays.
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
    pub(super) fn send_debug_overlay(&self) {
        let on = self.debug_overlay();
        self.link.send(Command::SetDebugOverlay { on });
        if let Some(ui) = self.ui.upgrade() {
            ui.set_debug_overlay(on);
        }
    }

    // ---------------------------------------------------------------------
    // Adding
    // ---------------------------------------------------------------------

    /// Adds video files to `place`'s slide: each is copied into the media
    /// folder on its own thread (quick), put on the slide, then converted
    /// in the background if conversion is on.
    pub(super) fn add_videos(
        &mut self,
        paths: Vec<PathBuf>,
        place: MediaTarget,
        kind: model::MediaKind,
    ) {
        let folder = match database::media_folder() {
            Ok(folder) => folder,
            Err(error) => {
                super::show_error("Couldn't add the video", &error.to_string());
                return;
            }
        };
        let convert = self.video_conversion();
        for path in paths {
            self.conversions.adding += 1;
            let folder = folder.clone();
            let place = place.clone();
            let name = file_name(&path);
            let spawned = std::thread::Builder::new()
                .name("add-video".into())
                .spawn(move || {
                    let database = own_database();
                    let known = |id: &model::MediaId| database.as_ref()?.media(id).ok().flatten();
                    let result = match kind {
                        model::MediaKind::Video => media::add_video(&path, &folder, convert, known),
                        model::MediaKind::Audio => media::add_audio(&path, &folder, convert, known),
                    };
                    // A video's poster for the editor (ADR-0044), unless it
                    // has one from being added before. Sounds have none.
                    let poster = result
                        .as_ref()
                        .ok()
                        .filter(|_| kind == model::MediaKind::Video)
                        .and_then(|video| {
                            let has_one = database
                                .as_ref()
                                .and_then(|database| {
                                    database.media_poster(&video.id).ok().flatten()
                                })
                                .is_some();
                            (!has_one).then(|| make_poster(&folder, video)).flatten()
                        });
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::with_controller(|controller| {
                            controller.video_added(place, name, result, poster);
                        });
                    });
                });
            if let Err(error) = spawned {
                self.conversions.adding -= 1;
                tracing::error!(%error, "couldn't start adding a video");
            }
        }
    }

    /// A video is copied: records it, puts it on its slide, and queues its
    /// conversion if it waits for one.
    fn video_added(
        &mut self,
        place: MediaTarget,
        name: String,
        result: Result<StoredMedia, media::MediaError>,
        poster: Option<model::StoredImage>,
    ) {
        self.conversions.adding = self.conversions.adding.saturating_sub(1);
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
        if let (Some(database), Some(poster)) = (self.database(), poster)
            && let Err(error) = database.set_media_poster(&video.id, &poster)
        {
            tracing::warn!(%error, "couldn't store the video's poster");
        }
        if !self.place_media(&place, &video) {
            match place {
                MediaTarget::Editor(_) => super::show_error(
                    "Video not placed",
                    &format!(
                        "{name} is added, but the deck it was dropped on isn't open in the \
                         editor any more, so it wasn't placed. Add it again."
                    ),
                ),
                MediaTarget::Show(_) => super::show_drops::not_placed(&name),
            }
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
        // Leftovers of a crash or forced quit go first: half-written files,
        // and copies and videos the database doesn't know (ADR-0040).
        if let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) {
            let removed = media::tidy_media_folder(&folder, |id| {
                database.media(id).ok().flatten().map(|video| video.file)
            });
            if removed > 0 {
                tracing::info!(removed, "tidied the video folder");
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

    /// Makes posters (ADR-0044) for videos without one, in the background
    /// (videos added before posters existed), then redraws the slides.
    fn make_missing_posters(&self) {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return;
        };
        let videos = database.media_without_poster().unwrap_or_default();
        if videos.is_empty() {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("video-posters".into())
            .spawn(move || {
                let posters: Vec<(model::MediaId, model::StoredImage)> = videos
                    .iter()
                    .filter_map(|video| Some((video.id.clone(), make_poster(&folder, video)?)))
                    .collect();
                if posters.is_empty() {
                    return;
                }
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| controller.posters_made(posters));
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't start making video posters");
        }
    }

    /// Stores posters made in the background and redraws the slides.
    fn posters_made(&mut self, posters: Vec<(model::MediaId, model::StoredImage)>) {
        let Some(database) = self.database() else {
            return;
        };
        for (id, poster) in &posters {
            if let Err(error) = database.set_media_poster(id, poster) {
                tracing::warn!(%error, "couldn't store a video's poster");
            }
        }
        tracing::info!(posters = posters.len(), "made posters for videos");
        self.show_grid();
        self.editor_refresh();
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
                            crate::with_controller(|controller| {
                                controller.conversion_progress(percent as f32 / 100.0);
                            });
                        });
                    }
                };
                let result =
                    media::convert_video(&video, &folder, max, progress).map_err(|failed| *failed);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| {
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
                super::show_error(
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

    /// Deletes the waiting copies of converted videos that aren't live now
    /// (ADR-0040) or open in the Playback window (ADR-0042). A live one keeps
    /// playing from its copy until its slide leaves the screen; this runs
    /// again whenever the live slide changes and when the Playback window
    /// closes.
    pub(super) fn delete_old_copies(&mut self) {
        if self.conversions.old_copies.is_empty() {
            self.wipe_converting_folder();
            return;
        }
        let mut keep = self.live_videos();
        // The Playback window may be playing it (ADR-0042).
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

    /// Removes the media folder's `converting` folder with everything in
    /// it (stray files too, such as Finder's `.DS_Store`) once nothing
    /// needs it: no video being added, waiting, converting, or kept
    /// playing from its copy.
    fn wipe_converting_folder(&self) {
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
        let converting = folder.join(media::CONVERTING_FOLDER);
        if converting.exists() {
            match std::fs::remove_dir_all(&converting) {
                Ok(()) => tracing::info!("removed the empty converting folder"),
                Err(error) => tracing::warn!(%error, "couldn't remove the converting folder"),
            }
        }
    }

    // ---------------------------------------------------------------------
    // Videos in library files (ADR-0050)
    // ---------------------------------------------------------------------

    /// The names of the videos `slides` use whose file isn't in the video
    /// folder (purged, or never recorded), to warn about before exporting.
    pub(super) fn missing_videos<'a>(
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

    /// Videos and sounds being converted or waiting to be: they stay.
    pub(super) fn media_converting_now(&self) -> Vec<model::MediaId> {
        self.conversions
            .current
            .iter()
            .map(|(id, _, _)| id.clone())
            .chain(self.conversions.queue.iter().map(|media| media.id.clone()))
            .collect()
    }

    /// Converts a stored video or sound that waits for it (it came from an
    /// opened file), unless it is converting already.
    pub(super) fn convert_stored(&mut self, media: StoredMedia) {
        if self.is_queued(&media) {
            return;
        }
        self.conversions
            .names
            .insert(media.id.clone(), media.name.clone());
        self.queue_conversion(media);
    }

    /// The videos `slides` use, each with its file, for exporting a
    /// library or a bundle. Videos whose file is missing are left out
    /// (logged). Sounds travel inside files instead (ADR-0056).
    pub(super) fn library_videos<'a>(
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
    /// (ADR-0052) into the video folder in the background, one at a time;
    /// those already there are skipped.
    pub(super) fn unpack_videos<T: Send + 'static>(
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
                    let packed = file.videos[index].clone();
                    let result = file
                        .copy_video(index, &folder.join(&packed.media.file))
                        .map_err(|error| error.to_string());
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::with_controller(|controller| {
                            controller.library_video_unpacked(packed, result);
                        });
                    });
                }
                let _ = slint::invoke_from_event_loop(|| {
                    crate::with_controller(|controller| {
                        controller.conversions.adding =
                            controller.conversions.adding.saturating_sub(1);
                        controller.wipe_converting_folder();
                        // The video folder grew: Settings → Video shows
                        // its new size.
                        controller.show_video_settings();
                    });
                });
            });
        if let Err(error) = spawned {
            self.conversions.adding = self.conversions.adding.saturating_sub(1);
            tracing::warn!(%error, "couldn't start copying the library's videos");
        }
    }

    /// An imported library's video is in the video folder: recorded, with
    /// its poster, and shown where it is used. One still waiting to be
    /// converted is converted now.
    fn library_video_unpacked(
        &mut self,
        packed: presentation_file::PackedVideo,
        result: Result<(), String>,
    ) {
        let presentation_file::PackedVideo { media, poster } = packed;
        if let Err(error) = result {
            super::show_error(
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
    pub(super) fn delete_copies_on_quit(&mut self) {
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

/// How many bytes the files in `folder` (and its folders) take.
fn folder_size(folder: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => folder_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

/// A size for people: "0 bytes", "820 KB", "1.4 GB".
pub(super) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut size = bytes as f64 / 1000.0;
    let mut unit = 0;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if size < 10.0 {
        format!("{size:.1} {}", UNITS[unit])
    } else {
        format!("{size:.0} {}", UNITS[unit])
    }
}

/// A connection of its own, for a background thread.
/// Video `video`'s poster (ADR-0044), or `None` if it can't be made (logged).
fn make_poster(folder: &std::path::Path, video: &StoredMedia) -> Option<model::StoredImage> {
    media::video_poster(
        &folder.join(&video.file),
        video.width,
        video.height,
        video.duration_ms,
    )
    .map_err(|error| tracing::warn!(%error, file = video.file, "couldn't make a video's poster"))
    .ok()
}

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
    fn sizes_read_like_a_file_manager() {
        assert_eq!(format_size(0), "0 bytes");
        assert_eq!(format_size(820_000), "820 KB");
        assert_eq!(format_size(1_400_000_000), "1.4 GB");
        assert_eq!(format_size(942_181_344), "942 MB");
    }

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
