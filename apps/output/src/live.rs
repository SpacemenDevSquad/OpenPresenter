//! Showing a camera or capture card on a slide (ADR-0073), with
//! GStreamer.
//!
//! The camera's pictures go to an app sink as RGBA at the size the element
//! is shown, like a video's (`video.rs`): only the newest is kept, and the
//! window thread is woken to copy it to the GPU. A sound input chosen with
//! it plays through Audio Output in a pipeline of its own, so a sound
//! input that fails doesn't stop the picture.
//!
//! Finding a device takes GStreamer up to about 150 ms, so the pipelines
//! are made, run and stopped on a thread of their own: starting or
//! stopping a live picture never holds up the window thread. A camera that
//! isn't plugged in shows nothing (its texture stays see-through).

use crate::audio::device_id;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What a live picture shows and plays.
pub struct LiveSettings {
    /// The camera's id ([`device_id`]).
    pub camera: String,
    /// The sound input's id, if its sound plays.
    pub sound: Option<String>,
    /// How loud: 1.0 as it comes in, 0.0 silent, 2.0 twice as loud.
    pub volume: f64,
    /// Where its sound goes ([`crate::audio::AudioOutput::sink`]); `None`
    /// for the computer's default output.
    pub audio_sink: Option<gst::Element>,
    /// The size its pictures are made at, in pixels: the size shown.
    pub size: (u32, u32),
}

/// One live picture. Dropping it closes the camera and the sound input
/// (on its thread, a moment later).
pub struct LivePlayer {
    latest: Arc<Mutex<Option<gst::Sample>>>,
    /// The sound's volume element, once made; and the volume asked for.
    volume: Arc<Mutex<(Option<gst::Element>, f64)>>,
    stop: Arc<AtomicBool>,
}

impl LivePlayer {
    /// Opens the camera (and sound input) `settings` name on a thread of
    /// its own. `wake` is called (on a GStreamer thread) whenever a new
    /// picture is ready; `audio_lost` once if the Audio Output device fails
    /// (unplugged), which stops the sound.
    pub fn start(
        settings: LiveSettings,
        wake: impl Fn() + Send + Sync + 'static,
        audio_lost: impl Fn() + Send + 'static,
    ) -> std::io::Result<Self> {
        let latest: Arc<Mutex<Option<gst::Sample>>> = Arc::new(Mutex::new(None));
        let volume = Arc::new(Mutex::new((None, settings.volume)));
        let stop = Arc::new(AtomicBool::new(false));
        let (store, volume_now, stopping) = (latest.clone(), volume.clone(), stop.clone());
        std::thread::Builder::new()
            .name("live-video".into())
            .spawn(move || run(settings, store, volume_now, stopping, wake, audio_lost))?;
        Ok(Self {
            latest,
            volume,
            stop,
        })
    }

    /// Changes how loud its sound plays: 1.0 as it comes in. Applied at
    /// once.
    pub fn set_volume(&self, volume: f64) {
        let volume = volume.clamp(0.0, 2.0);
        if let Ok(mut current) = self.volume.lock() {
            current.1 = volume;
            if let Some(element) = &current.0 {
                element.set_property("volume", volume);
            }
        }
    }

    /// The newest picture, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<crate::video::Frame> {
        self.latest
            .lock()
            .ok()?
            .take()
            .map(crate::video::Frame::from_sample)
    }
}

