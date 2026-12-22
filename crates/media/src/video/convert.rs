//! Converting what computers can't all play.

use crate::MediaError;
use crate::video::max_resolution::{MaxResolution, fits};
use crate::video::media_folder::CONVERTING_FOLDER;
use crate::video::pipelines::{audio_pipeline, convert_pipeline, rewrite_pipeline, run};
use crate::video::probe::{probe, probe_audio};
use model::{MediaKind, MediaState, StoredMedia};
use std::path::Path;

/// Converts a video waiting in the `converting` folder to H.264 MP4 as
/// `videos/<name>.mp4` (ADR-0011), keeping its name; a sound to AAC as
/// `sounds/<name>.m4a` (ADR-0012; AAC is only rewritten, and `max` doesn't
/// apply). The waiting copy
/// stays: it may be playing on screen. Delete it with
/// [`remove_waiting_copy`](crate::video::media_folder::remove_waiting_copy) once it isn't (ADR-0011). A video larger than
/// `max` is shrunk to fit it (ADR-0011). `progress` is called with 0.0 to
/// 1.0. If it can't be converted, the copy is kept as it was
/// ([`MediaState::Unconvertible`]) and the error returned with it. Slow:
/// call it off the UI thread.
pub fn convert_video(
    media: &StoredMedia,
    media_folder: &Path,
    max: MaxResolution,
    progress: impl Fn(f32),
) -> Result<StoredMedia, Box<(StoredMedia, MediaError)>> {
    let waiting = media_folder.join(&media.file);
    let sound = media.kind == MediaKind::Audio;
    let kind_folder = media_folder.join(media.kind.folder());
    let name = format!(
        "{}.{}",
        media.id.as_str(),
        if sound { "m4a" } else { "mp4" }
    );
    let file = format!("{}/{name}", media.kind.folder());
    let destination = media_folder.join(&file);
    // Written under a temporary name, so a half-written file is never taken
    // for the video.
    let partial = kind_folder.join(format!(".{name}.partial"));
    let converted = (|| {
        if sound {
            let probe = probe_audio(&waiting)?;
            run(
                &audio_pipeline(probe.aac)?,
                &waiting,
                &partial,
                probe.duration_ms,
                &progress,
            )?;
            std::fs::rename(&partial, &destination).map_err(|source| MediaError::Io {
                path: destination.clone(),
                source,
            })?;
            return Ok(StoredMedia {
                duration_ms: probe_audio(&destination)?.duration_ms,
                file: file.clone(),
                state: MediaState::Converted,
                ..media.clone()
            });
        }
        let probe = probe(&waiting)?;
        let pipeline = if probe.h264 && probe.audio != Some(false) && fits(&probe, max) {
            rewrite_pipeline(&probe)
        } else {
            convert_pipeline(&probe, max)?
        };
        run(&pipeline, &waiting, &partial, probe.duration_ms, &progress)?;
        std::fs::rename(&partial, &destination).map_err(|source| MediaError::Io {
            path: destination.clone(),
            source,
        })?;
        let stored = crate::video::probe::probe(&destination)?;
        Ok(StoredMedia {
            id: media.id.clone(),
            width: stored.width,
            height: stored.height,
            duration_ms: stored.duration_ms,
            file: file.clone(),
            state: MediaState::Converted,
            name: media.name.clone(),
            kind: MediaKind::Video,
        })
    })();
    match converted {
        Ok(stored) => Ok(stored),
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            // Kept as it was, out of the waiting folder.
            let name = waiting
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let kept = if std::fs::rename(&waiting, kind_folder.join(&name)).is_ok() {
                let _ = std::fs::remove_dir(kind_folder.join(CONVERTING_FOLDER));
                format!("{}/{name}", media.kind.folder())
            } else {
                media.file.clone()
            };
            Err(Box::new((
                StoredMedia {
                    file: kept,
                    state: MediaState::Unconvertible,
                    ..media.clone()
                },
                error,
            )))
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/video/convert.rs"]
mod tests;
