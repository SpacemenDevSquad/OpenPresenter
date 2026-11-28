//! Playing a video on a slide (ADR-0037), with GStreamer.
//!
//! `playbin` reads and decodes the file (in hardware where the computer
//! can), plays its sound on the default output, and hands each picture to
//! an app sink as RGBA at the right moment. Only the newest picture is
//! kept; the window thread is woken to copy it to the GPU, so GStreamer's
//! threads never touch the GPU.
//!
//! A trimmed video (ADR-0042) or one with skips (ADR-0044) plays in
//! parts: it starts paused, jumps to its first part once GStreamer is
//! ready, and each part is played as a *segment*. When one ends, GStreamer
//! says so and the next is queued without flushing, so the jump over a skip
//! (and the loop back to the start) is seamless.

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
    /// A picture from an app sink (a live picture's, ADR-0073).
    pub(crate) fn from_sample(sample: gst::Sample) -> Self {
        Self { sample }
    }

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

/// The parts of a video that play (ADR-0042, ADR-0044), in order: each a
/// start and an end (`None`: the video's end), in milliseconds from its
/// beginning ([`model::play_parts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trim {
    /// The parts; empty if everything is skipped (nothing plays).
    pub parts: Vec<(u64, Option<u64>)>,
}

impl Default for Trim {
    /// The whole video.
    fn default() -> Self {
        Self {
            parts: vec![(0, None)],
        }
    }
}

impl Trim {
    /// The whole video: nothing to jump to.
    fn is_whole(&self) -> bool {
        self.parts == [(0, None)]
    }
}

/// Plays `part` as a segment: GStreamer says when it ends instead of
/// ending the stream. `flush` drops what was playing (a jump); without it
/// the part follows what is playing seamlessly.
fn play_part(
    pipeline: &gst::Element,
    (start_ms, end_ms): (u64, Option<u64>),
    flush: bool,
) -> Result<(), gst::glib::BoolError> {
    let mut flags = gst::SeekFlags::ACCURATE | gst::SeekFlags::SEGMENT;
    if flush {
        flags |= gst::SeekFlags::FLUSH;
    }
    let stop = end_ms.map(gst::ClockTime::from_mseconds);
    pipeline.seek(
        1.0,
        flags,
        gst::SeekType::Set,
        Some(gst::ClockTime::from_mseconds(start_ms)),
        // Always set: without an end, to the video's end (`None`).
        // Leaving it unset keeps an earlier stop, which may be before
        // the new start.
        gst::SeekType::Set,
        stop,
    )
}

/// How a video plays.
pub struct PlaySettings {
    /// Start again at the end.
    pub looping: bool,
    /// The parts that play.
    pub trim: Trim,
    /// How loud (ADR-0045): 1.0 as recorded, 0.0 silent, 2.0 twice as loud.
    pub volume: f64,
    /// Where to start, in milliseconds from the video's beginning (when
    /// it moves to another sound device while playing, ADR-0046); `None`
    /// from the start of its first part.
    pub from_ms: Option<u64>,
    /// Where its sound goes ([`crate::audio::AudioOutput::sink`]); `None`
    /// for the computer's default output.
    pub audio_sink: Option<gst::Element>,
    /// The size its pictures are made at, in pixels (ADR-0053): the size
    /// it is shown at when that is smaller than the video, so a small video
    /// box costs less to convert and copy to the GPU. `None`: the video's
    /// own size.
    pub size: Option<(u32, u32)>,
    /// Only its sound (a sound on a slide, ADR-0055): no pictures are
    /// decoded.
    pub sound_only: bool,
}

