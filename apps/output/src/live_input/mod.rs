//! Live inputs on a slide (ADR-0013), with GStreamer: a camera
//! or capture card, a display of this computer, or a sound input.
//!
//! A picture goes to an app sink as RGBA at the size the element is shown,
//! like a video's (`crate::video`): only the newest is kept, and the window
//! thread is woken to copy it to the GPU. A sound input plays through Audio
//! Output in a pipeline of its own.
//!
//! Finding a device takes GStreamer up to about 150 ms, so the pipelines
//! are made, run and stopped on a thread of their own: starting or
//! stopping a live input never holds up the window thread. A source that
//! isn't plugged in shows nothing (its texture stays see-through).
//!
//! Displays are captured with each system's own source: `avfvideosrc` in
//! screen mode on macOS (it needs the Screen Recording permission),
//! `d3d11screencapturesrc` on Windows and `ximagesrc` on Linux under X11.
//! Under Wayland apps can't capture a display without asking each time, so
//! nothing shows there.

pub(crate) mod camera_modes;
pub(crate) mod pipelines;

/// Each system's display capture source.
mod screen_source;

use crate::live_input::camera_modes::{best_mode, modes_of};
use crate::live_input::pipelines::{find_device, picture_pipeline, sound_pipeline};
use crate::live_input::screen_source as platform;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What a live input shows and plays.
pub struct LiveSettings {
    /// The picture, if it shows one.
    pub picture: Option<Picture>,
    /// The sound input's id ([`device_id`](crate::audio::output::device_id)), if it plays one.
    pub sound: Option<String>,
    /// How loud: 1.0 as it comes in, 0.0 silent, 2.0 twice as loud.
    pub volume: f64,
    /// Where its sound goes ([`crate::audio::output::AudioOutput::sink`]); `None`
    /// for the computer's default output.
    pub audio_sink: Option<gst::Element>,
    /// The size its pictures are made at, in pixels: the size shown.
    pub size: (u32, u32),
    /// Its pictures go through from the start (see
    /// [`LivePlayer::set_showing`]).
    pub showing: bool,
}

/// Where a live picture comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Picture {
    /// The camera or capture card with this id ([`device_id`](crate::audio::output::device_id)).
    Camera(String),
    /// A display of this computer.
    Screen(Screen),
}

/// A display to capture, as each system's capture source finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// Its place in AppKit's screen list (macOS), its `HMONITOR`
    /// (Windows), or unused (Linux).
    pub index: u64,
    /// Where it is, in physical pixels (Linux under X11): left, top,
    /// width, height.
    pub rect: (i32, i32, u32, u32),
    /// The mouse pointer shows.
    pub pointer: bool,
}

/// One live input. Dropping it closes its devices (on its thread, a moment
/// later).
pub struct LivePlayer {
    latest: Arc<Mutex<Option<gst::Sample>>>,
    /// The picture's valve, once made, and whether pictures go through.
    valve: Arc<Mutex<(Option<gst::Element>, bool)>>,
    /// The sound's volume element, once made; and the volume asked for.
    volume: Arc<Mutex<(Option<gst::Element>, f64)>>,
    stop: Arc<AtomicBool>,
}

impl LivePlayer {
    /// Opens the camera, display or sound input `settings` name on a thread
    /// of its own. `wake` is called (on a GStreamer thread) whenever a new
    /// picture is ready; `audio_lost` once if the Audio Output device fails
    /// (unplugged), which stops the sound.
    pub fn start(
        settings: LiveSettings,
        wake: impl Fn() + Send + Sync + 'static,
        audio_lost: impl Fn() + Send + 'static,
    ) -> std::io::Result<Self> {
        let latest: Arc<Mutex<Option<gst::Sample>>> = Arc::new(Mutex::new(None));
        let volume = Arc::new(Mutex::new((None, settings.volume)));
        let valve = Arc::new(Mutex::new((None, settings.showing)));
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Shared {
            latest: latest.clone(),
            volume: volume.clone(),
            valve: valve.clone(),
            stop: stop.clone(),
        };
        std::thread::Builder::new()
            .name("live-video".into())
            .spawn(move || run(settings, shared, wake, audio_lost))?;
        Ok(Self {
            latest,
            valve,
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

    /// Lets its pictures through (on screen) or drops them as they come
    /// (kept open, ready, ADR-0013): the camera keeps running, so showing
    /// it again takes only its next picture, while a dropped picture costs
    /// no scaling, converting or copying. Hiding forgets the last picture,
    /// so an old one never shows.
    pub fn set_showing(&self, showing: bool) {
        if let Ok(mut valve) = self.valve.lock() {
            if valve.1 == showing {
                return;
            }
            valve.1 = showing;
            if let Some(element) = &valve.0 {
                element.set_property("drop", !showing);
            }
        }
        if !showing && let Ok(mut latest) = self.latest.lock() {
            *latest = None;
        }
    }

    /// The newest picture, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<crate::video::player::Frame> {
        self.latest
            .lock()
            .ok()?
            .take()
            .map(crate::video::player::Frame::from_sample)
    }
}

impl Drop for LivePlayer {
    fn drop(&mut self) {
        // Its thread sees this within 100 ms and closes the devices.
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What a live input's thread shares with its [`LivePlayer`].
struct Shared {
    latest: Arc<Mutex<Option<gst::Sample>>>,
    volume: Arc<Mutex<(Option<gst::Element>, f64)>>,
    valve: Arc<Mutex<(Option<gst::Element>, bool)>>,
    stop: Arc<AtomicBool>,
}

/// The live picture's thread: finds the devices, plays until stopped,
/// then closes them.
fn run(
    settings: LiveSettings,
    shared: Shared,
    wake: impl Fn() + Send + Sync + 'static,
    audio_lost: impl Fn() + Send + 'static,
) {
    let Shared {
        latest,
        volume,
        valve,
        stop,
    } = shared;
    if crate::gstreamer_setup::init().is_err() {
        tracing::error!("couldn't start GStreamer for a live picture");
        return;
    }
    // A camera is asked for the mode that suits the element best: left to
    // itself it may pick one that doesn't (the FaceTime camera picks a
    // 1552 x 1552 square with a broken pixel shape, which comes out
    // squeezed and blurry).
    let source = match &settings.picture {
        Some(Picture::Camera(id)) => find_device("Video/Source", id).and_then(|camera| {
            let mode = camera
                .caps()
                .and_then(|caps| best_mode(&modes_of(&caps), settings.size));
            if let Some(mode) = mode {
                tracing::info!(?mode, "camera mode chosen");
            }
            camera
                .create_element(None)
                .map_err(|error| tracing::error!(%error, "couldn't open the camera"))
                .ok()
                .map(|element| (element, mode))
        }),
        Some(Picture::Screen(screen)) => screen_source(*screen).map(|element| (element, None)),
        None => None,
    };
    let picture = source.and_then(|(source, mode)| {
        picture_pipeline(source, mode, settings.size, &valve, latest, wake)
    });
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
        "live input playing"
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
    tracing::info!("live input stopped");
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

/// The system's source capturing `screen`; `None` where there is none
/// (logged).
fn screen_source(screen: Screen) -> Option<gst::Element> {
    let made = platform::screen_source(screen);
    if let Err(error) = &made {
        tracing::warn!(%error, "can't capture the display here");
    }
    made.ok()
}

#[cfg(test)]
#[path = "../../tests/unit/live_input.rs"]
mod tests;
