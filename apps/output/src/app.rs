//! The output windows: one per assigned display, all showing the same
//! slide. Reacts to keys and finished slide images, and decides what to
//! fade to.
//!
//! Everything here runs on the window thread, which never draws text: slides
//! are drawn ahead of time by `prerender` (once per output size), and this
//! thread only uploads finished images and starts crossfades. Frames are
//! drawn only while a crossfade runs (render on demand).
//!
//! **In sync:** a new slide only starts fading in once its image is ready
//! for every open window, and every window uses the same start time.
//!
//! **Hotplug:** once a second (and right away when a window is moved or
//! resized by the OS, as macOS does when a display is unplugged) the
//! connected displays and the config file are checked, and windows are
//! opened or closed to match. See ADR-0004.

use crate::cli::ShowOptions;
use crate::config;
use crate::displays::{self, ConnectedDisplay, Geometry};
use crate::frame_stats::FrameStats;
use crate::gpu::{FrameOutcome, Gpu, OutputSurface};
use crate::prerender::{self, Prerenderer};
use crate::show::{Screen, Show};
use model::Slide;
use slide_render::SlideRenderer;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

/// How often connected displays and the config file are checked.
const CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Font size of the debug overlay, in logical pixels (scaled up on
/// high-density displays such as Retina screens).
const OVERLAY_FONT_SIZE: f32 = 22.0;

/// Messages from other threads to the window thread.
#[derive(Debug)]
pub enum UserEvent {
    /// A slide finished drawing in the background.
    SlideFinished(prerender::Finished),
}

/// What an on-screen image shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Slide(usize),
    Black,
}

impl Content {
    fn for_screen(screen: Screen) -> Self {
        match screen {
            Screen::Slide(index) => Self::Slide(index),
            // No backgrounds yet, so "clear" and "black" both mean black.
            Screen::Clear | Screen::Black => Self::Black,
        }
    }
}

/// A slide drawn at one size.
type ImageKey = (usize, (u32, u32));

/// A running crossfade, shared by every output.
#[derive(Debug, Clone, Copy)]
struct Transition {
    started: Instant,
    duration: Duration,
}

impl Transition {
    /// Progress from 0.0 (old image) to 1.0 (new image).
    fn amount(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration.as_secs_f32())
            .min(1.0)
    }
}

/// Where the list of displays to use comes from.
#[derive(Debug, Clone)]
enum Assignments {
    /// `--display` flags: fixed for this run.
    CommandLine(Vec<String>),
    /// `displays.toml`.
    ConfigFile(PathBuf),
}

/// One output window on one display.
struct Output {
    label: String,
    geometry: Geometry,
    surface: OutputSurface,
    /// What this window's "to" image shows at its current size. `None` for
    /// a new or resized window still waiting for its image.
    showing: Option<Content>,
    /// True if the last frame drawn was part of a crossfade.
    animating: bool,
    /// True if a frame was skipped because the window wasn't visible, so it
    /// must be drawn when the window becomes visible.
    missed_frame: bool,
    /// Frame-time statistics, only with `--debug`.
    stats: Option<FrameStats>,
}

impl Output {
    fn window(&self) -> &Arc<Window> {
        self.surface.window()
    }
}

/// The application before and after the event loop starts.
pub struct App {
    options: ShowOptions,
    slides: Arc<[Slide]>,
    proxy: EventLoopProxy<UserEvent>,
    launched: Instant,
    running: Option<Running>,
    /// Set if the app had to stop because of an error.
    pub error: Option<anyhow::Error>,
}

/// Everything that exists once the event loop runs. There may be no output
/// windows at all (nothing assigned or connected).
struct Running {
    /// Created with the first window, since there may be none at startup.
    gpu: Option<Gpu>,
    outputs: Vec<Output>,
    assignments: Assignments,
    /// Labels of the displays that should have an output, if connected.
    wanted: Vec<String>,
    /// Modification time of the config file when it was last read, to
    /// notice edits. `None` if it didn't exist.
    config_modified: Option<SystemTime>,
    /// When displays and the config file are checked next.
    next_check: Instant,
    prerenderer: Prerenderer,
    show: Show,
    fade: Duration,
    /// Bumped whenever the set of output sizes changes, so the drawing
    /// thread can skip requests for sizes no longer needed.
    generation: u64,
    /// Uploaded slide images, by slide and size.
    textures: HashMap<ImageKey, wgpu::TextureView>,
    /// Images requested from the drawing thread and not yet received.
    pending: HashSet<ImageKey>,
    /// What every output shows, or is fading to.
    shown: Content,
    transition: Option<Transition>,
    /// Draws the `--debug` overlay labels.
    label_renderer: Option<SlideRenderer>,
    launched: Instant,
    startup_logged: bool,
    /// Dropping this lets the keep-awake thread end.
    _keep_awake: mpsc::Sender<()>,
}

