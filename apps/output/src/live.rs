//! Live inputs on a slide (ADR-0073, ADR-0076), with GStreamer: a camera
//! or capture card, a display of this computer, or a sound input.
//!
//! A picture goes to an app sink as RGBA at the size the element is shown,
//! like a video's (`video.rs`): only the newest is kept, and the window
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

use crate::audio::device_id;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What a live input shows and plays.
pub struct LiveSettings {
    /// The picture, if it shows one.
    pub picture: Option<Picture>,
    /// The sound input's id ([`device_id`]), if it plays one.
    pub sound: Option<String>,
    /// How loud: 1.0 as it comes in, 0.0 silent, 2.0 twice as loud.
    pub volume: f64,
    /// Where its sound goes ([`crate::audio::AudioOutput::sink`]); `None`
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
    /// The camera or capture card with this id ([`device_id`]).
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
    /// (kept open, ready, ADR-0078): the camera keeps running, so showing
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

/// The device of `class` whose id is `id`, if it is plugged in.
fn find_device(class: &str, id: &str) -> Option<gst::Device> {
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

/// The system's source capturing `screen`; `None` where there is none
/// (logged).
fn screen_source(screen: Screen) -> Option<gst::Element> {
    let made = platform::screen_source(screen);
    if let Err(error) = &made {
        tracing::warn!(%error, "can't capture the display here");
    }
    made.ok()
}

/// Each system's display capture source.
mod platform {
    use super::Screen;
    use gstreamer as gst;

    #[cfg(target_os = "macos")]
    pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
        Ok(gst::ElementFactory::make("avfvideosrc")
            .property("capture-screen", true)
            .property("capture-screen-cursor", screen.pointer)
            .property("device-index", i32::try_from(screen.index)?)
            .build()?)
    }

    #[cfg(target_os = "windows")]
    pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
        Ok(gst::ElementFactory::make("d3d11screencapturesrc")
            .property("monitor-handle", screen.index)
            .property("show-cursor", screen.pointer)
            .build()?)
    }

    #[cfg(target_os = "linux")]
    pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            anyhow::bail!("Wayland doesn't let apps capture a display");
        }
        let (left, top, width, height) = screen.rect;
        let (left, top) = (u32::try_from(left)?, u32::try_from(top)?);
        Ok(gst::ElementFactory::make("ximagesrc")
            .property("startx", left)
            .property("starty", top)
            .property("endx", left + width.saturating_sub(1))
            .property("endy", top + height.saturating_sub(1))
            .property("show-pointer", screen.pointer)
            .property("use-damage", false)
            .build()?)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    pub fn screen_source(_screen: Screen) -> anyhow::Result<gst::Element> {
        anyhow::bail!("no display capture on this system")
    }
}

/// A camera mode: a size and frame rate it can give pictures at.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mode {
    width: u32,
    height: u32,
    /// Pictures a second.
    rate: gst::Fraction,
}

impl Mode {
    fn per_second(&self) -> f64 {
        f64::from(self.rate.numer()) / f64::from(self.rate.denom().max(1))
    }
}

/// The modes a camera offers in plain memory (not ones only for OpenGL),
/// each at its fastest rate up to 60 a second.
fn modes_of(caps: &gst::Caps) -> Vec<Mode> {
    let mut modes = Vec::new();
    for (structure, features) in caps.iter_with_features() {
        if structure.name() != "video/x-raw"
            || !(features.is_any() || features.contains("memory:SystemMemory"))
        {
            continue;
        }
        let (Ok(width), Ok(height)) = (
            structure.get::<i32>("width"),
            structure.get::<i32>("height"),
        ) else {
            continue;
        };
        let rates: Vec<gst::Fraction> =
            if let Ok(rate) = structure.get::<gst::Fraction>("framerate") {
                vec![rate]
            } else if let Ok(range) = structure.get::<gst::FractionRange>("framerate") {
                vec![range.min(), range.max()]
            } else if let Ok(list) = structure.get::<gst::List>("framerate") {
                list.iter()
                    .filter_map(|value| value.get::<gst::Fraction>().ok())
                    .collect()
            } else {
                Vec::new()
            };
        let sixty = gst::Fraction::new(60, 1);
        let Some(rate) = rates
            .into_iter()
            .filter(|rate| *rate <= sixty && rate.numer() > 0)
            .max()
        else {
            continue;
        };
        if let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) {
            modes.push(Mode {
                width,
                height,
                rate,
            });
        }
    }
    modes
}