impl Drop for LivePlayer {
    fn drop(&mut self) {
        // Its thread sees this within 100 ms and closes the devices.
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The live picture's thread: finds the devices, plays until stopped,
/// then closes them.
fn run(
    settings: LiveSettings,
    latest: Arc<Mutex<Option<gst::Sample>>>,
    volume: Arc<Mutex<(Option<gst::Element>, f64)>>,
    stop: Arc<AtomicBool>,
    wake: impl Fn() + Send + Sync + 'static,
    audio_lost: impl Fn() + Send + 'static,
) {
    if gst::init().is_err() {
        tracing::error!("couldn't start GStreamer for a live picture");
        return;
    }
    let picture = find_device("Video/Source", &settings.camera)
        .and_then(|camera| picture_pipeline(&camera, settings.size, latest, wake));
    let sound = settings.sound.as_deref().and_then(|id| {
        let input = find_device("Audio/Source", id)?;
        sound_pipeline(&input, settings.audio_sink.clone(), &volume)
    });
    if picture.is_none() && sound.is_none() {
        return;
    }
    tracing::info!(
        camera = picture.is_some(),
        sound = sound.is_some(),
        "live video playing"
    );
    let mut sound = sound;
    let mut picture = picture;
    while !stop.load(Ordering::Relaxed) {
        let mut waited = false;
        if let Some(pipeline) = &picture
            && let Some(message) = next_error(pipeline, &mut waited)
            && let gst::MessageView::Error(error) = message.view()
        {
            // The camera was unplugged, or can't give pictures: the last
            // one stays.
            tracing::warn!(error = %error.error(), "the live picture stopped");
            let _ = pipeline.set_state(gst::State::Null);
            picture = None;
        }
        if let Some(pipeline) = &sound
            && let Some(message) = next_error(pipeline, &mut waited)
            && let gst::MessageView::Error(error) = message.view()
        {
            let lost = settings.audio_sink.as_ref().is_some_and(|sink| {
                error.src().is_some_and(|source| {
                    source == sink.upcast_ref::<gst::Object>() || source.has_as_ancestor(sink)
                })
            });
            tracing::warn!(error = %error.error(), "the live sound stopped");
            let _ = pipeline.set_state(gst::State::Null);
            sound = None;
            if lost {
                audio_lost();
            }
        }
        if picture.is_none() && sound.is_none() {
            return;
        }
        if !waited {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    for pipeline in picture.iter().chain(sound.iter()) {
        let _ = pipeline.set_state(gst::State::Null);
    }
    tracing::info!("live video stopped");
}

/// Waits up to 100 ms (only if nothing waited yet this round) for an
/// error on `pipeline`'s bus.
fn next_error(pipeline: &gst::Pipeline, waited: &mut bool) -> Option<gst::Message> {
    let bus = pipeline.bus()?;
    let wait = if *waited {
        gst::ClockTime::ZERO
    } else {
        *waited = true;
        gst::ClockTime::from_mseconds(100)
    };
    bus.timed_pop_filtered(wait, &[gst::MessageType::Error])
}

/// The device of `class` whose id is `id`, if it is plugged in.
fn find_device(class: &str, id: &str) -> Option<gst::Device> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    if let Err(error) = monitor.start() {
        tracing::warn!(%error, "couldn't look for the live video's devices");
        return None;
    }
    let device = monitor
        .devices()
        .into_iter()
        .find(|device| device_id(device) == id);
    monitor.stop();
    if device.is_none() {
        tracing::info!(device = id, "a live video's device isn't plugged in");
    }
    device
}

/// Camera → convert and scale to `size` → app sink, playing.
fn picture_pipeline(
    camera: &gst::Device,
    size: (u32, u32),
    latest: Arc<Mutex<Option<gst::Sample>>>,
    wake: impl Fn() + Send + Sync + 'static,
) -> Option<gst::Pipeline> {
    let made = || -> anyhow::Result<gst::Pipeline> {
        let source = camera.create_element(None)?;
        let convert = gst::ElementFactory::make("videoconvert").build()?;
        let scale = gst::ElementFactory::make("videoscale").build()?;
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
        pipeline.add_many([&source, &convert, &scale, sink.upcast_ref()])?;
        gst::Element::link_many([&source, &convert, &scale, sink.upcast_ref()])?;
        pipeline.set_state(gst::State::Playing)?;
        Ok(pipeline)
    };
    made()
        .map_err(|error| tracing::error!(%error, "couldn't open the camera"))
        .ok()
}

/// Sound input → volume → Audio Output (or the default output), playing.
fn sound_pipeline(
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn settings(camera: &str) -> LiveSettings {
        LiveSettings {
            camera: camera.into(),
            sound: None,
            volume: 1.0,
            audio_sink: None,
            size: (320, 180),
        }
    }

    #[test]
    fn a_camera_that_isnt_plugged_in_shows_nothing() {
        let (wake, woken) = mpsc::channel();
        let player = LivePlayer::start(
            settings("no such camera"),
            move || {
                let _ = wake.send(());
            },
            || {},
        )
        .expect("starts");
        assert!(woken.recv_timeout(Duration::from_millis(500)).is_err());
        assert!(player.take_frame().is_none());
        player.set_volume(0.5);
    }

    /// Opens the first camera (its light comes on, and the system may ask
    /// for permission): set `OPENPRESENTER_CAMERA_TEST` to run it. Skipped
    /// otherwise (as in CI).
    #[test]
    fn a_real_camera_gives_pictures_at_the_size_asked() {
        if std::env::var_os("OPENPRESENTER_CAMERA_TEST").is_none() || gst::init().is_err() {
            return;
        }
        let monitor = gst::DeviceMonitor::new();
        monitor.add_filter(Some("Video/Source"), None);
        monitor.start().expect("lists devices");
        let camera = monitor.devices().into_iter().next().expect("a camera");
        monitor.stop();
        let (wake, woken) = mpsc::channel();
        let player = LivePlayer::start(
            settings(&device_id(&camera)),
            move || {
                let _ = wake.send(());
            },
            || {},
        )
        .expect("starts");
        let mut size = None;
        while size.is_none() {
            woken
                .recv_timeout(Duration::from_secs(10))
                .expect("a picture arrives");
            if let Some(frame) = player.take_frame() {
                frame.with_pixels(|width, height, _, _| size = Some((width, height)));
            }
        }
        assert_eq!(size, Some((320, 180)));
    }
}
