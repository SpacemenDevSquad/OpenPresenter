//! The output engine's window thread: output windows (one per assigned
//! display, all showing the same slide), the live state, and the protocol
//! clients.
//!
//! Everything here runs on the window thread, which never draws text and
//! never waits on a socket: slides are drawn ahead of time by `prerender`
//! (once per output size), and clients are served by `server` threads. This
//! thread uploads finished images, starts transitions and answers commands.
//! Frames are drawn only while a crossfade runs (render on demand).
//!
//! - **Single source of truth:** the live state lives here. Commands from
//!   clients and keys on output windows change it, and every change is sent
//!   to every client (ADR-0001).
//! - **In sync:** a new slide only starts fading in once its image is ready
//!   for every open window, and every window uses the same start time.
//! - **Hotplug:** once a second (and right away when the OS moves or resizes
//!   a window, or a display is assigned) the connected displays and
//!   `displays.toml` are checked, and windows are opened or closed to match
//!   (ADR-0003).

pub(crate) mod client_commands;
pub(crate) mod content;
pub(crate) mod display_setup;
pub(crate) mod output_windows;
pub(crate) mod playing;
pub(crate) mod pointer;
pub(crate) mod presentation;
pub(crate) mod previews;
pub(crate) mod redraw;
pub(crate) mod running;
pub(crate) mod shown_text;
pub(crate) mod split;
pub(crate) mod transition;

use crate::app::client_commands::Outcome;
use crate::app::content::image::Content;
use crate::app::display_setup::CHECK_INTERVAL;
use crate::app::redraw::keep_display_awake;
use crate::app::running::Running;
use crate::displays::connected;
use crate::server::ClientEvent;
use crate::slides::prerender::{self, Prerenderer};
use crate::slides::show::Show;
use database::DisplaySetup;
use model::Presentation;
use slide_render::SlideRenderer;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::WindowId;

/// Messages from other threads to the window thread.
#[derive(Debug)]
pub enum UserEvent {
    /// A slide finished drawing in the background.
    SlideFinished(Box<prerender::Finished>),
    /// Playing videos have new pictures (ADR-0011). Sent once until the
    /// window thread takes them, however many videos play (ADR-0011).
    VideoFrame,
    /// A playing video can't be played (ADR-0011): which player.
    VideoFailed(u64),
    /// Sound devices were found, plugged in or out (ADR-0012).
    AudioDevicesChanged,
    /// The chosen sound device failed while a video played (ADR-0012).
    AudioLost,
    /// A client connected, sent a command or left.
    Client(ClientEvent),
    /// A window's display is ready for its next frame (ADR-0002).
    FrameReady(WindowId),
}

/// The application before and after the event loop starts.
pub struct App {
    debug: bool,
    proxy: EventLoopProxy<UserEvent>,
    launched: Instant,
    running: Option<Running>,
    /// Set if the app had to stop because of an error.
    pub error: Option<anyhow::Error>,
}

