//! The output window: reacts to keys and finished slide images, and decides
//! what to fade to.
//!
//! Everything here runs on the window thread, which never draws text: slides
//! are drawn ahead of time by `prerender`, and this thread only uploads
//! finished images and starts crossfades. Frames are drawn only while a
//! crossfade runs (render on demand).

use crate::cli::ShowOptions;
use crate::frame_stats::FrameStats;
use crate::gpu::{FrameOutcome, Gpu};
use crate::prerender::{self, Prerenderer};
use crate::show::{Screen, Show};
use model::Slide;
use slide_render::SlideRenderer;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

/// Font size of the debug overlay, in physical pixels.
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

/// A running crossfade.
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

/// Frame-time overlay state, present only with `--debug`.
struct DebugOverlay {
    stats: FrameStats,
    label_renderer: SlideRenderer,
}

/// The application before and after its window exists.
pub struct App {
    options: ShowOptions,
    slides: Arc<[Slide]>,
    proxy: EventLoopProxy<UserEvent>,
    launched: Instant,
    running: Option<Running>,
    /// Set if the app had to stop because of an error.
    pub error: Option<anyhow::Error>,
}

/// Everything that exists once the window is open.
struct Running {
    window: Arc<Window>,
    gpu: Gpu,
    prerenderer: Prerenderer,
    show: Show,
    fade: Duration,
    /// Bumped whenever the output size changes; images from older
    /// generations have the wrong size.
    generation: u64,
    /// Uploaded slide images for the current generation, by slide index.
    textures: HashMap<usize, wgpu::TextureView>,
    /// Slides requested from the drawing thread and not yet received.
    pending: HashSet<usize>,
    /// What the image being shown (or faded to) contains, and its generation.
    shown: (Content, u64),
    transition: Option<Transition>,
    /// True if the last frame drawn was part of a crossfade.
    animating: bool,
    debug: Option<DebugOverlay>,
    launched: Instant,
    startup_logged: bool,
    /// Dropping this lets the keep-awake thread end.
    _keep_awake: mpsc::Sender<()>,
}

impl App {
    /// Prepares the app. The window opens once the event loop starts.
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
        let monitors: Vec<MonitorHandle> = event_loop.available_monitors().collect();
        let monitor = monitors
            .get(self.options.display_index)
            .cloned()
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "display {} not found: {} display(s) connected. Run with --list-displays to see them",
                    self.options.display_index,
                    monitors.len()
                )
            })?;
        tracing::info!(
            display = self.options.display_index,
            name = monitor.name().as_deref().unwrap_or("unknown"),
            "opening output"
        );

        let window = Arc::new(event_loop.create_window(output_window_attributes(&monitor))?);
        #[cfg(target_os = "macos")]
        crate::macos::cover_display(&window)?;
        window.set_cursor_visible(false);

        tracing::debug!(
            elapsed_ms = self.launched.elapsed().as_millis(),
            "window created"
        );
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(event_loop.owned_display_handle()),
            ));
        tracing::debug!(
            elapsed_ms = self.launched.elapsed().as_millis(),
            "graphics instance created"
        );
        let gpu = Gpu::new(&instance, window.clone())?;
        tracing::info!(
            adapter = gpu.adapter_summary(),
            elapsed_ms = self.launched.elapsed().as_millis(),
            "graphics ready"
        );

        let proxy = self.proxy.clone();
        let prerenderer = Prerenderer::start(self.slides.clone(), move |finished| {
            // Fails only if the event loop has already closed; then nobody
            // needs the slide.
            let _ = proxy.send_event(UserEvent::SlideFinished(finished));
        })?;

        let debug = self.options.debug.then(|| DebugOverlay {
            stats: FrameStats::new(Instant::now()),
            label_renderer: SlideRenderer::new(),
        });

        let mut running = Running {
            window,
            gpu,
            prerenderer,
            show: Show::new(self.slides.len()),
            fade: self.options.fade,
            generation: 0,
            textures: HashMap::new(),
            pending: HashSet::new(),
            shown: (Content::Black, 0),
            transition: None,
            animating: false,
            debug,
            launched: self.launched,
            startup_logged: false,
            _keep_awake: keep_display_awake(),
        };
        running.update(Instant::now());
        running.window.request_redraw();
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
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => running.resized(size.width, size.height),
            WindowEvent::RedrawRequested => running.redraw(),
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

impl Running {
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

    fn resized(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.gpu.size() {
            return;
        }
        self.gpu.resize(width, height);
        // Every image now has the wrong size: draw them again. Until they
        // arrive, the old image stays up, stretched.
        self.generation += 1;
        self.textures.clear();
        self.pending.clear();
        tracing::debug!(width, height, "output resized");
        self.update(Instant::now());
        self.window.request_redraw();
    }

