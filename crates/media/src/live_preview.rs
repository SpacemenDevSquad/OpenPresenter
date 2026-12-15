//! The editor's small preview of a Live Input (ADR-0079): a camera's or a
//! display's picture, about 15 times a second at a small size, or how loud
//! a sound input is, so the user can tell they chose the right source.
//!
//! It opens the source itself (the output engine has its own, ADR-0078),
//! on a thread of its own, and closes it when dropped. A sound input is
//! only measured, never played. Display capture uses each system's source,
//! as the output engine does (`apps/output/src/live.rs`).

use crate::audio::device_id;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The preview's width in pixels (its height follows the picture's shape).
const PREVIEW_WIDTH: i32 = 320;

/// Pictures a second in the preview.
const PREVIEW_RATE: i32 = 15;

/// Why a preview couldn't start (logged; the editor is told it is
/// unavailable).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PreviewError(String);

impl From<gst::glib::BoolError> for PreviewError {
    fn from(error: gst::glib::BoolError) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::glib::Error> for PreviewError {
    fn from(error: gst::glib::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::StateChangeError> for PreviewError {
    fn from(error: gst::StateChangeError) -> Self {
        Self(error.to_string())
    }
}

impl From<std::num::TryFromIntError> for PreviewError {
    fn from(error: std::num::TryFromIntError) -> Self {
        Self(error.to_string())
    }
}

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

/// Makes and starts the preview's pipeline.
fn pipeline(
    source: &PreviewSource,
    event: Arc<dyn Fn(LivePreviewEvent) + Send + Sync>,
) -> Result<gst::Pipeline, PreviewError> {
    let pipeline = gst::Pipeline::new();
    match source {
        PreviewSource::Camera(id) => {
            let camera = find_device("Video/Source", id)?;
            // A small mode in the usual shape: left to itself, a camera may
            // pick one with a broken pixel shape (ADR-0078's fix, here for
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

/// Each system's display capture source (as in the output engine).
mod platform {
    use super::PreviewError;
    use gstreamer as gst;

    #[cfg(target_os = "macos")]
    pub fn screen_source(
        index: u64,
        _rect: (i32, i32, u32, u32),
        pointer: bool,
    ) -> Result<gst::Element, PreviewError> {
        Ok(gst::ElementFactory::make("avfvideosrc")
            .property("capture-screen", true)
            .property("capture-screen-cursor", pointer)
            .property("device-index", i32::try_from(index)?)
            .build()?)
    }

    #[cfg(target_os = "windows")]
    pub fn screen_source(
        index: u64,
        _rect: (i32, i32, u32, u32),
        pointer: bool,
    ) -> Result<gst::Element, PreviewError> {
        Ok(gst::ElementFactory::make("d3d11screencapturesrc")
            .property("monitor-handle", index)
            .property("show-cursor", pointer)
            .build()?)
    }

    #[cfg(target_os = "linux")]
    pub fn screen_source(
        _index: u64,
        rect: (i32, i32, u32, u32),
        pointer: bool,
    ) -> Result<gst::Element, PreviewError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return Err(PreviewError(
                "Wayland doesn't let apps capture a display".into(),
            ));
        }
        let (left, top, width, height) = rect;
        let (left, top) = (u32::try_from(left)?, u32::try_from(top)?);
        Ok(gst::ElementFactory::make("ximagesrc")
            .property("startx", left)
            .property("starty", top)
            .property("endx", left + width.saturating_sub(1))
            .property("endy", top + height.saturating_sub(1))
            .property("show-pointer", pointer)
            .property("use-damage", false)
            .build()?)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    pub fn screen_source(
        _index: u64,
        _rect: (i32, i32, u32, u32),
        _pointer: bool,
    ) -> Result<gst::Element, PreviewError> {
        Err(PreviewError("no display capture on this system".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_run_from_silent_to_loud() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&[0.0; 100]), 0.0);
        assert!((level(&[1.0; 100]) - 1.0).abs() < 1e-6);
        let quiet = level(&[0.01; 100]);
        assert!((quiet - 0.25).abs() < 1e-3, "-40 dB: {quiet}");
        assert_eq!(level(&[0.002; 100]), 0.0, "-54 dB: a quiet room");
    }

    #[test]
    fn the_preview_mode_is_small_and_16_by_9() {
        if crate::gstreamer_setup::init().is_err() {
            return;
        }
        let caps: gst::Caps = "video/x-raw, width=1552, height=1552; \
             video/x-raw, width=640, height=480; \
             video/x-raw, width=1920, height=1080; \
             video/x-raw, width=1280, height=720"
            .parse()
            .expect("caps");
        assert_eq!(small_mode(&caps), Some((1280, 720)));
        let square: gst::Caps = "video/x-raw, width=800, height=800".parse().expect("caps");
        assert_eq!(small_mode(&square), Some((800, 800)));
    }

    #[test]
    fn a_missing_source_says_so() {
        let (sender, received) = std::sync::mpsc::channel();
        let preview = LivePreview::start(
            PreviewSource::Camera("no such camera".into()),
            move |event| {
                let _ = sender.send(matches!(event, LivePreviewEvent::Unavailable));
            },
        )
        .expect("starts");
        // Long: GStreamer's first use on a computer (or after it was
        // updated) looks through every plugin, which can take half a minute.
        assert_eq!(
            received.recv_timeout(std::time::Duration::from_secs(120)),
            Ok(true)
        );
        drop(preview);
    }

    /// Opens the first camera and sound input (the camera's light comes
    /// on; the system may ask for permission): set
    /// `OPENPRESENTER_CAMERA_TEST` to run it. Skipped otherwise (as in CI).
    #[test]
    fn real_sources_give_a_small_picture_and_levels() {
        if std::env::var_os("OPENPRESENTER_CAMERA_TEST").is_none() {
            return;
        }
        let camera = crate::video_inputs().into_iter().next().expect("a camera");
        let (sender, received) = std::sync::mpsc::channel();
        let preview = LivePreview::start(PreviewSource::Camera(camera.id), move |event| {
            if let LivePreviewEvent::Picture {
                width,
                height,
                rgba,
            } = event
            {
                let _ = sender.send((width, height, rgba.len()));
            }
        })
        .expect("starts");
        let (width, height, bytes) = received
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a picture");
        assert_eq!(width, 320);
        assert!((170..=250).contains(&height), "16:9 or 4:3: {height}");
        assert_eq!(bytes, (width * height * 4) as usize);
        drop(preview);
        let sound = crate::sound_inputs()
            .into_iter()
            .next()
            .expect("a sound input");
        let (sender, received) = std::sync::mpsc::channel();
        let preview = LivePreview::start(PreviewSource::Sound(sound.id), move |event| {
            if let LivePreviewEvent::Level(level) = event {
                let _ = sender.send(level);
            }
        })
        .expect("starts");
        let level = received
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a level");
        assert!((0.0..=1.0).contains(&level));
        drop(preview);
    }
}
