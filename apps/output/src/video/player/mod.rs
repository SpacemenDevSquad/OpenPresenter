//! Playing a video on a slide (ADR-0011), with GStreamer.
//!
//! `playbin` reads and decodes the file (in hardware where the computer
//! can), plays its sound on the default output, and hands each picture to
//! an app sink at the right moment, as the decoder's own YUV planes: the
//! GPU turns them into RGB ([`crate::gpu::yuv`]). Only the newest picture
//! is kept; the window thread is woken to copy it to the GPU, so
//! GStreamer's threads never touch the GPU.
//!
//! A trimmed video (ADR-0011) or one with skips (ADR-0011) plays in
//! parts: it starts paused, jumps to its first part once GStreamer is
//! ready, and each part is played as a *segment*. When one ends, GStreamer
//! says so and the next is queued without flushing, so the jump over a skip
//! (and the loop back to the start) is seamless.

mod control;
mod frame;
mod seeking;
mod sink;
pub(crate) mod trim;

pub use frame::{Frame, Pixels};

use crate::video::player::seeking::Seeking;
use crate::video::player::trim::{Trim, first_part, play_part};
use anyhow::Context;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// How a video plays.
pub struct PlaySettings {
    /// Start again at the end.
    pub looping: bool,
    /// The parts that play.
    pub trim: Trim,
    /// How loud (ADR-0011): 1.0 as recorded, 0.0 silent, 2.0 twice as loud.
    pub volume: f64,
    /// Where to start, in milliseconds from the video's beginning (when
    /// it moves to another sound device while playing, ADR-0012); `None`
    /// from the start of its first part.
    pub from_ms: Option<u64>,
    /// Where its sound goes ([`crate::audio::output::AudioOutput::sink`]); `None`
    /// for the computer's default output.
    pub audio_sink: Option<gst::Element>,
    /// The size its pictures are made at, in pixels (ADR-0011): the size
    /// it is shown at when that is smaller than the video, so a small video
    /// box costs less to convert and copy to the GPU. `None`: the video's
    /// own size.
    pub size: Option<(u32, u32)>,
    /// Only its sound (a sound on a slide, ADR-0012): no pictures are
    /// decoded.
    pub sound_only: bool,
}

