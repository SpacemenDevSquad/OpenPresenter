//! The editor's small preview of a Live Input (ADR-0013): a camera's or a
//! display's picture, about 15 times a second at a small size, or how loud
//! a sound input is, so the user can tell they chose the right source.
//!
//! It opens the source itself (the output engine has its own, ADR-0013),
//! on a thread of its own, and closes it when dropped. A sound input is
//! only measured, never played. Display capture uses each system's source,
//! as the output engine does (`apps/output/src/live_input/`).

pub(crate) mod error;
pub(crate) mod pipelines;

/// Each system's display capture source (as in the output engine).
mod screen_source;

use crate::live_input::preview::error::PreviewError;
use crate::live_input::preview::pipelines::pipeline;
use gstreamer::prelude::*;
use gstreamer_video::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use {gstreamer as gst, gstreamer_video as gst_video};

/// What to preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewSource {
    /// The camera or capture card with this id.
    Camera(String),
    /// A display: where its capture source finds it, and whether the
    /// pointer shows.
    Screen {
        /// Its place in AppKit's screen list (macOS), its `HMONITOR`
        /// (Windows), or 0 (Linux).
        index: u64,
        /// Left, top, width, height, in physical pixels (Linux under X11).
        rect: (i32, i32, u32, u32),
        /// The mouse pointer shows.
        pointer: bool,
    },
    /// The sound input with this id.
    Sound(String),
}

/// What a preview gives.
#[derive(Debug, Clone)]
pub enum LivePreviewEvent {
    /// A picture: width, height and RGBA bytes (row by row, no padding).
    Picture {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// `width * height * 4` bytes.
        rgba: Vec<u8>,
    },
    /// How loud the sound is now, from 0.0 (silent) to 1.0 (as loud as
    /// it gets), about 30 times a second.
    Level(f32),
    /// The source isn't plugged in or can't be opened: nothing will come.
    Unavailable,
}

/// A running preview. Dropping it closes its source (on its thread, a
/// moment later).
pub struct LivePreview {
    stop: Arc<AtomicBool>,
}

impl LivePreview {
    /// Opens `source` on a thread of its own; `event` is called (on that
    /// thread, or GStreamer's) with each picture or sound level.
    pub fn start(
        source: PreviewSource,
        event: impl Fn(LivePreviewEvent) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        std::thread::Builder::new()
            .name("live-preview".into())
            .spawn(move || run(source, stopping, event))?;
        Ok(Self { stop })
    }
}

impl Drop for LivePreview {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run(
    source: PreviewSource,
    stop: Arc<AtomicBool>,
    event: impl Fn(LivePreviewEvent) + Send + Sync + 'static,
) {
    let event = Arc::new(event);
    let pipeline = crate::gstreamer_setup::init()
        .map_err(PreviewError::from)
        .and_then(|()| pipeline(&source, event.clone()));
    let pipeline = match pipeline {
        Ok(pipeline) => pipeline,
        Err(error) => {
            tracing::info!(%error, ?source, "no live preview");
            event(LivePreviewEvent::Unavailable);
            return;
        }
    };
    let bus = pipeline.bus();
    while !stop.load(Ordering::Relaxed) {
        let failed = bus.as_ref().and_then(|bus| {
            bus.timed_pop_filtered(
                gst::ClockTime::from_mseconds(100),
                &[gst::MessageType::Error],
            )
        });
        if let Some(message) = failed {
            if let gst::MessageView::Error(error) = message.view() {
                tracing::info!(error = %error.error(), "the live preview stopped");
            }
            event(LivePreviewEvent::Unavailable);
            break;
        }
    }
    let _ = pipeline.set_state(gst::State::Null);
}

/// A sample's picture, its rows packed (no padding).
fn picture_of(sample: &gst::Sample) -> Option<LivePreviewEvent> {
    let info = gst_video::VideoInfo::from_caps(sample.caps()?).ok()?;
    let buffer = sample.buffer()?;
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info).ok()?;
    let (width, height) = (frame.width(), frame.height());
    let stride = usize::try_from(frame.plane_stride()[0]).ok()?;
    let data = frame.plane_data(0).ok()?;
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * height as usize);
    for line in 0..height as usize {
        rgba.extend_from_slice(data.get(line * stride..line * stride + row)?);
    }
    Some(LivePreviewEvent::Picture {
        width,
        height,
        rgba,
    })
}

/// How loud `samples` are, from 0.0 to 1.0: their root mean square, on a
/// scale where -50 dB and below is silent (a quiet room's hiss) and -10 dB
/// (speaking close to the microphone) the loudest.
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_square =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    let decibels = 10.0 * mean_square.max(1e-12).log10();
    ((decibels + 50.0) / 40.0).clamp(0.0, 1.0)
}

#[cfg(test)]
#[path = "../../../tests/unit/live_input/preview.rs"]
mod tests;
