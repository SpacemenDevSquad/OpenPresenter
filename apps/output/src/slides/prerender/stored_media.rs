//! Reading pictures, videos and sounds from the library.

use std::path::PathBuf;

/// Pictures for a renderer, read from the shared database (ADR-0009). The
/// thread opens its own connection; a picture that can't be read is left
/// off the slide (and logged by the renderer).
pub(crate) fn database_images() -> Box<dyn slide_render::ImageSource> {
    let database = database::library_path()
        .and_then(|path| database::Database::open(&path))
        .inspect(|database| {
            // The operator may be writing at that moment: wait a little.
            if let Err(error) = database.set_busy_timeout(std::time::Duration::from_secs(2)) {
                tracing::warn!(%error, "couldn't set the database's wait time");
            }
        })
        .map_err(|error| tracing::warn!(%error, "pictures can't be read from the database"))
        .ok();
    Box::new(move |id: &model::ImageId| database.as_ref()?.image(id).ok().flatten())
}

/// What plays for a moving element.
#[derive(Debug, Clone)]
pub enum FoundPiece {
    /// A video, with what the database says about it (`None` if it isn't
    /// recorded).
    Video(Option<FoundVideo>),
    /// A camera's live picture (ADR-0013): nothing to look up.
    Live,
    /// An animated GIF (ADR-0009): which picture, and its size.
    Gif {
        /// The picture.
        image: model::ImageId,
        /// Its size in pixels.
        size: (u32, u32),
    },
}

/// A picture's kind and size, read from the database (ADR-0009). The
/// thread opens its own connection.
pub(crate) fn database_image_info()
-> impl Fn(&model::ImageId) -> Option<(model::ImageKind, u32, u32)> {
    let database = database::library_path()
        .and_then(|path| database::Database::open(&path))
        .ok();
    move |id: &model::ImageId| database.as_ref()?.image_info(id).ok().flatten()
}

/// What the database says about a video.
#[derive(Debug, Clone)]
pub struct FoundVideo {
    /// Its file, `None` if missing.
    pub file: Option<PathBuf>,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// Converted yet, or kept as it was (what to say if it can't play).
    pub state: model::MediaState,
}

/// Where a video's file is in the media folder (ADR-0011), if it is there,
/// with its size and state (ADR-0011), if it is recorded and the file is there. The thread opens its own
/// connection.
pub(crate) fn database_media() -> impl Fn(&model::MediaId) -> Option<FoundVideo> {
    let database = database::library_path()
        .and_then(|path| database::Database::open(&path))
        .map_err(|error| tracing::warn!(%error, "videos can't be found in the database"))
        .ok();
    let folder = database::media_folder().ok();
    move |id: &model::MediaId| {
        let media = database.as_ref()?.media(id).ok().flatten()?;
        let file = folder.as_ref()?.join(media.file);
        if !file.is_file() {
            tracing::warn!(video = id.as_str(), "a video's file is missing");
        }
        Some(FoundVideo {
            file: file.is_file().then_some(file),
            size: (media.width, media.height),
            state: media.state,
        })
    }
}
