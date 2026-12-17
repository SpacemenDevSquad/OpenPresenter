//! Adding videos, and their poster pictures.

use crate::controller::Controller;
use crate::controller::media::videos::converting::own_database;
use crate::controller::show::drops::MediaTarget;
use model::{MediaState, StoredMedia};
use std::path::PathBuf;

impl Controller {
    /// Adds video files to `place`'s slide: each is copied into the media
    /// folder on its own thread (quick), put on the slide, then converted
    /// in the background if conversion is on.
    pub(crate) fn add_videos(
        &mut self,
        paths: Vec<PathBuf>,
        place: MediaTarget,
        kind: model::MediaKind,
    ) {
        let folder = match database::media_folder() {
            Ok(folder) => folder,
            Err(error) => {
                crate::controller::window::show_error("Couldn't add the video", &error.to_string());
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
                    // A video's poster for the editor (ADR-0011), unless it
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
                        crate::controller::with_controller(|controller| {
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
                crate::controller::window::show_error(
                    "Couldn't add the video",
                    &format!("{name}: {error}"),
                );
                return;
            }
        };
        if let Some(database) = self.database()
            && let Err(error) = database.put_media(&video)
        {
            crate::controller::window::show_error("Couldn't add the video", &error.to_string());
            return;
        }
        if let (Some(database), Some(poster)) = (self.database(), poster)
            && let Err(error) = database.set_media_poster(&video.id, &poster)
        {
            tracing::warn!(%error, "couldn't store the video's poster");
        }
        if !self.place_media(&place, &video) {
            match place {
                MediaTarget::Editor(_) => crate::controller::window::show_error(
                    "Video not placed",
                    &format!(
                        "{name} is added, but the deck it was dropped on isn't open in the \
                         editor any more, so it wasn't placed. Add it again."
                    ),
                ),
                MediaTarget::Show(_) => crate::controller::show::drops::not_placed(&name),
            }
        }
        if video.state == MediaState::Converting && !self.is_queued(&video) {
            self.conversions.names.insert(video.id.clone(), name);
            self.queue_conversion(video);
        }
    }

    /// Makes posters (ADR-0011) for videos without one, in the background
    /// (videos added before posters existed), then redraws the slides.
    pub(crate) fn make_missing_posters(&self) {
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
                    crate::controller::with_controller(|controller| {
                        controller.posters_made(posters)
                    });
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
}

/// A connection of its own, for a background thread.
/// Video `video`'s poster (ADR-0011), or `None` if it can't be made (logged).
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

pub(crate) fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