impl App {
    /// Prepares the app. Windows open once the event loop starts.
    pub fn new(
        options: ShowOptions,
        slides: Vec<Slide>,
        proxy: EventLoopProxy<UserEvent>,
        launched: Instant,
    ) -> Self {
        Self {
            options,
            slides: slides.into(),
            proxy,
            launched,
            running: None,
            error: None,
        }
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Running> {
        let connected = displays::connected(event_loop);
        let assignments = if self.options.displays.is_empty() {
            Assignments::ConfigFile(config::config_path()?)
        } else {
            let labels = self
                .options
                .displays
                .iter()
                .map(|spec| spec.resolve(&connected))
                .collect::<Result<Vec<_>, _>>()?;
            Assignments::CommandLine(labels)
        };

        let proxy = self.proxy.clone();
        let prerenderer = Prerenderer::start(self.slides.clone(), move |finished| {
            // Fails only if the event loop has already closed; then nobody
            // needs the slide.
            let _ = proxy.send_event(UserEvent::SlideFinished(finished));
        })?;

        let mut running = Running {
            gpu: None,
            outputs: Vec::new(),
            wanted: Vec::new(),
            config_modified: None,
            next_check: Instant::now() + CHECK_INTERVAL,
            assignments,
            prerenderer,
            show: Show::new(self.slides.len()),
            fade: self.options.fade,
            generation: 0,
            textures: HashMap::new(),
            pending: HashSet::new(),
            // Outputs start black, then fade to the first slide.
            shown: Content::Black,
            transition: None,
            label_renderer: self.options.debug.then(SlideRenderer::new),
            launched: self.launched,
            startup_logged: false,
            _keep_awake: keep_display_awake(),
        };
        if let Assignments::ConfigFile(path) = &running.assignments {
            running.config_modified = modified_time(path);
        }
        running.load_assignments();
        running.refresh_outputs(event_loop, &connected);
        if running.outputs.is_empty() {
            tracing::info!(
                "no assigned display is connected: nothing is shown. \
                 Assign one with --assign <screen> <display> (see --list-displays)"
            );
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
        if Instant::now() >= running.next_check {
            running.check_for_changes(event_loop);
            running.next_check = Instant::now() + CHECK_INTERVAL;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(running.next_check));
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            UserEvent::SlideFinished(finished) => running.slide_finished(finished),
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                running.resized(window_id, size.width, size.height);
                // The OS may have moved the window off a display that was
                // just unplugged: check now instead of within a second.
                running.next_check = Instant::now();
            }
            WindowEvent::Moved(_) => running.next_check = Instant::now(),
            WindowEvent::Occluded(false) => running.window_visible(window_id),
            WindowEvent::RedrawRequested => running.redraw(window_id),
            WindowEvent::KeyboardInput { event, .. }
                if running.key_pressed(&event) == KeyResult::Quit =>
            {
                event_loop.exit();
            }
            _ => {}
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum KeyResult {
    Continue,
    Quit,
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Next,
    Previous,
    ToggleClear,
    ToggleBlack,
    Quit,
}

/// Maps a key to its action. Includes the keys presentation clickers send:
/// Page Down / Page Up to move, and `.` for their "blank screen" button
/// (PowerPoint's convention).
fn action_for_key(key: Key<&str>) -> Option<KeyAction> {
    match key {
        Key::Named(NamedKey::ArrowRight | NamedKey::Space | NamedKey::PageDown) => {
            Some(KeyAction::Next)
        }
        Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => Some(KeyAction::Previous),
        Key::Named(NamedKey::Escape) => Some(KeyAction::Quit),
        Key::Character(text) if text.eq_ignore_ascii_case("c") => Some(KeyAction::ToggleClear),
        Key::Character(text) if text.eq_ignore_ascii_case("b") || text == "." => {
            Some(KeyAction::ToggleBlack)
        }
        _ => None,
    }
}

/// When a window needs its next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NextRedraw {
    /// Right away: a fade is running, or the surface was just rebuilt.
    Now,
    /// The frame was skipped because the window wasn't visible (for example
    /// a projector still waking up). Draw as soon as it is.
    WhenVisible,
    /// Nothing more to draw until something changes.
    Done,
}

/// Decides when a window needs its next frame, after trying to draw one.
///
/// A skipped frame always waits for the window to become visible, even
/// mid-fade: retrying a hidden window at once would spin the CPU.
fn next_redraw(outcome: FrameOutcome, animating: bool) -> NextRedraw {
    match outcome {
        FrameOutcome::Retry => NextRedraw::Now,
        FrameOutcome::Skipped => NextRedraw::WhenVisible,
        FrameOutcome::Presented { .. } if animating => NextRedraw::Now,
        FrameOutcome::Presented { .. } => NextRedraw::Done,
    }
}

/// Which outputs to close and which displays to open outputs on.
#[derive(Debug, Default, PartialEq, Eq)]
struct OutputChanges {
    /// Labels of open outputs to close.
    close: Vec<String>,
    /// Labels of displays that need a new output.
    open: Vec<String>,
}

/// Works out the changes needed so that exactly the wanted, connected
/// displays have an output. An output whose display moved or changed size
/// is closed and opened again, which also re-requests fullscreen on Wayland.
fn plan_output_changes(
    wanted: &[String],
    connected: &[(String, Geometry)],
    open: &[(String, Geometry)],
) -> OutputChanges {
    let target: Vec<&(String, Geometry)> = connected
        .iter()
        .filter(|(label, _)| wanted.contains(label))
        .collect();
    let close: Vec<String> = open
        .iter()
        .filter(|output| !target.contains(output))
        .map(|(label, _)| label.clone())
        .collect();
    let open_after_close: Vec<&String> = open
        .iter()
        .map(|(label, _)| label)
        .filter(|label| !close.contains(label))
        .collect();
    let open = target
        .iter()
        .map(|(label, _)| label)
        .filter(|label| !open_after_close.contains(label))
        .cloned()
        .collect();
    OutputChanges { close, open }
}

impl Running {
    /// Reads which displays should be used. A broken config file is
    /// reported and treated as "nothing assigned", so nothing is shown by
    /// mistake.
    fn load_assignments(&mut self) {
        self.wanted = match &self.assignments {
            Assignments::CommandLine(labels) => labels.clone(),
            Assignments::ConfigFile(path) => match config::load(path) {
                Ok(assignments) => assignments.assigned_labels(),
                Err(error) => {
                    tracing::error!(%error, "can't use the display assignments; showing nothing");
                    Vec::new()
                }
            },
        };
    }

    /// Re-reads the config file if it changed, then matches the output
    /// windows to the connected displays.
    fn check_for_changes(&mut self, event_loop: &ActiveEventLoop) {
        if let Assignments::ConfigFile(path) = &self.assignments {
            let modified = modified_time(path);
            if modified != self.config_modified {
                tracing::info!("display assignments changed");
                self.config_modified = modified;
                self.load_assignments();
            }
        }
        let connected = displays::connected(event_loop);
        self.refresh_outputs(event_loop, &connected);
    }

    /// Opens and closes output windows so that exactly the wanted,
    /// connected displays have one.
    fn refresh_outputs(&mut self, event_loop: &ActiveEventLoop, connected: &[ConnectedDisplay]) {
        let connected_geometry: Vec<(String, Geometry)> = connected
            .iter()
            .map(|display| (display.label.clone(), display.geometry()))
            .collect();
        let open_geometry: Vec<(String, Geometry)> = self
            .outputs
            .iter()
            .map(|output| (output.label.clone(), output.geometry))
            .collect();
        let changes = plan_output_changes(&self.wanted, &connected_geometry, &open_geometry);
        if changes == OutputChanges::default() {
            return;
        }

        for label in &changes.close {
            tracing::info!(display = %label, "closing output");
        }
        self.outputs
            .retain(|output| !changes.close.contains(&output.label));
        for label in &changes.open {
            let Some(display) = connected.iter().find(|display| &display.label == label) else {
                continue;
            };
            match self.open_output(event_loop, display) {
                Ok(output) => self.outputs.push(output),
                Err(error) => tracing::error!(display = %label, "could not open output: {error:#}"),
            }
        }
        self.sizes_changed();
        self.update(Instant::now());
    }

    fn open_output(
        &mut self,
        event_loop: &ActiveEventLoop,
        target: &ConnectedDisplay,
    ) -> anyhow::Result<Output> {
        tracing::info!(display = %target.label, "opening output");
        let window = Arc::new(event_loop.create_window(output_window_attributes(&target.monitor))?);
        #[cfg(target_os = "macos")]
        crate::macos::cover_display(&window, &target.monitor)?;
        window.set_cursor_visible(false);
        window.set_visible(true);

        let surface = match &mut self.gpu {
            Some(gpu) => gpu.create_surface(window.clone())?,
            None => {
                let instance = wgpu::Instance::new(
                    wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
                        event_loop.owned_display_handle(),
                    )),
                );
                let (gpu, surface) = Gpu::new(instance, window.clone())?;
                tracing::info!(
                    adapter = gpu.adapter_summary(),
                    elapsed_ms = self.launched.elapsed().as_millis(),
                    "graphics ready"
                );
                self.gpu = Some(gpu);
                surface
            }
        };
        window.request_redraw();
        Ok(Output {
            label: target.label.clone(),
            geometry: target.geometry(),
            surface,
            showing: None,
            animating: false,
            missed_frame: false,
            stats: self
                .label_renderer
                .is_some()
                .then(|| FrameStats::new(Instant::now())),
        })
    }

