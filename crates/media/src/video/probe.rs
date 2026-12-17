//! What is in a video or sound file.

use crate::MediaError;
use gstreamer as gst;
use gstreamer_pbutils::prelude::DiscovererStreamInfoExt;
use std::path::Path;

/// How long reading a video's details may take before giving up.
const DISCOVER_TIMEOUT_SECONDS: u64 = 15;

/// What a video file holds, as far as storing it is concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Probe {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) duration_ms: u64,
    /// The video is H.264 already.
    pub(crate) h264: bool,
    /// Its sound: `None` for none, `Some(true)` if it is AAC already.
    pub(crate) audio: Option<bool>,
}

/// The video's size, length and codecs, from GStreamer.
pub(crate) fn probe(path: &Path) -> Result<Probe, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let uri = file_uri(path)?;
    let discoverer =
        gstreamer_pbutils::Discoverer::new(gst::ClockTime::from_seconds(DISCOVER_TIMEOUT_SECONDS))
            .map_err(|error| MediaError::Convert(error.to_string()))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
    let stream = info
        .video_streams()
        .into_iter()
        .next()
        .ok_or_else(|| MediaError::NotAVideo("it has no video".into()))?;
    let codec = |caps: Option<gst::Caps>| {
        caps.and_then(|caps| {
            caps.structure(0)
                .map(|structure| structure.name().to_string())
        })
        .unwrap_or_default()
    };
    let audio = info.audio_streams().into_iter().next().map(|audio| {
        DiscovererStreamInfoExt::caps(&audio).is_some_and(|caps| {
            caps.structure(0).is_some_and(|structure| {
                structure.name() == "audio/mpeg"
                    && structure.get::<i32>("mpegversion").ok() == Some(4)
            })
        })
    });
    Ok(Probe {
        width: stream.width(),
        height: stream.height(),
        duration_ms: info.duration().map_or(0, |duration| duration.mseconds()),
        h264: codec(DiscovererStreamInfoExt::caps(&stream)) == "video/x-h264",
        audio,
    })
}

/// What a sound file holds, as far as storing it is concerned.
pub(crate) struct AudioProbe {
    pub(crate) duration_ms: u64,
    /// The sound is AAC already: only rewritten.
    pub(crate) aac: bool,
}

/// Reads a sound file's length and codec (ADR-0012).
pub(crate) fn probe_audio(path: &Path) -> Result<AudioProbe, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let uri = file_uri(path)?;
    let discoverer =
        gstreamer_pbutils::Discoverer::new(gst::ClockTime::from_seconds(DISCOVER_TIMEOUT_SECONDS))
            .map_err(|error| MediaError::Convert(error.to_string()))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| MediaError::NotAudio(error.to_string()))?;
    let stream = info
        .audio_streams()
        .into_iter()
        .next()
        .ok_or_else(|| MediaError::NotAudio("it has no sound".into()))?;
    let aac = DiscovererStreamInfoExt::caps(&stream).is_some_and(|caps| {
        caps.structure(0).is_some_and(|structure| {
            structure.name() == "audio/mpeg" && structure.get::<i32>("mpegversion").ok() == Some(4)
        })
    });
    Ok(AudioProbe {
        duration_ms: info.duration().map_or(0, |duration| duration.mseconds()),
        aac,
    })
}

fn file_uri(path: &Path) -> Result<String, MediaError> {
    let absolute = std::path::absolute(path).map_err(|source| MediaError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    gst::glib::filename_to_uri(&absolute, None)
        .map(|uri| uri.to_string())
        .map_err(|error| MediaError::NotAVideo(error.to_string()))
}
