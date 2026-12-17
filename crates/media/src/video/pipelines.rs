//! The GStreamer pipelines that rewrite and convert.

use crate::MediaError;
use crate::video::encoders::{AUDIO_ENCODERS, VIDEO_ENCODERS};
use crate::video::max_resolution::{MaxResolution, stored_size};
use crate::video::probe::Probe;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::Path;

/// Stores a sound as AAC in M4A (ADR-0012): AAC is only rewritten, anything
/// else is converted with the computer's own AAC encoder.
pub(crate) fn audio_pipeline(aac: bool) -> Result<String, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let middle = if aac {
        "parsebin ! audio/mpeg ! aacparse".to_string()
    } else {
        let encoder = AUDIO_ENCODERS
            .iter()
            .copied()
            .find(|name| gst::ElementFactory::find(name).is_some())
            .ok_or_else(|| {
                MediaError::Convert(
                    "this computer has no AAC sound encoder OpenPresenter can use".into(),
                )
            })?;
        format!("decodebin ! audioconvert ! audioresample ! {encoder} ! aacparse")
    };
    Ok(format!(
        "filesrc name=source ! {middle} ! queue ! mp4mux name=mux faststart=true ! filesink name=sink"
    ))
}

/// Rewrites an H.264 video (and AAC sound) into MP4 as it is.
pub(crate) fn rewrite_pipeline(probe: &Probe) -> String {
    let mut description = String::from(
        "filesrc name=source ! parsebin name=parse \
         parse. ! video/x-h264 ! h264parse ! queue ! mux.",
    );
    if probe.audio.is_some() {
        description.push_str(" parse. ! audio/mpeg ! aacparse ! queue ! mux.");
    }
    description.push_str(" mp4mux name=mux faststart=true ! filesink name=sink");
    description
}

/// Converts a video to H.264 (and its sound to AAC) with the computer's
/// own encoders, shrunk to fit `max`.
pub(crate) fn convert_pipeline(probe: &Probe, max: MaxResolution) -> Result<String, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    fn first_available(names: &[&'static str]) -> Option<&'static str> {
        names
            .iter()
            .copied()
            .find(|name| gst::ElementFactory::find(name).is_some())
    }
    let video_encoder = first_available(VIDEO_ENCODERS).ok_or_else(|| {
        MediaError::Convert(
            "this computer has no H.264 video encoder OpenPresenter can use. Convert the \
             video to H.264 MP4 first, for example with HandBrake"
                .into(),
        )
    })?;
    let (width, height) = stored_size(probe.width, probe.height, max);
    let mut description = format!(
        "filesrc name=source ! decodebin name=decode \
         decode. ! queue ! videoconvert ! videoscale ! video/x-raw,width={width},height={height} \
         ! {video_encoder} ! h264parse ! queue ! mux."
    );
    if probe.audio.is_some() {
        let audio_encoder = first_available(AUDIO_ENCODERS).ok_or_else(|| {
            MediaError::Convert(
                "this computer has no AAC sound encoder OpenPresenter can use. Convert the \
                 video to H.264 MP4 first, for example with HandBrake"
                    .into(),
            )
        })?;
        description.push_str(&format!(
            " decode. ! queue ! audioconvert ! audioresample ! {audio_encoder} ! aacparse ! queue ! mux."
        ));
    }
    description.push_str(" mp4mux name=mux faststart=true ! filesink name=sink");
    Ok(description)
}

/// Runs a storing pipeline from `input` to `output`, reporting progress
/// (from the position against `duration_ms`), until it ends or fails.
pub(crate) fn run(
    description: &str,
    input: &Path,
    output: &Path,
    duration_ms: u64,
    progress: &impl Fn(f32),
) -> Result<(), MediaError> {
    let failed = |what: &dyn std::fmt::Display| MediaError::Convert(what.to_string());
    let pipeline = gst::parse::launch(description)
        .map_err(|error| failed(&error))?
        .downcast::<gst::Pipeline>()
        .map_err(|_| failed(&"not a pipeline"))?;
    let element = |name: &str| {
        pipeline
            .by_name(name)
            .ok_or_else(|| failed(&format!("the {name} is missing")))
    };
    element("source")?.set_property("location", path_text(input));
    element("sink")?.set_property("location", path_text(output));
    // No metadata (camera, location, editor) is copied: the writer keeps
    // only tags set on it, and none are.
    // A fixed creation date (instead of "now") makes the stored file, and
    // so its name, depend only on the video: adding it again finds it.
    if let Ok(setter) = element("mux")?.dynamic_cast::<gst::TagSetter>() {
        setter.set_tag_merge_mode(gst::TagMergeMode::KeepAll);
        if let Ok(date) = gst::DateTime::new(0.0, 2000, 1, 1, 0, 0, 0.0) {
            setter.add_tag::<gst::tags::DateTime>(&date, gst::TagMergeMode::Replace);
        }
    }
    pipeline
        .set_state(gst::State::Playing)
        .map_err(|error| failed(&error))?;
    let bus = pipeline
        .bus()
        .ok_or_else(|| failed(&"the pipeline has no bus"))?;
    let outcome = loop {
        if let Some(message) = bus.timed_pop(gst::ClockTime::from_mseconds(200)) {
            match message.view() {
                gst::MessageView::Eos(_) => break Ok(()),
                gst::MessageView::Error(error) => {
                    break Err(failed(&format!(
                        "{} ({})",
                        error.error(),
                        error.debug().unwrap_or_default()
                    )));
                }
                _ => {}
            }
        }
        if duration_ms > 0
            && let Some(position) = pipeline.query_position::<gst::ClockTime>()
        {
            progress((position.mseconds() as f32 / duration_ms as f32).clamp(0.0, 1.0));
        }
    };
    let _ = pipeline.set_state(gst::State::Null);
    if outcome.is_ok() {
        progress(1.0);
    }
    outcome
}

pub(crate) fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
#[path = "../../tests/unit/video/pipelines.rs"]
mod tests;