    fn key_pressed(&mut self, event: &KeyEvent) -> KeyResult {
        // Ignore auto-repeat so holding a key can't race through a song.
        if event.state != ElementState::Pressed || event.repeat {
            return KeyResult::Continue;
        }
        match action_for_key(event.logical_key.as_ref()) {
            Some(KeyAction::Next) => self.show.next(),
            Some(KeyAction::Previous) => self.show.previous(),
            Some(KeyAction::ToggleClear) => self.show.toggle_clear(),
            Some(KeyAction::ToggleBlack) => self.show.toggle_black(),
            Some(KeyAction::Quit) => return KeyResult::Quit,
            None => return KeyResult::Continue,
        }
        self.update(Instant::now());
        KeyResult::Continue
    }

    fn resized(&mut self, window_id: WindowId, width: u32, height: u32) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        let Some(output) = self
            .outputs
            .iter_mut()
            .find(|output| output.window().id() == window_id)
        else {
            return;
        };
        if !output.surface.resize(gpu, width, height) {
            return;
        }
        // Its image now has the wrong size. Until the redrawn one arrives,
        // the old image stays up, stretched.
        output.showing = None;
        output.window().request_redraw();
        tracing::debug!(display = %output.label, width, height, "output resized");
        self.sizes_changed();
        self.update(Instant::now());
    }

    /// Called when outputs open, close or change size: queued drawings for
    /// sizes no longer in use can be skipped, and missing ones requested.
    fn sizes_changed(&mut self) {
        self.generation += 1;
        self.pending.clear();
    }

    fn slide_finished(&mut self, finished: prerender::Finished) {
        let request = finished.request;
        let key = (request.slide_index, (request.width, request.height));
        if request.generation == self.generation {
            self.pending.remove(&key);
        }
        match finished.result {
            Ok(image) => {
                tracing::debug!(
                    slide = request.slide_index,
                    width = request.width,
                    height = request.height,
                    elapsed_ms = finished.elapsed.as_millis(),
                    "slide drawn"
                );
                if let Some(gpu) = &self.gpu
                    && self.wanted_images().contains(&key)
                    && !self.textures.contains_key(&key)
                {
                    self.textures.insert(key, gpu.upload(&image));
                }
            }
            Err(error) => {
                tracing::error!(slide = request.slide_index, %error, "could not draw slide")
            }
        }
        self.update(Instant::now());
    }

    /// The image of `content` at `size`, if it's ready.
    fn image(&self, content: Content, size: (u32, u32)) -> Option<wgpu::TextureView> {
        match content {
            Content::Black => self.gpu.as_ref().map(Gpu::black),
            Content::Slide(index) => self.textures.get(&(index, size)).cloned(),
        }
    }

    /// Starts a crossfade on every output if what should be on screen
    /// changed and its image is ready everywhere, brings new or resized
    /// outputs up to date, then asks for nearby slides to be drawn.
    fn update(&mut self, now: Instant) {
        let target = Content::for_screen(self.show.screen());

        if target != self.shown
            && self
                .outputs
                .iter()
                .all(|output| self.image(target, output.surface.size()).is_some())
        {
            let fading_amount = self
                .transition
                .map(|transition| transition.amount(now))
                .filter(|amount| *amount < 1.0);
            for index in 0..self.outputs.len() {
                let size = self.outputs[index].surface.size();
                let (Some(image), Some(gpu)) = (self.image(target, size), &self.gpu) else {
                    continue;
                };
                let output = &mut self.outputs[index];
                let from = match fading_amount {
                    // Mid-fade: freeze the current mix so the new fade
                    // starts exactly from what is on screen.
                    Some(amount) if output.showing.is_some() => output.surface.capture(gpu, amount),
                    _ => output.surface.to_image(),
                };
                output.surface.set_images(gpu, from, image);
                output.showing = Some(target);
                output.window().request_redraw();
            }
            self.shown = target;
            self.transition = Some(Transition {
                started: now,
                duration: self.fade,
            });
        }

        // New or resized outputs: cut straight to what the others show.
        for index in 0..self.outputs.len() {
            if self.outputs[index].showing == Some(self.shown) {
                continue;
            }
            let size = self.outputs[index].surface.size();
            let (Some(image), Some(gpu)) = (self.image(self.shown, size), &self.gpu) else {
                continue;
            };
            let output = &mut self.outputs[index];
            output.surface.set_images(gpu, image.clone(), image);
            output.showing = Some(self.shown);
            output.window().request_redraw();
        }

        self.prepare_nearby_slides();
    }

    /// Every slide image worth having right now: the current, next and
    /// previous slides at each output size, most urgent first.
    fn wanted_images(&self) -> Vec<ImageKey> {
        let mut sizes: Vec<(u32, u32)> = Vec::new();
        for output in &self.outputs {
            let size = output.surface.size();
            if !sizes.contains(&size) {
                sizes.push(size);
            }
        }
        let mut wanted = Vec::new();
        for slide_index in self.show.slides_to_prepare() {
            for size in &sizes {
                wanted.push((slide_index, *size));
            }
        }
        wanted
    }

    /// Keeps the wanted images drawn, and forgets the others.
    fn prepare_nearby_slides(&mut self) {
        let wanted = self.wanted_images();
        self.textures.retain(|key, _| wanted.contains(key));
        for key in wanted {
            if !self.textures.contains_key(&key) && self.pending.insert(key) {
                let (slide_index, (width, height)) = key;
                self.prerenderer.request(prerender::Request {
                    slide_index,
                    width,
                    height,
                    generation: self.generation,
                });
            }
        }
    }

    fn redraw(&mut self, window_id: WindowId) {
        let now = Instant::now();
        let amount = self
            .transition
            .map_or(1.0, |transition| transition.amount(now));
        let Some(gpu) = &self.gpu else {
            return;
        };
        let label_renderer = &mut self.label_renderer;
        let Some(output) = self
            .outputs
            .iter_mut()
            .find(|output| output.window().id() == window_id)
        else {
            return;
        };

        if let (Some(stats), Some(renderer)) = (&mut output.stats, label_renderer)
            && let Some(label) = stats.take_label(now)
        {
            let font_size = OVERLAY_FONT_SIZE * output.window().scale_factor() as f32;
            match renderer.render_label(&label, font_size) {
                Ok(image) => output.surface.set_overlay(gpu, Some(&image)),
                Err(error) => tracing::warn!(%error, "could not draw debug overlay"),
            }
        }

        let outcome = output.surface.draw(gpu, amount);
        let finished = Instant::now();
        let animating = amount < 1.0;

        if let FrameOutcome::Presented { waited } = outcome {
            if let Some(stats) = &mut output.stats {
                let work = (finished - now).saturating_sub(waited);
                stats.record(finished, work, output.animating);
            }
            if !self.startup_logged && matches!(output.showing, Some(Content::Slide(_))) {
                self.startup_logged = true;
                tracing::info!(
                    elapsed_ms = self.launched.elapsed().as_millis(),
                    "first slide on screen (fade starting)"
                );
            }
        }

        output.missed_frame = false;
        match next_redraw(outcome, animating) {
            NextRedraw::Now => output.window().request_redraw(),
            NextRedraw::WhenVisible => output.missed_frame = true,
            NextRedraw::Done => {
                // Fade done on this output: release the old image.
                output.surface.settle(gpu);
            }
        }
        output.animating = animating;
    }

    /// The OS says a window became visible: draw the frame it missed.
    fn window_visible(&mut self, window_id: WindowId) {
        if let Some(output) = self
            .outputs
            .iter_mut()
            .find(|output| output.window().id() == window_id)
            && output.missed_frame
        {
            tracing::debug!(display = %output.label, "window visible again, drawing missed frame");
            output.window().request_redraw();
        }
    }
}