/// The first part to play from `from_ms` (or from the start), and the
/// index of the part after it.
fn first_part(
    parts: &[(u64, Option<u64>)],
    from_ms: Option<u64>,
) -> Option<((u64, Option<u64>), usize)> {
    let from_start = || parts.first().map(|&part| (part, 1));
    let Some(at) = from_ms else {
        return from_start();
    };
    parts
        .iter()
        .enumerate()
        .find(|&(_, &(_, end))| end.is_none_or(|end| at < end))
        .map(|(index, &(start, end))| ((at.max(start), end), index + 1))
        .or_else(from_start)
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
        crate::gstreamer_setup::init().context("couldn't start GStreamer")?;
        let uri = gst::glib::filename_to_uri(path, None).context("not a file path")?;
        let latest: Arc<Mutex<Option<gst::Sample>>> = Arc::new(Mutex::new(None));
        let mut caps = gst_video::VideoCapsBuilder::new().format(gst_video::VideoFormat::Rgba);
        if let Some((width, height)) = size {
            caps = caps
                .width(width.max(2) as i32)
                .height(height.max(2) as i32)
                .pixel_aspect_ratio(gst::Fraction::new(1, 1));
        }
        let sink = gst_app::AppSink::builder()
            .caps(&caps.build())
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
        // The part after the one playing.
        let mut next_part = 0;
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
                            if let Some((first, after)) = first_part(&parts(), from_ms) {
                                if let Err(error) = play_part(&pipeline, first, true) {
                                    tracing::warn!(%error, "couldn't jump to the video's start");
                                }
                                next_part = after;
                                if let Err(error) = pipeline.set_state(gst::State::Playing) {
                                    tracing::warn!(%error, "couldn't play the video");
                                }
                            }
                        }
                        // A part ended: the next follows, or the first when
                        // looping. Not looping, the last picture stays.
                        (gst::MessageView::SegmentDone(_), Some(pipeline)) => {
                            let parts = parts();
                            let next = match parts.get(next_part) {
                                Some(&part) => Some((part, next_part + 1)),
                                None if looping => parts.first().map(|&part| (part, 1)),
                                None => None,
                            };
                            if let Some((part, after)) = next {
                                if let Err(error) = play_part(&pipeline, part, false) {
                                    tracing::warn!(%error, "couldn't play the video's next part");
                                }
                                next_part = after;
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
                                next_part = 1;
                                play_part(&pipeline, first, true)
                            } else {
                                Ok(())
                            };
                            if let Err(error) = looped {
                                tracing::warn!(%error, "couldn't loop the video");
                            }
                        }
                        // The chosen sound device failed (unplugged): the
                        // video starts again where it was, silent until the
                        // device is back (ADR-0046).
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
            size,
            sound_only,
            looping,
            trim,
            latest,
            stop,
            watcher: Some(watcher),
        })
    }

    /// Where it is now, in milliseconds, if known.
    pub fn position_ms(&self) -> Option<u64> {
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

    /// Changes the parts that play (the Playback window, ADR-0042,
    /// ADR-0044). A video on screen isn't jumped about: the change is used
    /// from its next part, loop or start.
    pub fn set_trim(&self, trim: Trim) {
        if let Ok(mut current) = self.trim.lock() {
            *current = trim;
        }
    }

    /// Changes how loud it plays (ADR-0045): 1.0 as recorded, 0.0 silent,
    /// 2.0 twice as loud. Applied at once.
    pub fn set_volume(&self, volume: f64) {
        self.pipeline.set_property("volume", volume.clamp(0.0, 2.0));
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

    #[test]
    fn carrying_on_starts_in_the_right_part() {
        let parts = [(0, Some(500)), (1500, Some(2500)), (3000, None)];
        assert_eq!(first_part(&parts, None), Some(((0, Some(500)), 1)));
        assert_eq!(
            first_part(&parts, Some(2000)),
            Some(((2000, Some(2500)), 2))
        );
        assert_eq!(
            first_part(&parts, Some(1000)),
            Some(((1500, Some(2500)), 2)),
            "in a skip: from the next part"
        );
        assert_eq!(first_part(&parts, Some(9000)), Some(((9000, None), 3)));
        assert_eq!(first_part(&[], Some(1)), None);
    }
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
            // The whole video, a trimmed part (ADR-0042), and a skip from
            // 0.5 s to 1.5 s (ADR-0044).
            for trim in [
                Trim::default(),
                Trim {
                    parts: vec![(1000, Some(2000))],
                },
                Trim {
                    parts: vec![(0, Some(500)), (1500, Some(2500))],
                },
            ] {
                let (wake, woken) = mpsc::channel();
                let started = std::time::Instant::now();
                let player = Player::start(
                    &path,
                    PlaySettings {
                        looping: false,
                        trim: trim.clone(),
                        volume: 1.0,
                        from_ms: None,
                        audio_sink: None,
                        size: None,
                        sound_only: false,
                    },
                    move || {
                        let _ = wake.send(());
                    },
                    || {},
                    || {},
                )
                .expect("starts");
                let mut sizes = Vec::new();
                let mut times = Vec::new();
                // The first pictures; with a skip, until after it.
                let wanted_ms = if trim.parts.len() > 1 { 1700 } else { 0 };
                while sizes.len() < 2 || times.last().is_some_and(|&ms| ms < wanted_ms) {
                    woken
                        .recv_timeout(std::time::Duration::from_secs(10))
                        .expect("a picture arrives");
                    if let Some(frame) = player.take_frame() {
                        if let Some(time) = frame.sample.buffer().and_then(|buffer| buffer.pts()) {
                            times.push(time.mseconds());
                        }
                        frame.with_pixels(|width, height, stride, pixels| {
                            assert!(stride >= width * 4);
                            assert!(pixels.len() >= (stride * (height - 1) + width * 4) as usize);
                            sizes.push((width, height));
                        });
                    }
                }
                for &ms in &times {
                    let inside = trim.parts.iter().any(|&(start, end)| {
                        ms + 100 >= start && end.is_none_or(|end| ms <= end + 100)
                    });
                    assert!(
                        inside,
                        "{}: a picture at {ms} ms, outside {trim:?}",
                        path.display()
                    );
                }
                eprintln!(
                    "{} ({trim:?}): {}x{}, first pictures after {:.2} s",
                    path.display(),
                    sizes[0].0,
                    sizes[0].1,
                    started.elapsed().as_secs_f32()
                );
                drop(player);
            }
            // Carrying on from 1.5 s into a silent sink, as when the sound
            // device is unplugged (ADR-0046).
            let (wake, woken) = mpsc::channel();
            let silent = gst::ElementFactory::make("fakesink")
                .property("sync", true)
                .build()
                .expect("fakesink");
            let player = Player::start(
                &path,
                PlaySettings {
                    looping: false,
                    trim: Trim::default(),
                    volume: 1.0,
                    from_ms: Some(1500),
                    audio_sink: Some(silent),
                    // Shown small: made small (ADR-0053).
                    size: Some((320, 180)),
                    sound_only: false,
                },
                move || {
                    let _ = wake.send(());
                },
                || {},
                || {},
            )
            .expect("starts");
            let first = loop {
                woken
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("a picture arrives");
                if let Some(time) = player
                    .take_frame()
                    .and_then(|frame| frame.sample.buffer().and_then(|buffer| buffer.pts()))
                {
                    break time.mseconds();
                }
            };
            assert!(
                first + 100 >= 1500,
                "{}: started at {first} ms",
                path.display()
            );
            let mut small = None;
            while small.is_none() {
                woken
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("a picture arrives");
                if let Some(frame) = player.take_frame() {
                    frame.with_pixels(|width, height, _, _| small = Some((width, height)));
                }
            }
            assert_eq!(
                small,
                Some((320, 180)),
                "pictures are made at the size asked"
            );
            drop(player);
            played += 1;
        }
        assert!(played > 0, "no videos in the folder");
    }
}
