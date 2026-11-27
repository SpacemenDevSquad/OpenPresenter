//! Playing a video in the operator's Playback window (ADR-0042).
//!
//! `playbin` decodes the file on GStreamer's own threads and plays its
//! sound on the default output. Pictures arrive shrunk to the window's
//! size, as RGBA, and are handed to a callback; the operator shows them.
//! This is a preview for choosing where a video starts and stops: the
//! slides themselves are only ever played by the output engine.

use crate::MediaError;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

/// One picture of the preview: straight RGBA, `width * height * 4` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, row by row.
    pub rgba: Vec<u8>,
}

/// What the preview reports, on a GStreamer thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewEvent {
    /// A new picture: playing, or after a jump while paused.
    Frame(PreviewFrame),
    /// It played to the end.
    Ended,
    /// It can't be played (the reason, for the log).
    Failed(String),
}

/// A video being previewed: paused on its first picture until
/// [`VideoPreview::play`]. Dropping it stops it and its sound.
pub struct VideoPreview {
    pipeline: gst::Element,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

impl VideoPreview {
    /// Opens the video at `path`, its pictures shrunk to `width` x
    /// `height` (keep the video's shape), its sound through sound device
    /// `audio_device` ([`crate::AudioDevice::id`]; `None` for the default
    /// output; silent if it isn't plugged in, ADR-0046). `report` is called
    /// on GStreamer's threads. With a device chosen, lists the devices
    /// first (40 to 150 ms).
    pub fn open(
        path: &Path,
        width: u32,
        height: u32,
        audio_device: Option<&str>,
        report: impl Fn(PreviewEvent) + Send + Sync + 'static,
    ) -> Result<Self, MediaError> {
        crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
        let uri = gst::glib::filename_to_uri(path, None)
            .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
        let report = Arc::new(report);
        let sink = gst_app::AppSink::builder()
            .caps(
                &gst_video::VideoCapsBuilder::new()
                    .format(gst_video::VideoFormat::Rgba)
                    .width(width.max(1) as i32)
                    .height(height.max(1) as i32)
                    .pixel_aspect_ratio(gst::Fraction::new(1, 1))
                    .build(),
            )
            // Behind? Show the newest picture, never a queue of old ones.
            .max_buffers(1)
            .drop(true)
            .build();
        let on_sample = report.clone();
        let on_preroll = report.clone();
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    if let Some(frame) = frame_of(&sample) {
                        on_sample(PreviewEvent::Frame(frame));
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                // While paused, a jump shows its picture here.
                .new_preroll(move |sink| {
                    let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Eos)?;
                    if let Some(frame) = frame_of(&sample) {
                        on_preroll(PreviewEvent::Frame(frame));
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let pipeline = gst::ElementFactory::make("playbin")
            .property("uri", uri.as_str())
            .property("video-sink", &sink)
            .build()
            .map_err(|error| MediaError::Convert(error.to_string()))?;
        if let Some(sink) = crate::audio::audio_sink(audio_device) {
            pipeline.set_property("audio-sink", &sink);
        }
        pipeline
            .set_state(gst::State::Paused)
            .map_err(|error| MediaError::NotAVideo(error.to_string()))?;

        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let bus = pipeline
            .bus()
            .ok_or_else(|| MediaError::Convert("the player has no bus".into()))?;
        let watcher = std::thread::Builder::new()
            .name("preview-bus".into())
            .spawn(move || {
                while !stopping.load(Ordering::Relaxed) {
                    let Some(message) = bus.timed_pop(gst::ClockTime::from_mseconds(100)) else {
                        continue;
                    };
                    match message.view() {
                        gst::MessageView::Eos(_) => report(PreviewEvent::Ended),
                        gst::MessageView::Error(error) => {
                            report(PreviewEvent::Failed(error.error().to_string()));
                            break;
                        }
                        _ => {}
                    }
                }
            })
            .map_err(|source| MediaError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        Ok(Self {
            pipeline,
            stop,
            watcher: Some(watcher),
        })
    }

    /// Plays from where it is.
    pub fn play(&self) {
        if let Err(error) = self.pipeline.set_state(gst::State::Playing) {
            tracing::warn!(%error, "couldn't play the preview");
        }
    }

    /// Pauses where it is.
    pub fn pause(&self) {
        if let Err(error) = self.pipeline.set_state(gst::State::Paused) {
            tracing::warn!(%error, "couldn't pause the preview");
        }
    }

    /// Jumps to `ms` milliseconds from the beginning, to the exact picture.
    /// With `stop_ms`, playing ends there ([`PreviewEvent::Ended`]);
    /// without, at the video's end.
    pub fn seek(&self, ms: u64, stop_ms: Option<u64>) {
        let stop = stop_ms.map(gst::ClockTime::from_mseconds);
        if let Err(error) = self.pipeline.seek(
            1.0,
            gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
            gst::SeekType::Set,
            Some(gst::ClockTime::from_mseconds(ms)),
            // Always set: without an end, to the video's end (`None`).
            // Leaving it unset keeps an earlier stop, which may be before
            // the new start.
            gst::SeekType::Set,
            stop,
        ) {
            tracing::debug!(%error, "couldn't jump in the preview");
        }
    }

    /// Where it is now, in milliseconds, if known.
    pub fn position_ms(&self) -> Option<u64> {
        self.pipeline
            .query_position::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }

    /// Turns the sound off or on.
    pub fn set_muted(&self, muted: bool) {
        self.pipeline.set_property("mute", muted);
    }

    /// How loud it plays (ADR-0045): 1.0 as recorded, 0.0 silent, 2.0
    /// twice as loud.
    pub fn set_volume(&self, volume: f64) {
        self.pipeline.set_property("volume", volume.clamp(0.0, 2.0));
    }
}

impl Drop for VideoPreview {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
        self.stop.store(true, Ordering::Relaxed);
        if let Some(watcher) = self.watcher.take() {
            // The watcher checks `stop` every 100 ms.
            let _ = watcher.join();
        }
    }
}

/// The largest a video's poster is (ADR-0044): enough for the editor and
/// thumbnails, small in the database.
const POSTER_SIZE: (u32, u32) = (640, 360);

/// Where the poster is taken: 1 second in (past a black first picture),
/// or halfway through a shorter video.
const POSTER_AT_MS: u64 = 1000;

/// How long reading the poster's picture may take.
const POSTER_TIMEOUT_SECONDS: u64 = 15;

/// Makes a video's **poster** (ADR-0044): its picture 1 second in, shrunk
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

/// The picture in `sample`, copied without row padding.
fn frame_of(sample: &gst::Sample) -> Option<PreviewFrame> {
    let (buffer, caps) = (sample.buffer()?, sample.caps()?);
    let info = gst_video::VideoInfo::from_caps(caps).ok()?;
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info).ok()?;
    let pixels = frame.plane_data(0).ok()?;
    let (width, height) = (frame.width(), frame.height());
    let stride = frame.plane_stride()[0].max(0) as usize;
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * height as usize);
    for line in 0..height as usize {
        rgba.extend_from_slice(pixels.get(line * stride..line * stride + row)?);
    }
    Some(PreviewFrame {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn posters_keep_the_shape_and_never_grow() {
        assert_eq!(fit(3840, 2160, POSTER_SIZE), (640, 360));
        assert_eq!(fit(1080, 1920, POSTER_SIZE), (202, 360));
        assert_eq!(fit(320, 240, POSTER_SIZE), (320, 240));
        assert_eq!(fit(0, 0, POSTER_SIZE), POSTER_SIZE);
    }

    /// Like the output's playback test: set `OPENPRESENTER_VIDEO_SAMPLES`
    /// to a folder of videos to open each, see its first picture while
    /// paused, and see a picture after a jump. Skipped when the variable
    /// isn't set (as in CI).
    #[test]
    fn real_videos_preview_when_available() {
        let Some(folder) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
            return;
        };
        let mut previewed = 0;
        for entry in std::fs::read_dir(folder)
            .expect("the folder exists")
            .flatten()
        {
            let path = std::fs::canonicalize(entry.path()).expect("a real file");
            let (send, events) = mpsc::channel();
            let send = std::sync::Mutex::new(send);
            let preview = VideoPreview::open(&path, 320, 180, None, move |event| {
                let _ = send.lock().map(|send| send.send(event));
            })
            .expect("opens");
            preview.set_muted(true);
            let next_frame = || loop {
                match events
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("a picture arrives")
                {
                    PreviewEvent::Frame(frame) => return frame,
                    PreviewEvent::Failed(reason) => panic!("{}: {reason}", path.display()),
                    PreviewEvent::Ended => {}
                }
            };
            let first = next_frame();
            assert_eq!((first.width, first.height), (320, 180));
            assert_eq!(first.rgba.len(), 320 * 180 * 4);
            preview.seek(1000, None);
            next_frame();
            assert!(preview.position_ms().is_some());
            // Plays from 1 s and stops at 1.5 s.
            preview.seek(1000, Some(1500));
            preview.play();
            let started = std::time::Instant::now();
            loop {
                match events
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("it ends")
                {
                    PreviewEvent::Ended => break,
                    PreviewEvent::Failed(reason) => panic!("{}: {reason}", path.display()),
                    PreviewEvent::Frame(_) => {}
                }
            }
            let played = started.elapsed().as_secs_f32();
            assert!((0.3..2.0).contains(&played), "played {played:.2} s");
            previewed += 1;
        }
        assert!(previewed > 0, "no videos in the folder");
    }
}
