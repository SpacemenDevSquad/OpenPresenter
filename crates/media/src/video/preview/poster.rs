//! A picture from a video.

use crate::MediaError;
use crate::video::preview::frame_of;
use gstreamer::prelude::*;
use std::path::Path;
use {gstreamer as gst, gstreamer_app as gst_app, gstreamer_video as gst_video};

/// The largest a video's poster is (ADR-0011): enough for the editor and
/// thumbnails, small in the database.
const POSTER_SIZE: (u32, u32) = (640, 360);

/// Where the poster is taken: 1 second in (past a black first picture),
/// or halfway through a shorter video.
const POSTER_AT_MS: u64 = 1000;

/// How long reading the poster's picture may take.
const POSTER_TIMEOUT_SECONDS: u64 = 15;

/// Makes a video's **poster** (ADR-0011): its picture 1 second in, shrunk
/// to at most 640 × 360 and stored as WebP like any picture. `width`,
/// `height` and `duration_ms` are the video's ([`model::StoredMedia`]).
/// Reads the file: call it off the UI thread.
pub fn video_poster(
    path: &Path,
    width: u32,
    height: u32,
    duration_ms: u64,
) -> Result<model::StoredImage, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let uri = gst::glib::filename_to_uri(path, None)
        .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
    let (poster_width, poster_height) = fit(width, height, POSTER_SIZE);
    let sink = gst_app::AppSink::builder()
        .caps(
            &gst_video::VideoCapsBuilder::new()
                .format(gst_video::VideoFormat::Rgba)
                .width(poster_width as i32)
                .height(poster_height as i32)
                .pixel_aspect_ratio(gst::Fraction::new(1, 1))
                .build(),
        )
        .build();
    let pipeline = gst::ElementFactory::make("playbin")
        .property("uri", uri.as_str())
        .property("video-sink", &sink)
        .build()
        .map_err(|error| MediaError::Convert(error.to_string()))?;
    // Pictures only: no sound is decoded.
    pipeline.set_property_from_str("flags", "video");
    let picture = (|| {
        let wait = || {
            pipeline
                .state(gst::ClockTime::from_seconds(POSTER_TIMEOUT_SECONDS))
                .0
                .map_err(|error| MediaError::NotAVideo(error.to_string()))
        };
        pipeline
            .set_state(gst::State::Paused)
            .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
        wait()?;
        let at = if duration_ms > 0 {
            POSTER_AT_MS.min(duration_ms / 2)
        } else {
            0
        };
        if at > 0 {
            pipeline
                .seek_simple(
                    gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
                    gst::ClockTime::from_mseconds(at),
                )
                .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
            wait()?;
        }
        let sample = sink
            .try_pull_preroll(gst::ClockTime::from_seconds(POSTER_TIMEOUT_SECONDS))
            .ok_or_else(|| MediaError::NotAVideo("no picture could be read".into()))?;
        frame_of(&sample).ok_or_else(|| MediaError::NotAVideo("no picture could be read".into()))
    })();
    let _ = pipeline.set_state(gst::State::Null);
    let picture = picture?;
    crate::import_rgba(picture.width, picture.height, picture.rgba)
}

/// `width` x `height` shrunk to fit in `largest` (never enlarged), in even
/// pixels.
fn fit(width: u32, height: u32, largest: (u32, u32)) -> (u32, u32) {
    if width == 0 || height == 0 {
        return largest;
    }
    let scale = (largest.0 as f64 / width as f64)
        .min(largest.1 as f64 / height as f64)
        .min(1.0);
    let even = |size: f64| ((size / 2.0).round() as u32).max(1) * 2;
    (even(width as f64 * scale), even(height as f64 * scale))
}

#[cfg(test)]
#[path = "../../../tests/unit/video/preview/poster.rs"]
mod tests;