impl App {
    /// Prepares the app. Windows open once the event loop starts.
    pub fn new(debug: bool, proxy: EventLoopProxy<UserEvent>, launched: Instant) -> Self {
        Self {
            debug,
            proxy,
            launched,
            running: None,
            error: None,
        }
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Running> {
        let proxy = self.proxy.clone();
        let prerenderer = Prerenderer::start(move |finished| {
            // Fails only if the event loop has already closed; then nobody
            // needs the slide.
            let _ = proxy.send_event(UserEvent::SlideFinished(Box::new(finished)));
        })?;
        let mut running = Running {
            gpu: None,
            windows: Vec::new(),
            outputs: Vec::new(),
            splits: HashMap::new(),
            database: None,
            setup: DisplaySetup::default(),
            data_version: None,
            next_check: Instant::now() + CHECK_INTERVAL,
            displays: Vec::new(),
            trials: Vec::new(),
            highlight: None,
            ring: None,
            previews: Vec::new(),
            preview_requests: Vec::new(),
            preview_look: previews::default_look(),
            presentation_name: String::new(),
            presentation: Presentation::default(),
            ccli_license: None,
            slides: Arc::from(Vec::new()),
            slide_sizes: Vec::new(),
            transitions: Vec::new(),
            props: crate::slides::props::Props::default(),
            prop_images: HashMap::new(),
            pending_props: HashSet::new(),
            presentation_version: 0,
            loaded_version: 0,
            show: Show::default(),
            prerenderer,
            generation: 0,
            looks: Vec::new(),
            look_of: HashMap::new(),
            sent_screens: Vec::new(),
            class_changes: crate::slides::classes::ClassChanges::default(),
            live_texts: crate::slides::live_texts::LiveTexts::default(),
            next_clock: None,
            textures: HashMap::new(),
            playing: Vec::new(),
            piece_players: Vec::new(),
            sounds_of: HashMap::new(),
            sounds: Vec::new(),
            live_sounds: Vec::new(),
            live_pool: HashMap::new(),
            output_level: 1.0,
            slide_level: 1.0,
            slide_level_for: None,
            live_sounds_of: HashMap::new(),
            connected: Vec::new(),
            playing_serial: 0,
            playing_for: None,
            next_player: 0,
            reported_playback: None,
            next_playback_report: Instant::now(),
            frames_pending: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            audio: crate::audio::output::AudioOutput::default(),
            proxy: self.proxy.clone(),
            pending: HashSet::new(),
            shown: Content::Black,
            clients: HashMap::new(),
            label_renderer: self.debug.then(SlideRenderer::new),
            badge_renderer: None,
            launched: self.launched,
            startup_logged: false,
            _keep_awake: keep_display_awake(),
        };
        running.load_assignments();
        let connected = connected::connected(event_loop);
        running.refresh_outputs(event_loop, &connected);
        if running.windows.is_empty() {
            tracing::info!("no assigned display is connected: nothing is shown");
        }
        Ok(running)
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        self.error = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.start(event_loop) {
            Ok(running) => self.running = Some(running),
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else {
            return;
        };
        let now = Instant::now();
        if running.trials.iter().any(|(_, ends)| *ends <= now) {
            running.next_check = now;
        }
        if now >= running.next_check {
            running.check_for_changes(event_loop);
            running.next_check = Instant::now() + CHECK_INTERVAL;
        }
        // A text box showing the time of day: its next second.
        if running.next_clock.is_some_and(|tick| tick <= now) {
            running.next_clock = None;
            running.shown_text_changed();
        }
        if !running.preview_requests.is_empty() {
            running.open_previews(event_loop);
        }
        running.retry_previews(now);
        running.hide_idle_pointers(now);
        running.report_playback(now);
        event_loop.set_control_flow(ControlFlow::WaitUntil(running.next_wake()));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            UserEvent::SlideFinished(finished) => running.slide_finished(*finished),
            UserEvent::FrameReady(window_id) => {
                if !running.redraw_preview(window_id) {
                    running.redraw(window_id);
                }
            }
            UserEvent::VideoFrame => running.video_frame(),
            UserEvent::VideoFailed(player) => running.video_failed(player),
            UserEvent::AudioDevicesChanged => running.move_sound(false),
            UserEvent::AudioLost => {
                running.audio.lost();
                running.move_sound(true);
            }
            UserEvent::Client(event) => {
                if running.client_event(event) == Outcome::Shutdown {
                    tracing::info!("shutting down at the operator's request");
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            // Closing the output is the operator's job (ADR-0001), so a
            // window close request (or a stray key) is ignored. A pop-out
            // preview closes, though.
            WindowEvent::CloseRequested => {
                running.close_preview(window_id);
            }
            WindowEvent::Resized(size)
                if running.preview_resized(window_id, size.width, size.height) => {}
            WindowEvent::Resized(size) => {
                running.resized(window_id, size.width, size.height);
                // The OS may have moved the window off a display that was
                // just unplugged: check now instead of within a second.
                running.next_check = Instant::now();
            }
            WindowEvent::Moved(_) => running.next_check = Instant::now(),
            // A preview just shown may have missed its first frame.
            WindowEvent::Focused(true) => {
                running.want_preview_frame(window_id);
            }
            WindowEvent::Occluded(false) => {
                if !running.want_preview_frame(window_id) {
                    running.window_visible(window_id);
                }
            }
            // Drawn once its display has a frame buffer free (ADR-0002).
            WindowEvent::RedrawRequested => {
                if !running.want_preview_frame(window_id) {
                    running.want_frame(window_id);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => running.key_pressed(&event),
            WindowEvent::CursorMoved { position, .. } => {
                running.pointer_moved(window_id, (position.x as f32, position.y as f32));
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => running.clicked(window_id),
            _ => {}
        }
    }
}