/// When a file was last changed, or `None` if it doesn't exist (or the OS
/// can't say).
fn modified_time(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// Window settings that make the output cover `monitor`.
///
/// On Windows and Linux this is winit's borderless fullscreen (on Wayland, a
/// fullscreen-on-output request). On macOS that would be the system's own
/// fullscreen mode, which can show the menu bar on the projector, so the
/// window is instead a borderless window placed on the display and then
/// raised by `macos::cover_display`. That is plain text, not a doc link,
/// because the `macos` module only exists in macOS builds and the docs are
/// also built on Linux.
fn output_window_attributes(monitor: &MonitorHandle) -> winit::window::WindowAttributes {
    // Hidden until it is in place, so it never flashes up somewhere else.
    let attributes = Window::default_attributes()
        .with_title("OpenPresenter")
        .with_visible(false);
    if cfg!(target_os = "macos") {
        // Placed and sized by `macos::cover_display`.
        attributes.with_decorations(false).with_resizable(false)
    } else {
        attributes.with_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))))
    }
}

/// Keeps the display from sleeping until the returned sender is dropped.
///
/// Runs on its own thread because on Linux this talks to D-Bus, which can
/// take a moment, and startup must not wait for it. On Windows the request
/// belongs to the thread that made it, so that thread stays alive.
fn keep_display_awake() -> mpsc::Sender<()> {
    let (stop, stopped) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("keep-awake".into())
        .spawn(move || {
            let guard = keepawake::Builder::default()
                .display(true)
                .idle(true)
                .reason("Showing slides")
                .app_name("OpenPresenter")
                .app_reverse_domain("org.openpresenter.OpenPresenter")
                .create();
            match &guard {
                Ok(_) => tracing::debug!("display will stay awake"),
                Err(error) => {
                    tracing::warn!(%error, "could not keep the display awake; it may sleep");
                }
            }
            // Blocks until the sender is dropped (app closing).
            let _ = stopped.recv();
            drop(guard);
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not start keep-awake thread; the display may sleep");
    }
    stop
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(x: i32, width: u32) -> Geometry {
        Geometry {
            x,
            y: 0,
            width,
            height: 768,
        }
    }

    fn labels(labels: &[&str]) -> Vec<String> {
        labels.iter().map(|label| label.to_string()).collect()
    }

    #[test]
    fn clear_and_black_both_show_black() {
        assert_eq!(Content::for_screen(Screen::Clear), Content::Black);
        assert_eq!(Content::for_screen(Screen::Black), Content::Black);
        assert_eq!(Content::for_screen(Screen::Slide(3)), Content::Slide(3));
    }

    #[test]
    fn transition_progress() {
        let start = Instant::now();
        let transition = Transition {
            started: start,
            duration: Duration::from_millis(400),
        };
        assert_eq!(transition.amount(start), 0.0);
        assert!((transition.amount(start + Duration::from_millis(100)) - 0.25).abs() < 1e-6);
        assert_eq!(transition.amount(start + Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn keyboard_and_clicker_keys() {
        let named = |key| action_for_key(Key::Named(key));
        let character = |text| action_for_key(Key::Character(text));
        assert_eq!(named(NamedKey::ArrowRight), Some(KeyAction::Next));
        assert_eq!(named(NamedKey::Space), Some(KeyAction::Next));
        assert_eq!(named(NamedKey::PageDown), Some(KeyAction::Next));
        assert_eq!(named(NamedKey::ArrowLeft), Some(KeyAction::Previous));
        assert_eq!(named(NamedKey::PageUp), Some(KeyAction::Previous));
        assert_eq!(named(NamedKey::Escape), Some(KeyAction::Quit));
        assert_eq!(character("c"), Some(KeyAction::ToggleClear));
        assert_eq!(character("C"), Some(KeyAction::ToggleClear));
        assert_eq!(character("b"), Some(KeyAction::ToggleBlack));
        assert_eq!(character("B"), Some(KeyAction::ToggleBlack));
        assert_eq!(character("."), Some(KeyAction::ToggleBlack));
        assert_eq!(character("x"), None);
        assert_eq!(named(NamedKey::Enter), None);
    }

    #[test]
    fn zero_length_transition_is_a_cut() {
        let start = Instant::now();
        let transition = Transition {
            started: start,
            duration: Duration::ZERO,
        };
        assert_eq!(transition.amount(start), 1.0);
    }

    #[test]
    fn a_skipped_frame_is_redrawn_once_the_window_is_visible() {
        // Regression: a projector plugged back in stayed black until the
        // next key press. Its window was still hidden when the slide was
        // ready, the frame was skipped, and nothing asked for it again.
        let presented = FrameOutcome::Presented {
            waited: Duration::ZERO,
        };
        assert_eq!(
            next_redraw(FrameOutcome::Skipped, false),
            NextRedraw::WhenVisible
        );
        // Mid-fade too: retrying a hidden window at once would spin the CPU.
        assert_eq!(
            next_redraw(FrameOutcome::Skipped, true),
            NextRedraw::WhenVisible
        );
        assert_eq!(next_redraw(FrameOutcome::Retry, false), NextRedraw::Now);
        assert_eq!(next_redraw(presented, true), NextRedraw::Now);
        assert_eq!(next_redraw(presented, false), NextRedraw::Done);
    }

    #[test]
    fn nothing_wanted_means_no_outputs() {
        let connected = vec![("PJ".to_string(), geometry(0, 1024))];
        assert_eq!(
            plan_output_changes(&[], &connected, &[]),
            OutputChanges::default()
        );
    }

    #[test]
    fn opens_only_wanted_connected_displays() {
        let connected = vec![
            ("Built-in".to_string(), geometry(0, 3456)),
            ("PJ".to_string(), geometry(-1024, 1024)),
        ];
        assert_eq!(
            plan_output_changes(&labels(&["PJ", "Hall TV"]), &connected, &[]),
            OutputChanges {
                close: vec![],
                open: labels(&["PJ"]),
            }
        );
    }

    #[test]
    fn closes_outputs_of_unplugged_or_unassigned_displays() {
        let connected = vec![("PJ".to_string(), geometry(0, 1024))];
        let open = vec![
            ("PJ".to_string(), geometry(0, 1024)),
            ("TV".to_string(), geometry(1024, 1920)),
        ];
        assert_eq!(
            plan_output_changes(&labels(&["PJ", "TV"]), &connected, &open),
            OutputChanges {
                close: labels(&["TV"]),
                open: vec![],
            }
        );
        assert_eq!(
            plan_output_changes(&[], &connected, &open[..1]),
            OutputChanges {
                close: labels(&["PJ"]),
                open: vec![],
            }
        );
    }

    #[test]
    fn reopens_an_output_whose_display_moved_or_resized() {
        let open = vec![("PJ".to_string(), geometry(0, 1024))];
        let connected = vec![("PJ".to_string(), geometry(0, 1920))];
        assert_eq!(
            plan_output_changes(&labels(&["PJ"]), &connected, &open),
            OutputChanges {
                close: labels(&["PJ"]),
                open: labels(&["PJ"]),
            }
        );
    }

    #[test]
    fn unchanged_outputs_are_left_alone() {
        let both = vec![("PJ".to_string(), geometry(0, 1024))];
        assert_eq!(
            plan_output_changes(&labels(&["PJ"]), &both, &both),
            OutputChanges::default()
        );
    }
}