/// One playing video. Dropping it stops the video and its sound.
pub struct Player {
    pipeline: gst::Element,
    /// The size its pictures are made at, if not the video's own.
    size: Option<(u32, u32)>,
    /// Only its sound plays.
    sound_only: bool,
    /// Start again at the end; can change while it plays.
    looping: Arc<AtomicBool>,
    /// The part that plays; a change is used the next time it starts or
    /// loops.
    trim: Arc<Mutex<Trim>>,
    /// Paused by the operator (Show's play button).
    paused: Arc<AtomicBool>,
    /// Played to its end without looping: playing again starts over.
    ended: Arc<AtomicBool>,
    /// The part after the one playing.
    next_part: Arc<AtomicUsize>,
    /// Jumps made with Show's bar, one at a time.
    seeking: Arc<Mutex<Seeking>>,
    latest: Arc<Mutex<Option<gst::Sample>>>,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

impl Player {
    /// Starts playing the file at `path` as `settings` say. `wake` is
    /// called (on a GStreamer thread) whenever a new picture is ready;
    /// `failed` once if the video can't be played (a format this computer
    /// can't decode, a damaged file); `audio_lost` once if the chosen sound
    /// device fails (unplugged), which stops it too.
    pub fn start(
        path: &Path,
        settings: PlaySettings,
        wake: impl Fn() + Send + Sync + 'static,
        failed: impl Fn() + Send + 'static,
        audio_lost: impl Fn() + Send + 'static,
    ) -> anyhow::Result<Self> {
        let PlaySettings {
            looping,
            trim,
            volume,
            from_ms,
            audio_sink,
            size,
            sound_only,
        } = settings;
        media::gstreamer_setup::init().context("couldn't start GStreamer")?;
        let uri = gst::glib::filename_to_uri(path, None).context("not a file path")?;
        let latest: Arc<Mutex<Option<gst::Sample>>> = Arc::new(Mutex::new(None));
        let started = Arc::new(AtomicBool::new(false));
        let sink = sink::video_sink(size, latest.clone(), started.clone(), wake);
        let started_now = started;
        let pipeline = gst::ElementFactory::make("playbin")
            .property("uri", uri.as_str())
            .property("video-sink", &sink)
            .property("volume", volume.clamp(0.0, 2.0))
            .build()
            .context("GStreamer's playbin is missing")?;
        if let Some(audio_sink) = &audio_sink {
            pipeline.set_property("audio-sink", audio_sink);
        }
        if sound_only {
            pipeline.set_property_from_str("flags", "audio");
        }
        // A trimmed video, or one carrying on from where it was, waits,
        // paused, until it can jump there.
        let first_state = if trim.is_whole() && from_ms.is_none() {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        pipeline
            .set_state(first_state)
            .context("the video couldn't start")?;

        // Ends and errors arrive on the bus; a small thread watches it.
        let stop = Arc::new(AtomicBool::new(false));
        let looping = Arc::new(AtomicBool::new(looping));
        let looping_now = looping.clone();
        let trim = Arc::new(Mutex::new(trim));
        let trim_now = trim.clone();
        let mut waiting_to_start = first_state == gst::State::Paused;
        let paused = Arc::new(AtomicBool::new(false));
        let paused_now = paused.clone();
        let ended = Arc::new(AtomicBool::new(false));
        let ended_now = ended.clone();
        let next_part = Arc::new(AtomicUsize::new(0));
        let next_part_now = next_part.clone();
        let seeking = Arc::new(Mutex::new(Seeking::default()));
        let seeking_now = seeking.clone();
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
                    let parts = || {
                        trim_now
                            .lock()
                            .map(|trim| trim.parts.clone())
                            .unwrap_or_default()
                    };
                    let looping = looping_now.load(Ordering::Relaxed);
                    let pipeline = watched.upgrade();
                    match (message.view(), pipeline) {
                        // Ready, paused: jump to the first part, then play.
                        // Everything skipped: it stays on its first picture.
                        (gst::MessageView::AsyncDone(_), Some(pipeline)) if waiting_to_start => {
                            waiting_to_start = false;
                            started_now.store(true, Ordering::Relaxed);
                            if let Some((first, after)) = first_part(&parts(), from_ms) {
                                if let Err(error) = play_part(&pipeline, first, true) {
                                    tracing::warn!(%error, "couldn't jump to the video's start");
                                }
                                next_part_now.store(after, Ordering::Relaxed);
                                if paused_now.load(Ordering::Relaxed) {
                                    continue;
                                }
                                if let Err(error) = pipeline.set_state(gst::State::Playing) {
                                    tracing::warn!(%error, "couldn't play the video");
                                }
                            }
                        }
                        // A jump finished (its picture is ready): the next
                        // one asked for meanwhile starts.
                        (gst::MessageView::AsyncDone(_), Some(pipeline)) => {
                            started_now.store(true, Ordering::Relaxed);
                            let Ok(mut seeking) = seeking_now.lock() else {
                                continue;
                            };
                            if let Some(position_ms) = seeking.finished(std::time::Instant::now())
                                && !control::jump(
                                    &pipeline,
                                    &trim_now,
                                    &next_part_now,
                                    &ended_now,
                                    position_ms,
                                )
                            {
                                seeking.failed();
                            }
                        }
                        // A part ended: the next follows, or the first when
                        // looping. Not looping, the last picture stays.
                        (gst::MessageView::SegmentDone(_), Some(pipeline)) => {
                            let parts = parts();
                            let next_part = next_part_now.load(Ordering::Relaxed);
                            let next = match parts.get(next_part) {
                                Some(&part) => Some((part, next_part + 1)),
                                None if looping => parts.first().map(|&part| (part, 1)),
                                None => None,
                            };
                            if let Some((part, after)) = next {
                                if let Err(error) = play_part(&pipeline, part, false) {
                                    tracing::warn!(%error, "couldn't play the video's next part");
                                }
                                next_part_now.store(after, Ordering::Relaxed);
                            } else {
                                ended_now.store(true, Ordering::Relaxed);
                            }
                        }
                        // The whole video ended (it plays as one, not in
                        // parts, until its trim or skips change).
                        (gst::MessageView::Eos(_), Some(pipeline)) if looping => {
                            let parts = parts();
                            let looped = if parts == [(0, None)] {
                                // The keyframe at the start: quickest, and
                                // it is exact.
                                pipeline.seek_simple(
                                    gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                                    gst::ClockTime::ZERO,
                                )
                            } else if let Some(&first) = parts.first() {
                                next_part_now.store(1, Ordering::Relaxed);
                                play_part(&pipeline, first, true)
                            } else {
                                Ok(())
                            };
                            if let Err(error) = looped {
                                tracing::warn!(%error, "couldn't loop the video");
                            }
                        }
                        (gst::MessageView::Eos(_), _) => ended_now.store(true, Ordering::Relaxed),
                        // The chosen sound device failed (unplugged): the
                        // video starts again where it was, silent until the
                        // device is back (ADR-0012).
                        (gst::MessageView::Error(error), _)
                            if audio_sink.as_ref().is_some_and(|sink| {
                                error.src().is_some_and(|source| {
                                    source == sink.upcast_ref::<gst::Object>()
                                        || source.has_as_ancestor(sink)
                                })
                            }) =>
                        {
                            tracing::warn!(error = %error.error(), "the sound device failed");
                            audio_lost();
                            break;
                        }
                        (gst::MessageView::Error(error), _) => {
                            tracing::error!(
                                error = %error.error(),
                                debug = ?error.debug(),
                                "video playback failed"
                            );
                            // Shown instead: a message in the video's place
                            // (ADR-0011).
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
            size,
            sound_only,
            looping,
            trim,
            paused,
            ended,
            next_part,
            seeking,
            latest,
            stop,
            watcher: Some(watcher),
        })
    }

    /// Where it is now, in milliseconds, if known; while jumping, where it
    /// is going.
    pub fn position_ms(&self) -> Option<u64> {
        if let Some(target) = self
            .seeking
            .lock()
            .ok()
            .and_then(|seeking| seeking.target())
        {
            return Some(target);
        }
        self.pipeline
            .query_position::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }

    /// Its settings now, to start it again elsewhere (another sound
    /// device): from where it is, without a sound sink.
    pub fn settings_now(&self) -> PlaySettings {
        PlaySettings {
            looping: self.looping.load(Ordering::Relaxed),
            trim: self
                .trim
                .lock()
                .map(|trim| trim.clone())
                .unwrap_or_default(),
            volume: self.pipeline.property::<f64>("volume"),
            from_ms: self.position_ms(),
            audio_sink: None,
            size: self.size,
            sound_only: self.sound_only,
        }
    }

    /// Turns looping on or off while it plays (the editor's Loop box).
    pub fn set_looping(&self, looping: bool) {
        self.looping.store(looping, Ordering::Relaxed);
    }

    /// Changes the parts that play (the Playback window, ADR-0011). A video on screen isn't jumped about: the change is used
    /// from its next part, loop or start.
    pub fn set_trim(&self, trim: Trim) {
        if let Ok(mut current) = self.trim.lock() {
            *current = trim;
        }
    }

    /// Changes how loud it plays (ADR-0011): 1.0 as recorded, 0.0 silent,
    /// 2.0 twice as loud. Applied at once.
    pub fn set_volume(&self, volume: f64) {
        self.pipeline.set_property("volume", volume.clamp(0.0, 2.0));
    }

    /// The newest picture, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<Frame> {
        self.latest.lock().ok()?.take().map(Frame::from_sample)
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
#[path = "../../../tests/unit/video/player.rs"]
mod tests;