/// The mode that suits an element shown at `shown` best: the shape closest
/// to its own (so nothing is squeezed), then the smallest that is still at
/// least as large as it is shown (or else the largest), then the fastest.
fn best_mode(modes: &[Mode], shown: (u32, u32)) -> Option<Mode> {
    let (shown_width, shown_height) = (shown.0.max(1), shown.1.max(1));
    let wanted = f64::from(shown_width) / f64::from(shown_height);
    // How far a mode's shape is from the element's, in steps of 2%: shapes
    // that close count as the same.
    let shape = |mode: &Mode| {
        let ratio = f64::from(mode.width) / f64::from(mode.height.max(1));
        ((ratio / wanted).ln().abs() / 0.02).floor() as u64
    };
    let large_enough = |mode: &Mode| mode.width >= shown_width && mode.height >= shown_height;
    let area = |mode: &Mode| u64::from(mode.width) * u64::from(mode.height);
    modes.iter().copied().min_by(|a, b| {
        shape(a)
            .cmp(&shape(b))
            .then_with(|| match (large_enough(a), large_enough(b)) {
                (true, true) => area(a).cmp(&area(b)),
                (false, false) => area(b).cmp(&area(a)),
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
            })
            .then_with(|| b.per_second().total_cmp(&a.per_second()))
    })
}

/// A picture source (in `mode`, for a camera) → its pixels made square →
/// scale to `size` → convert to RGBA → app sink, playing. It is scaled
/// before it is converted, so the conversion has fewer pixels to do.
fn picture_pipeline(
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
        // Off screen, pictures stop here (ADR-0078).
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
            picture: Some(Picture::Camera(camera.into())),
            sound: None,
            volume: 1.0,
            audio_sink: None,
            size: (320, 180),
            showing: true,
        }
    }

    fn mode(width: u32, height: u32, rate: i32) -> Mode {
        Mode {
            width,
            height,
            rate: gst::Fraction::new(rate, 1),
        }
    }

    #[test]
    fn the_camera_mode_fits_the_elements_shape_and_size() {
        // The FaceTime camera's modes.
        let modes = [
            mode(1552, 1552, 30),
            mode(1328, 1760, 30),
            mode(640, 480, 30),
            mode(1280, 720, 30),
            mode(1920, 1080, 30),
        ];
        assert_eq!(best_mode(&modes, (1600, 900)), Some(mode(1920, 1080, 30)));
        assert_eq!(
            best_mode(&modes, (640, 360)),
            Some(mode(1280, 720, 30)),
            "the smallest that is large enough"
        );
        assert_eq!(best_mode(&modes, (800, 800)), Some(mode(1552, 1552, 30)));
        assert_eq!(best_mode(&modes, (400, 300)), Some(mode(640, 480, 30)));
        assert_eq!(
            best_mode(&[mode(1920, 1080, 30), mode(1920, 1080, 60)], (1920, 1080)),
            Some(mode(1920, 1080, 60))
        );
        assert_eq!(best_mode(&[], (1920, 1080)), None);
    }

    #[test]
    fn modes_are_read_from_a_cameras_caps() {
        if crate::gstreamer_setup::init().is_err() {
            return;
        }
        let caps: gst::Caps =
            "video/x-raw(memory:GLMemory), width=1920, height=1080, framerate=30/1; \
             video/x-raw, width=1920, height=1080, framerate=[ 15/1, 30/1 ]; \
             video/x-raw, width=640, height=480, framerate={ 15/1, 120/1 }"
                .parse()
                .expect("caps");
        assert_eq!(modes_of(&caps), [mode(1920, 1080, 30), mode(640, 480, 15)]);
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
        if std::env::var_os("OPENPRESENTER_CAMERA_TEST").is_none()
            || crate::gstreamer_setup::init().is_err()
        {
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
