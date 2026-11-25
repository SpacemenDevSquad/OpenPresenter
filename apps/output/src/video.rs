//! Playing a video on a slide (ADR-0037), with GStreamer.
//!
//! `playbin` reads and decodes the file (in hardware where the computer
//! can), plays its sound on the default output, and hands each picture to
//! an app sink as RGBA at the right moment. Only the newest picture is
//! kept; the window thread is woken to copy it to the GPU, so GStreamer's
//! threads never touch the GPU.

use anyhow::Context;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// A decoded picture, ready to copy to the GPU.
pub struct Frame {
    sample: gst::Sample,
}

impl Frame {
    /// Width, height, bytes per row, and the RGBA bytes.
    pub fn with_pixels(&self, use_pixels: impl FnOnce(u32, u32, u32, &[u8])) {
        let (Some(buffer), Some(caps)) = (self.sample.buffer(), self.sample.caps()) else {
            return;
        };
        let Ok(info) = gst_video::VideoInfo::from_caps(caps) else {
            return;
        };
        let Ok(frame) = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info) else {
            return;
        };
        let Ok(pixels) = frame.plane_data(0) else {
            return;
        };
        let stride = frame.plane_stride()[0].max(0) as u32;
        use_pixels(frame.width(), frame.height(), stride, pixels);
    }
}

/// One playing video. Dropping it stops the video and its sound.
pub struct Player {
    pipeline: gst::Element,
    /// Start again at the end; can change while it plays.
    looping: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<gst::Sample>>>,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

impl Player {
    /// Starts playing the file at `path` from the beginning. `wake` is
    /// called (on a GStreamer thread) whenever a new picture is ready, and
    /// `failed` once if the video can't be played (a format this computer
    /// can't decode, a damaged file).
    pub fn start(
        path: &Path,
        looping: bool,
        wake: impl Fn() + Send + Sync + 'static,
        failed: impl Fn() + Send + 'static,
    ) -> anyhow::Result<Self> {
        gst::init().context("couldn't start GStreamer")?;
        let uri = gst::glib::filename_to_uri(path, None).context("not a file path")?;
        let latest: Arc<Mutex<Option<gst::Sample>>> = Arc::new(Mutex::new(None));
        let sink = gst_app::AppSink::builder()
            .caps(
                &gst_video::VideoCapsBuilder::new()
                    .format(gst_video::VideoFormat::Rgba)
                    .build(),
            )
            // Behind? Show the newest picture, never a queue of old ones.
            .max_buffers(1)
            .drop(true)
            .build();
        let store = latest.clone();
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    if let Ok(mut latest) = store.lock() {
                        *latest = Some(sample);
                    }
                    wake();
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let pipeline = gst::ElementFactory::make("playbin")
            .property("uri", uri.as_str())
            .property("video-sink", &sink)
            .build()
            .context("GStreamer's playbin is missing")?;
        pipeline
            .set_state(gst::State::Playing)
            .context("the video couldn't start")?;

        // Ends and errors arrive on the bus; a small thread watches it.
        let stop = Arc::new(AtomicBool::new(false));
        let looping = Arc::new(AtomicBool::new(looping));
        let looping_now = looping.clone();
        let bus = pipeline.bus().context("the player has no bus")?;
        let watched = pipeline.downgrade();
        let stopping = stop.clone();
        let watcher = std::thread::Builder::new()
            .name("video-bus".into())
            .spawn(move || {
                while !stopping.load(Ordering::Relaxed) {
                    let Some(message) = bus.timed_pop(gst::ClockTime::from_mseconds(100)) else {
                        continue;
                    };
                    match message.view() {
                        gst::MessageView::Eos(_) if looping_now.load(Ordering::Relaxed) => {
                            if let Some(pipeline) = watched.upgrade()
                                && let Err(error) = pipeline.seek_simple(
                                    gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                                    gst::ClockTime::ZERO,
                                )
                            {
                                tracing::warn!(%error, "couldn't loop the video");
                            }
                        }
                        // Not looping: the last picture stays on screen.
                        gst::MessageView::Eos(_) => {}
                        gst::MessageView::Error(error) => {
                            tracing::error!(
                                error = %error.error(),
                                debug = ?error.debug(),
                                "video playback failed"
                            );
                            // Shown instead: a message in the video's place
                            // (ADR-0039).
                            failed();
                            break;
                        }
                        _ => {}
                    }
                }
            })
            .context("couldn't start watching the video")?;
        Ok(Self {
            pipeline,
            looping,
            latest,
            stop,
            watcher: Some(watcher),
        })
    }

    /// Turns looping on or off while it plays (the editor's Loop box).
    pub fn set_looping(&self, looping: bool) {
        self.looping.store(looping, Ordering::Relaxed);
    }

    /// The newest picture, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<Frame> {
        self.latest
            .lock()
            .ok()?
            .take()
            .map(|sample| Frame { sample })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
        self.stop.store(true, Ordering::Relaxed);
        if let Some(watcher) = self.watcher.take() {
            // The watcher checks `stop` every 100 ms.
            let _ = watcher.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Real videos are big and often private: set
    /// `OPENPRESENTER_VIDEO_SAMPLES` to a folder of them to play each until
    /// its first pictures arrive. Skipped when the variable isn't set (as
    /// in CI). The sound starts for a moment.
    #[test]
    fn real_videos_play_when_available() {
        let Some(folder) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
            return;
        };
        let mut played = 0;
        for entry in std::fs::read_dir(folder)
            .expect("the folder exists")
            .flatten()
        {
            let path = std::fs::canonicalize(entry.path()).expect("a real file");
            let (wake, woken) = mpsc::channel();
            let started = std::time::Instant::now();
            let player = Player::start(
                &path,
                false,
                move || {
                    let _ = wake.send(());
                },
                || {},
            )
            .expect("starts");
            let mut sizes = Vec::new();
            while sizes.len() < 2 {
                woken
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("a picture arrives");
                if let Some(frame) = player.take_frame() {
                    frame.with_pixels(|width, height, stride, pixels| {
                        assert!(stride >= width * 4);
                        assert!(pixels.len() >= (stride * (height - 1) + width * 4) as usize);
                        sizes.push((width, height));
                    });
                }
            }
            eprintln!(
                "{}: {}x{}, first pictures after {:.2} s",
                path.display(),
                sizes[0].0,
                sizes[0].1,
                started.elapsed().as_secs_f32()
            );
            drop(player);
            played += 1;
        }
        assert!(played > 0, "no videos in the folder");
    }
}
