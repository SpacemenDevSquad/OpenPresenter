//! The GStreamer pipelines of the live preview.

use crate::audio::devices::device_id;
use crate::live_input::preview::error::PreviewError;
use crate::live_input::preview::{
    LivePreviewEvent, PreviewSource, level, picture_of, screen_source as platform,
};
use gstreamer::prelude::*;
use std::sync::Arc;
use {gstreamer as gst, gstreamer_app as gst_app, gstreamer_video as gst_video};

/// The preview's width in pixels (its height follows the picture's shape).
const PREVIEW_WIDTH: i32 = 320;

/// Pictures a second in the preview.
const PREVIEW_RATE: i32 = 15;

/// Makes and starts the preview's pipeline.
pub(crate) fn pipeline(
    source: &PreviewSource,
    event: Arc<dyn Fn(LivePreviewEvent) + Send + Sync>,
) -> Result<gst::Pipeline, PreviewError> {
    let pipeline = gst::Pipeline::new();
    match source {
        PreviewSource::Camera(id) => {
            let camera = find_device("Video/Source", id)?;
            // A small mode in the usual shape: left to itself, a camera may
            // pick one with a broken pixel shape (ADR-0013's fix, here for
            // a small picture).
            let mode = camera.caps().and_then(|caps| small_mode(&caps));
            let element = camera.create_element(None)?;
            let mut wanted = gst::Caps::builder("video/x-raw");
            if let Some((width, height)) = mode {
                wanted = wanted.field("width", width).field("height", height);
            }
            picture_pipeline(&pipeline, element, Some(wanted.build()), event)?;
        }
        PreviewSource::Screen {
            index,
            rect,
            pointer,
        } => {
            let element = platform::screen_source(*index, *rect, *pointer)?;
            picture_pipeline(&pipeline, element, None, event)?;
        }
        PreviewSource::Sound(id) => {
            let input = find_device("Audio/Source", id)?;
            sound_pipeline(&pipeline, input.create_element(None)?, event)?;
        }
    }
    pipeline.set_state(gst::State::Playing)?;
    Ok(pipeline)
}

/// Source → (its mode) → square pixels → 15 a second → small RGBA → the
/// editor.
fn picture_pipeline(
    pipeline: &gst::Pipeline,
    source: gst::Element,
    mode: Option<gst::Caps>,
    event: Arc<dyn Fn(LivePreviewEvent) + Send + Sync>,
) -> Result<(), PreviewError> {
    let mut elements = vec![source];
    if let Some(mode) = mode {
        elements.push(
            gst::ElementFactory::make("capsfilter")
                .property("caps", mode)
                .build()?,
        );
    }
    if let Ok(square) = gst::ElementFactory::make("capssetter")
        .property(
            "caps",
            gst::Caps::builder("video/x-raw")
                .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                .build(),
        )
        .build()
    {
        elements.push(square);
    }
    elements.push(
        gst::ElementFactory::make("queue")
            .property("max-size-buffers", 1u32)
            .property("max-size-bytes", 0u32)
            .property("max-size-time", 0u64)
            .property_from_str("leaky", "downstream")
            .build()?,
    );
    elements.push(
        gst::ElementFactory::make("videorate")
            .property("drop-only", true)
            .property("max-rate", PREVIEW_RATE)
            .build()?,
    );
    elements.push(gst::ElementFactory::make("videoscale").build()?);
    elements.push(gst::ElementFactory::make("videoconvert").build()?);
    let sink = gst_app::AppSink::builder()
        .caps(
            &gst_video::VideoCapsBuilder::new()
                .format(gst_video::VideoFormat::Rgba)
                .width(PREVIEW_WIDTH)
                .pixel_aspect_ratio(gst::Fraction::new(1, 1))
                .build(),
        )
        .sync(false)
        .max_buffers(1)
        .drop(true)
        .build();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(picture) = picture_of(&sample) {
                    event(picture);
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    elements.push(sink.upcast());
    pipeline.add_many(&elements)?;
    gst::Element::link_many(&elements)?;
    Ok(())
}

/// Sound input → mono 32-bit float at 8 kHz → how loud, about 30 times a
/// second. Never played.
fn sound_pipeline(
    pipeline: &gst::Pipeline,
    source: gst::Element,
    event: Arc<dyn Fn(LivePreviewEvent) + Send + Sync>,
) -> Result<(), PreviewError> {
    let convert = gst::ElementFactory::make("audioconvert").build()?;
    let resample = gst::ElementFactory::make("audioresample").build()?;
    let sink = gst_app::AppSink::builder()
        .caps(
            &gst::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("layout", "interleaved")
                .field("channels", 1)
                .field("rate", 8000)
                .build(),
        )
        .sync(false)
        .build();
    let mut samples: Vec<f32> = Vec::new();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let Some(map) = sample
                    .buffer()
                    .and_then(|buffer| buffer.map_readable().ok())
                else {
                    return Ok(gst::FlowSuccess::Ok);
                };
                samples.extend(
                    map.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|bytes| f32::from_le_bytes(*bytes)),
                );
                // A level for every 1/30 s of sound.
                const CHUNK: usize = 8000 / 30;
                while samples.len() >= CHUNK {
                    let chunk: Vec<f32> = samples.drain(..CHUNK).collect();
                    event(LivePreviewEvent::Level(level(&chunk)));
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let elements = [&source, &convert, &resample, sink.upcast_ref()];
    pipeline.add_many(elements)?;
    gst::Element::link_many(elements)?;
    Ok(())
}

/// The camera's smallest mode in plain memory at least as wide as the
/// preview, in a 16:9 shape if it has one (else 4:3, else any).
fn small_mode(caps: &gst::Caps) -> Option<(i32, i32)> {
    let mut modes: Vec<(i32, i32)> = caps
        .iter_with_features()
        .filter(|(structure, features)| {
            structure.name() == "video/x-raw"
                && (features.is_any() || features.contains("memory:SystemMemory"))
        })
        .filter_map(|(structure, _)| {
            Some((
                structure.get::<i32>("width").ok()?,
                structure.get::<i32>("height").ok()?,
            ))
        })
        .filter(|(width, height)| *width >= PREVIEW_WIDTH && *height > 0)
        .collect();
    modes.sort_by_key(|(width, height)| i64::from(*width) * i64::from(*height));
    let shaped = |numerator: i32, denominator: i32| {
        modes
            .iter()
            .copied()
            .find(|(width, height)| width * denominator == height * numerator)
    };
    shaped(16, 9)
        .or_else(|| shaped(4, 3))
        .or_else(|| modes.first().copied())
}

/// The device of `class` whose id is `id`.
fn find_device(class: &str, id: &str) -> Result<gst::Device, PreviewError> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    monitor.start()?;
    let device = monitor
        .devices()
        .into_iter()
        .find(|device| device_id(device) == id);
    monitor.stop();
    device.ok_or_else(|| PreviewError(format!("{id} isn't plugged in")))
}

#[cfg(test)]
#[path = "../../../tests/unit/live_input/preview/pipelines.rs"]
mod tests;