    fn slide_finished(&mut self, finished: prerender::Finished) {
        let request = finished.request;
        if request.generation != self.generation {
            return;
        }
        self.pending.remove(&request.slide_index);
        match finished.result {
            Ok(image) => {
                tracing::debug!(
                    slide = request.slide_index,
                    elapsed_ms = finished.elapsed.as_millis(),
                    "slide drawn"
                );
                if self
                    .show
                    .slides_to_prepare()
                    .any(|index| index == request.slide_index)
                {
                    let view = self.gpu.upload(&image);
                    self.textures.insert(request.slide_index, view);
                }
            }
            Err(error) => {
                tracing::error!(slide = request.slide_index, %error, "could not draw slide")
            }
        }
        self.update(Instant::now());
    }

    /// Starts a crossfade if what should be on screen changed and its image
    /// is ready, then asks for nearby slides to be drawn.
    fn update(&mut self, now: Instant) {
        let target = Content::for_screen(self.show.screen());
        let (shown_content, shown_generation) = self.shown;
        let up_to_date = shown_content == target
            && (target == Content::Black || shown_generation == self.generation);

        if !up_to_date {
            let image = match target {
                Content::Black => Some(self.gpu.black()),
                Content::Slide(index) => self.textures.get(&index).cloned(),
            };
            // If the image isn't drawn yet, the old one stays up and this
            // runs again when it arrives.
            if let Some(image) = image {
                if shown_content == target {
                    // Same slide, redrawn for a new size: swap, no fade.
                    self.gpu.set_images(image.clone(), image);
                    self.transition = None;
                } else {
                    let from = match self.transition {
                        // Mid-fade: freeze the current mix so the new fade
                        // starts exactly from what is on screen.
                        Some(transition) if transition.amount(now) < 1.0 => {
                            self.gpu.capture(transition.amount(now))
                        }
                        _ => self.gpu.to_image(),
                    };
                    self.gpu.set_images(from, image);
                    self.transition = Some(Transition {
                        started: now,
                        duration: self.fade,
                    });
                }
                self.shown = (target, self.generation);
                self.window.request_redraw();
            }
        }

        self.prepare_nearby_slides();
    }

    /// Keeps the current, next and previous slides drawn, and forgets others.
    fn prepare_nearby_slides(&mut self) {
        let wanted: Vec<usize> = self.show.slides_to_prepare().collect();
        self.textures.retain(|index, _| wanted.contains(index));
        let (width, height) = self.gpu.size();
        for slide_index in wanted {
            if !self.textures.contains_key(&slide_index) && self.pending.insert(slide_index) {
                self.prerenderer.request(prerender::Request {
                    slide_index,
                    width,
                    height,
                    generation: self.generation,
                });
            }
        }
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let amount = self
            .transition
            .map_or(1.0, |transition| transition.amount(now));

        if let Some(debug) = &mut self.debug
            && let Some(label) = debug.stats.take_label(now)
        {
            match debug.label_renderer.render_label(&label, OVERLAY_FONT_SIZE) {
                Ok(image) => self.gpu.set_overlay(Some(&image)),
                Err(error) => tracing::warn!(%error, "could not draw debug overlay"),
            }
        }

        let outcome = self.gpu.draw(amount);
        let finished = Instant::now();
        let animating = amount < 1.0;

        if let FrameOutcome::Presented { waited } = outcome {
            if let Some(debug) = &mut self.debug {
                let work = (finished - now).saturating_sub(waited);
                debug.stats.record(finished, work, self.animating);
            }
            if !self.startup_logged && matches!(self.shown.0, Content::Slide(_)) {
                self.startup_logged = true;
                tracing::info!(
                    elapsed_ms = self.launched.elapsed().as_millis(),
                    "first slide on screen (fade starting)"
                );
            }
        }

        if animating || outcome == FrameOutcome::Retry {
            self.window.request_redraw();
        } else if self.transition.take().is_some() {
            // Fade done: release the old image.
            let image = self.gpu.to_image();
            self.gpu.set_images(image.clone(), image);
        }
        self.animating = animating;
    }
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
    let attributes = Window::default_attributes().with_title("OpenPresenter");
    if cfg!(target_os = "macos") {
        attributes
            .with_decorations(false)
            .with_resizable(false)
            .with_position(monitor.position())
            .with_inner_size(monitor.size())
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

/// One line describing a display, as printed by `--list-displays`.
pub fn describe_monitor(index: usize, monitor: &MonitorHandle, is_primary: bool) -> String {
    let name = monitor.name().unwrap_or_else(|| "Unknown display".into());
    let size = monitor.size();
    let position = monitor.position();
    let refresh = monitor
        .refresh_rate_millihertz()
        .map(|millihertz| format!(", {} Hz", (millihertz + 500) / 1000))
        .unwrap_or_default();
    let primary = if is_primary { "  [primary]" } else { "" };
    format!(
        "{index}: {name}  {}x{} at ({}, {}){refresh}{primary}",
        size.width, size.height, position.x, position.y
    )
}

/// Event-loop handler for `--list-displays`: prints and exits.
pub struct DisplayLister;

impl ApplicationHandler for DisplayLister {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let primary = event_loop.primary_monitor();
        let mut count = 0;
        for (index, monitor) in event_loop.available_monitors().enumerate() {
            println!(
                "{}",
                describe_monitor(index, &monitor, primary.as_ref() == Some(&monitor))
            );
            count += 1;
        }
        if count == 0 {
            println!("No displays found.");
        }
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
