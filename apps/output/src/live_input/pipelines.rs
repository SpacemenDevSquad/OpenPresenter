//! The GStreamer pipelines of a live input.

use crate::audio::output::device_id;
use crate::live_input::camera_modes::Mode;
use gstreamer::prelude::*;
use std::sync::{Arc, Mutex};
use {gstreamer as gst, gstreamer_app as gst_app, gstreamer_video as gst_video};

/// The device of `class` whose id is `id`, if it is plugged in.
pub(crate) fn find_device(class: &str, id: &str) -> Option<gst::Device> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    if let Err(error) = monitor.start() {
        tracing::warn!(%error, "couldn't look for the live input.s devices");
        return None;
    }
    let device = monitor
        .devices()
        .into_iter()
        .find(|device| device_id(device) == id);
    monitor.stop();
    if device.is_none() {
        tracing::info!(device = id, "a live input.s source isn't plugged in");
    }
    device
}

/// A picture source (in `mode`, for a camera) → its pixels made square →
/// scale to `size` → convert to RGBA → app sink, playing. It is scaled
/// before it is converted, so the conversion has fewer pixels to do.
pub(crate) fn picture_pipeline(
    source: gst::Element,
    mode: Option<Mode>,
    size: (u32, u32),
    valve: &Mutex<(Option<gst::Element>, bool)>,
    latest: Arc<Mutex<Option<gst::Sample>>>,
    wake: impl Fn() + Send + Sync + 'static,
) -> Option<gst::Pipeline> {
    let made = || -> anyhow::Result<gst::Pipeline> {
        let mut wanted = gst::Caps::builder("video/x-raw");
        if let Some(mode) = mode {
            wanted = wanted
                .field("width", mode.width as i32)
                .field("height", mode.height as i32)
                .field("framerate", mode.rate);
        }
        let chosen = gst::ElementFactory::make("capsfilter")
            .property("caps", wanted.build())
            .build()?;
        // Some cameras say their pixels aren't square when they are
        // (FaceTime: 1/2147483647): the scaler would squeeze the picture.
        let square = gst::ElementFactory::make("capssetter")
            .property(
                "caps",
                gst::Caps::builder("video/x-raw")
                    .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                    .build(),
            )
            .build()
            .map_err(|_| tracing::info!("no capssetter: a camera's pixel shape is trusted"))
            .ok();
        // A slow moment downstream drops a picture rather than holding up
        // the camera.
        let queue = gst::ElementFactory::make("queue")
            .property("max-size-buffers", 1u32)
            .property("max-size-bytes", 0u32)
            .property("max-size-time", 0u64)
            .property_from_str("leaky", "downstream")
            .build()?;
        // Off screen, pictures stop here (ADR-0013).
        let showing = valve.lock().map_or(true, |valve| valve.1);
        let gate = gst::ElementFactory::make("valve")
            .property("drop", !showing)
            .build()?;
        let scale = gst::ElementFactory::make("videoscale").build()?;
        let convert = gst::ElementFactory::make("videoconvert").build()?;
        // Use every core for scaling and converting where GStreamer can.
        for element in [&scale, &convert] {
            if element.has_property("n-threads") {
                element.set_property("n-threads", 0u32);
            }
        }
        let caps = gst_video::VideoCapsBuilder::new()
            .format(gst_video::VideoFormat::Rgba)
            .width(size.0.max(2) as i32)
            .height(size.1.max(2) as i32)
            .pixel_aspect_ratio(gst::Fraction::new(1, 1))
            .build();
        let sink = gst_app::AppSink::builder()
            .caps(&caps)
            // Live: show each picture as soon as it comes, never a queue.
            .sync(false)
            .max_buffers(1)
            .drop(true)
            .build();
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    if let Ok(mut latest) = latest.lock() {
                        *latest = Some(sample);
                    }
                    wake();
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let pipeline = gst::Pipeline::new();
        let mut elements = vec![&source, &chosen];
        if let Some(square) = &square {
            elements.push(square);
        }
        elements.extend([&queue, &gate, &scale, &convert, sink.upcast_ref()]);
        pipeline.add_many(elements.iter().copied())?;
        gst::Element::link_many(elements.iter().copied())?;
        pipeline.set_state(gst::State::Playing)?;
        if let Ok(mut valve) = valve.lock() {
            // Shown or hidden while it was being made: as asked now.
            gate.set_property("drop", !valve.1);
            valve.0 = Some(gate);
        }
        Ok(pipeline)
    };
    made()
        .map_err(|error| tracing::error!(%error, "couldn't show the live picture"))
        .ok()
}

/// Sound input → volume → Audio Output (or the default output), playing.
pub(crate) fn sound_pipeline(
    input: &gst::Device,
    audio_sink: Option<gst::Element>,
    volume: &Mutex<(Option<gst::Element>, f64)>,
) -> Option<gst::Pipeline> {
    let made = || -> anyhow::Result<gst::Pipeline> {
        let source = input.create_element(None)?;
        let queue = gst::ElementFactory::make("queue").build()?;
        let convert = gst::ElementFactory::make("audioconvert").build()?;
        let resample = gst::ElementFactory::make("audioresample").build()?;
        let level = volume.lock().map_or(1.0, |volume| volume.1);
        let gain = gst::ElementFactory::make("volume")
            .property("volume", level)
            .build()?;
        let sink = match audio_sink {
            Some(sink) => sink,
            None => gst::ElementFactory::make("autoaudiosink").build()?,
        };
        let pipeline = gst::Pipeline::new();
        let elements = [&source, &queue, &convert, &resample, &gain, &sink];
        pipeline.add_many(elements)?;
        gst::Element::link_many(elements)?;
        pipeline.set_state(gst::State::Playing)?;
        if let Ok(mut volume) = volume.lock() {
            gain.set_property("volume", volume.1);
            volume.0 = Some(gain);
        }
        Ok(pipeline)
    };
    made()
        .map_err(|error| tracing::error!(%error, "couldn't open the sound input"))
        .ok()
}
