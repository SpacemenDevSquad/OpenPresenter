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
    /// `height` (keep the video's shape). `report` is called on GStreamer's
    /// threads.
    pub fn open(
        path: &Path,
        width: u32,
        height: u32,
        report: impl Fn(PreviewEvent) + Send + Sync + 'static,
    ) -> Result<Self, MediaError> {
        gst::init().map_err(|error| MediaError::Convert(error.to_string()))?;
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
            if stop.is_some() {
                gst::SeekType::Set
            } else {
                gst::SeekType::None
            },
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
            let preview = VideoPreview::open(&path, 320, 180, move |event| {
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
