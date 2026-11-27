//! The output engine's window thread: output windows (one per assigned
//! display, all showing the same slide), the live state, and the protocol
//! clients.
//!
//! Everything here runs on the window thread, which never draws text and
//! never waits on a socket: slides are drawn ahead of time by `prerender`
//! (once per output size), and clients are served by `server` threads. This
//! thread uploads finished images, starts crossfades and answers commands.
//! Frames are drawn only while a crossfade runs (render on demand).
//!
//! - **Single source of truth:** the live state lives here. Commands from
//!   clients and keys on output windows change it, and every change is sent
//!   to every client (ADR-0005).
//! - **In sync:** a new slide only starts fading in once its image is ready
//!   for every open window, and every window uses the same start time.
//! - **Hotplug:** once a second (and right away when the OS moves or resizes
//!   a window, or a display is assigned) the connected displays and
//!   `displays.toml` are checked, and windows are opened or closed to match
//!   (ADR-0004).

use crate::displays::{self, ConnectedDisplay, Geometry};
use crate::frame_stats::FrameStats;
use crate::gpu::{Corner, FrameOutcome, Gpu, OutputSurface};
use crate::prerender::{self, Prerenderer};
use crate::ring;
use crate::server::{ClientEvent, ClientId};
use crate::show::Show;
use database::{Database, DisplaySetup};
use model::{Presentation, Slide, SlideSize};
use protocol::{
    Command, DISPLAY_TRIAL_SECONDS, DisplayInfo, Event, OutputState, PROTOCOL_VERSION,
    ServerMessage,
};
use slide_render::SlideRenderer;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

/// How often connected displays and the database are checked.
const CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Crossfade length when nothing else says (fading to black, or a deck
/// without its own fade time).
const FADE: Duration = Duration::from_millis(model::DEFAULT_FADE_MS as u64);

/// How long the mouse pointer and the ✕ stay visible on an output window
/// after the mouse last moved over it.
const CURSOR_IDLE: Duration = Duration::from_secs(3);

/// Font size of the ✕ that removes a display, in logical pixels.
const CLOSE_BUTTON_FONT_SIZE: f32 = 40.0;

/// The screen added displays go on (ADR-0004). Named screens with their own
/// content come later.
const AUDIENCE_SCREEN: &str = "Audience";

/// Font size of the debug overlay, in logical pixels (scaled up on
/// high-density displays such as Retina screens).
const OVERLAY_FONT_SIZE: f32 = 22.0;

/// Messages from other threads to the window thread.
#[derive(Debug)]
pub enum UserEvent {
    /// A slide finished drawing in the background.
    SlideFinished(Box<prerender::Finished>),
    /// Playing videos have new pictures (ADR-0037). Sent once until the
    /// window thread takes them, however many videos play (ADR-0053).
    VideoFrame,
    /// A playing video can't be played (ADR-0039): which player.
    VideoFailed(u64),
    /// Sound devices were found, plugged in or out (ADR-0046).
    AudioDevicesChanged,
    /// The chosen sound device failed while a video played (ADR-0046).
    AudioLost,
    /// A client connected, sent a command or left.
    Client(ClientEvent),
}

/// The size a video's pictures are made at (ADR-0053): the size it is
/// shown at, but never larger than the video itself, in even pixels.
fn made_size(video: (u32, u32), shown: (u32, u32)) -> (u32, u32) {
    let even = |side: u32| (side.max(2) + 1) & !1;
    if shown.0 == 0 || shown.1 == 0 {
        return (even(video.0), even(video.1));
    }
    (
        even(shown.0.min(video.0.max(2))),
        even(shown.1.min(video.1.max(2))),
    )
}

/// What an on-screen image shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    /// A slide of one presentation (the version tells presentations apart).
    Slide {
        presentation_version: u64,
        index: usize,
    },
    Black,
}

/// A slide's image on the GPU.
enum SlideImage {
    /// One image.
    Plain(wgpu::TextureView),
    /// A slide with moving elements (ADR-0037, ADR-0053): still images
    /// and the moving pieces between them, bottom to top.
    Moving {
        draws: Vec<GpuDraw>,
        pieces: Vec<Piece>,
    },
}

/// One step of drawing a slide with moving elements.
enum GpuDraw {
    /// A still image.
    Still(wgpu::TextureView),
    /// The moving piece with this index (into `SlideImage::Moving::pieces`,
    /// and the playing list while the slide is on screen).
    Piece(usize),
}

/// A moving element of a slide and where it goes (pixels: left, top,
/// width, height).
#[derive(Debug, Clone)]
struct Piece {
    rect: [f32; 4],
    /// How far it is turned clockwise, in degrees (ADR-0060).
    rotation: f32,
    /// How much of its picture is cut off on each side, as fractions
    /// (ADR-0077).
    crop: [f32; 4],
    source: PieceSource,
}

/// What moves: a video, or an animated GIF (ADR-0054).
#[derive(Debug, Clone)]
enum PieceSource {
    Video(VideoPiece),
    Gif {
        image: model::ImageId,
        /// Its size in pixels.
        size: (u32, u32),
    },
    /// A camera's live picture (ADR-0073).
    Live(LivePiece),
}

/// What to show for a live picture (ADR-0073, ADR-0076).
#[derive(Debug, Clone, PartialEq)]
struct LivePiece {
    /// Where it comes from; `None` if none is chosen (nothing shows).
    picture: Option<LivePicture>,
    /// How much its colors are multiplied by (ADR-0041).
    brightness: f32,
}

/// Where a live picture comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum LivePicture {
    /// The camera or capture card with this id.
    Camera(String),
    /// The display with this label, with or without the mouse pointer.
    Display { label: String, pointer: bool },
}

/// A camera or display the playlist or a screen uses, kept open all the
/// time (ADR-0078) so it shows the moment its slide goes live. Off screen
/// its pictures are dropped as they come.
struct WarmLive {
    player: crate::live::LivePlayer,
    /// The size its pictures are made at: the largest it is shown at.
    size: (u32, u32),
}

/// A live sound input playing while its slide is live (ADR-0076).
struct LiveSound {
    /// Which input: it keeps playing when the next slide has it too.
    device: String,
    volume: f64,
    /// `None` if it couldn't start (logged).
    player: Option<crate::live::LivePlayer>,
    /// Where its sound goes (ADR-0046).
    route: crate::audio::Route,
}

/// A sound playing while its slide is live (ADR-0055).
struct Sound {
    /// Which sound: it keeps playing when the next slide has it too.
    media: model::MediaId,
    file: Option<std::path::PathBuf>,
    /// `None` if it couldn't start (logged).
    player: Option<crate::video::Player>,
    /// Where its sound goes (ADR-0046).
    route: crate::audio::Route,
    /// How much its sound is multiplied by, before Audio Output's volume
    /// (ADR-0080).
    volume: f64,
}

/// Tells players apart: the same video or GIF keeps playing when the next
/// slide has it too.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PieceKey {
    Video(model::MediaId),
    Gif(model::ImageId),
    /// A live picture: the same source keeps playing when the next slide
    /// shows it too.
    Live(Option<LivePicture>),
}

impl PieceSource {
    fn key(&self) -> PieceKey {
        match self {
            Self::Video(video) => PieceKey::Video(video.media.clone()),
            Self::Gif { image, .. } => PieceKey::Gif(image.clone()),
            Self::Live(live) => PieceKey::Live(live.picture.clone()),
        }
    }

    /// How much its colors are multiplied by (ADR-0041; GIFs as they are).
    fn brightness(&self) -> f32 {
        match self {
            Self::Video(video) => video.brightness,
            Self::Gif { .. } => 1.0,
            Self::Live(live) => live.brightness,
        }
    }
}

/// What to play for a video on a slide.
#[derive(Debug, Clone)]
struct VideoPiece {
    /// Which video.
    media: model::MediaId,
    /// `None` if the file is missing.
    file: Option<std::path::PathBuf>,
    /// Its size in pixels, as recorded.
    size: (u32, u32),
    looping: bool,
    /// The parts that play (ADR-0042, ADR-0044).
    trim: crate::video::Trim,
    state: model::MediaState,
    /// How much its colors are multiplied by (ADR-0041).
    brightness: f32,
    /// How much its sound is multiplied by (ADR-0045).
    volume: f64,
}

/// A video or GIF being played (ADR-0037, ADR-0054): one decoder for every
/// output, its pictures in one texture.
struct Playing {
    /// Tells its reports (it failed) from other players'.
    id: u64,
    /// Which video or GIF. While its slide stays live a video keeps playing
    /// the same file, even if it was converted meanwhile (ADR-0040).
    key: PieceKey,
    /// The GIF's player (then `player` is `None`).
    gif: Option<crate::gif::GifPlayer>,
    /// A live picture's source (then `player` is `None`): its pictures
    /// come from the kept-open player in `live_pool` (ADR-0078).
    live: Option<LivePicture>,
    /// How much its sound is multiplied by, before Audio Output's volume
    /// (ADR-0080).
    volume: f64,
    /// Its file, `None` if missing (to tell a missing file from one that
    /// can't play).
    file: Option<std::path::PathBuf>,
    /// `None` once it failed: its texture then shows a message.
    player: Option<crate::video::Player>,
    texture: crate::gpu::VideoTexture,
    /// Converted yet, or kept as it was: what the message says.
    state: model::MediaState,
    /// Where its sound goes (ADR-0046).
    route: crate::audio::Route,
}

/// A slide image: presentation version, slide, size and look (which of
/// `Running::looks` it is drawn with; `None` for the default look).
type ImageKey = (u64, usize, (u32, u32), Option<usize>);

/// A running crossfade, shared by every output.
#[derive(Debug, Clone, Copy)]
struct Transition {
    started: Instant,
    duration: Duration,
}

impl Transition {
    /// Progress from 0.0 (old image) to 1.0 (new image) of this fade if it
    /// lasts `duration`: the deck's [`Transition::duration`], or a
    /// screen's own fade time (ADR-0036), so a display with its own starts
    /// with the others and finishes at its own pace.
    fn amount_over(&self, now: Instant, duration: Duration) -> f32 {
        if duration.is_zero() {
            return 1.0;
        }
        (now.saturating_duration_since(self.started).as_secs_f32() / duration.as_secs_f32())
            .min(1.0)
    }
}

/// One output window on one display.
struct Output {
    label: String,
    geometry: Geometry,
    surface: OutputSurface,
    /// What this window's "to" image shows at its current size. `None` for
    /// a new or resized window still waiting for its image.
    showing: Option<Content>,
    /// The fade into what it shows (each window has its own: one display
    /// can be blacked out alone, ADR-0068).
    transition: Option<Transition>,
    /// How far each prop is faded on (ADR-0069).
    prop_fades: Vec<crate::props::PropFade>,
    /// True if the last frame drawn was part of a crossfade.
    animating: bool,
    /// True if the last frame drawn was part of a crossfade or a playing
    /// video (for the overlay's frames per second).
    moving: bool,
    /// True if a frame was skipped because the window wasn't visible, so it
    /// must be drawn when the window becomes visible.
    missed_frame: bool,
    /// While set, the mouse pointer and the ✕ are shown (until then).
    pointer_until: Option<Instant>,
    /// Where the mouse pointer last was, in window pixels.
    pointer_position: Option<(f32, f32)>,
    /// Frame-time statistics, only with `--debug`.
    stats: Option<FrameStats>,
    /// While it shows a slide with moving elements: which image, for which
    /// playing list (`Running::playing_serial`), and what draws them into
    /// it (ADR-0037, ADR-0053).
    composer: Option<(ImageKey, u64, crate::gpu::Composer)>,
}

/// The red ring along a display's edges (see `ring`).
struct Ring {
    label: String,
    /// One surface per edge, each showing solid red.
    strips: Vec<OutputSurface>,
}

impl Output {
    fn window(&self) -> &Arc<Window> {
        self.surface.window()
    }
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

/// Everything that exists once the event loop runs. There may be no output
/// windows at all (nothing assigned or connected).
struct Running {
    /// Created with the first window, since there may be none at startup.
    gpu: Option<Gpu>,
    outputs: Vec<Output>,
    /// The props put on screen (ADR-0069), their images (by prop and
    /// output size: the version drawn, and the image), and the images
    /// being drawn.
    props: crate::props::Props,
    prop_images: HashMap<(i64, (u32, u32)), (u64, wgpu::TextureView)>,
    pending_props: HashSet<(i64, u64, (u32, u32))>,
    /// The local database (ADR-0008), or `None` if it couldn't be opened
    /// (then nothing is shown, and opening is retried at every check).
    database: Option<Database>,
    /// The display setup, as last read from the database.
    setup: DisplaySetup,
    /// The database's data version when the setup was last read, to notice
    /// changes.
    data_version: Option<i64>,
    /// When displays and the database are checked next.
    next_check: Instant,
    /// Displays as last sent to clients, to send only changes.
    displays: Vec<DisplayInfo>,
    /// Displays added on trial and when the trial ends (ADR-0007).
    trials: Vec<(String, Instant)>,
    /// The display that should have the red ring, if any.
    highlight: Option<String>,
    /// The ring as drawn.
    ring: Option<Ring>,

    presentation_name: String,
    presentation: Presentation,
    /// The presentation's slides in running order, shared with the drawing
    /// thread.
    slides: Arc<[Slide]>,
    /// The size each slide is designed at: its deck's (ADR-0013).
    slide_sizes: Vec<SlideSize>,
    /// The fade into each slide: its deck's fade time.
    fades: Vec<Duration>,
    /// Bumped on every new presentation.
    presentation_version: u64,
    show: Show,

    prerenderer: Prerenderer,
    /// Bumped whenever the set of output sizes changes, so the drawing
    /// thread can skip requests for sizes no longer needed.
    generation: u64,
    /// The screens displays use (ADR-0035), each once.
    looks: Vec<Arc<model::Screen>>,
    /// Each display's screen as the operator sent it, and the changes
    /// macros made to screens' classes (ADR-0070): `looks` are these with
    /// the changes made.
    sent_screens: Vec<protocol::DisplayScreen>,
    class_changes: crate::classes::ClassChanges,
    /// Which of `looks` each display (by label) uses; others show the
    /// default look.
    look_of: HashMap<String, usize>,
    /// Uploaded slide images.
    textures: HashMap<ImageKey, SlideImage>,
    /// The videos being played, one per moving piece of the slide on
    /// screen, in its order (ADR-0037, ADR-0053).
    playing: Vec<Playing>,
    /// Each slide's sounds (ADR-0055), by presentation version and slide,
    /// as the drawing thread found them.
    sounds_of: HashMap<(u64, usize), Vec<prerender::FoundSound>>,
    /// The sounds playing: those of the slide on screen.
    sounds: Vec<Sound>,
    /// Every camera and display the playlist and screens use, kept open
    /// (ADR-0078).
    live_pool: HashMap<LivePicture, WarmLive>,
    /// Settings → Audio → Audio Output's volume (ADR-0080): every sound is
    /// multiplied by it, 1.0 (the most) by default.
    output_level: f64,
    /// The live slide's volume set by a macro (ADR-0081), and which slide
    /// it is for: back to 1.0 when another goes live.
    slide_level: f64,
    slide_level_for: Option<Content>,
    /// The live sound inputs playing (ADR-0076), and each slide's.
    live_sounds: Vec<LiveSound>,
    live_sounds_of: HashMap<(u64, usize), Vec<prerender::FoundLiveSound>>,
    /// The connected displays, as last listed: what display capture
    /// finds a display by (ADR-0076).
    connected: Vec<ConnectedDisplay>,
    /// For each moving piece of the slide on screen, in its order, which
    /// of `playing` draws it. Copies of one GIF share a player and its
    /// texture (they show the same frames, ADR-0054); each video has its
    /// own (copies may be trimmed differently).
    piece_players: Vec<usize>,
    /// Changes whenever `playing` changes, so composers are made again.
    playing_serial: u64,
    /// What `playing` was chosen for: the slide its videos belong to, once
    /// a window showed it. `None` while no window could (none open yet).
    playing_for: Option<Content>,
    /// The next player's id.
    next_player: u64,
    /// Set while a `VideoFrame` event is on its way: players' new pictures
    /// wake the window thread once, however many videos play.
    frames_pending: Arc<std::sync::atomic::AtomicBool>,
    /// The sound device videos play through (ADR-0046).
    audio: crate::audio::AudioOutput,
    /// Wakes the window thread when the video has a new picture.
    proxy: EventLoopProxy<UserEvent>,
    /// Images requested from the drawing thread and not yet received.
    pending: HashSet<ImageKey>,
    /// What every output shows, or is fading to (an output blacked out on
    /// its own shows black instead, ADR-0068).
    shown: Content,

    /// Connected clients that completed the handshake, with their queues.
    clients: HashMap<ClientId, mpsc::Sender<ServerMessage>>,

    /// Draws the `--debug` overlay labels.
    label_renderer: Option<SlideRenderer>,
    /// Draws the ✕; created the first time it's needed.
    badge_renderer: Option<SlideRenderer>,
    launched: Instant,
    startup_logged: bool,
    /// Dropping this lets the keep-awake thread end.
    _keep_awake: mpsc::Sender<()>,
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
            outputs: Vec::new(),
            database: None,
            setup: DisplaySetup::default(),
            data_version: None,
            next_check: Instant::now() + CHECK_INTERVAL,
            displays: Vec::new(),
            trials: Vec::new(),
            highlight: None,
            ring: None,
            presentation_name: String::new(),
            presentation: Presentation::default(),
            slides: Arc::from(Vec::new()),
            slide_sizes: Vec::new(),
            fades: Vec::new(),
            props: crate::props::Props::default(),
            prop_images: HashMap::new(),
            pending_props: HashSet::new(),
            presentation_version: 0,
            show: Show::default(),
            prerenderer,
            generation: 0,
            looks: Vec::new(),
            look_of: HashMap::new(),
            sent_screens: Vec::new(),
            class_changes: crate::classes::ClassChanges::default(),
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
            frames_pending: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            audio: crate::audio::AudioOutput::default(),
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
        let connected = displays::connected(event_loop);
        running.refresh_outputs(event_loop, &connected);
        if running.outputs.is_empty() {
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
        running.hide_idle_pointers(now);
        event_loop.set_control_flow(ControlFlow::WaitUntil(running.next_wake()));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            UserEvent::SlideFinished(finished) => running.slide_finished(*finished),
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
            // Closing the output is the operator's job (ADR-0005), so a
            // window close request (or a stray key) is ignored.
            WindowEvent::CloseRequested => {}
            WindowEvent::Resized(size) => {
                running.resized(window_id, size.width, size.height);
                // The OS may have moved the window off a display that was
                // just unplugged: check now instead of within a second.
                running.next_check = Instant::now();
            }
            WindowEvent::Moved(_) => running.next_check = Instant::now(),
            WindowEvent::Occluded(false) => running.window_visible(window_id),
            WindowEvent::RedrawRequested => running.redraw(window_id),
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

/// Whether the app should keep running after a client event.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Continue,
    Shutdown,
}

/// What a key on an output window does, as a protocol command: next and
/// previous, including the Page Down / Page Up that presentation clickers
/// send. Clear and black have no keys (the owner decided they belong in
/// macros, later). `Esc` does nothing: closing the output is the
/// operator's job.
fn command_for_key(key: Key<&str>) -> Option<Command> {
    match key {
        Key::Named(NamedKey::ArrowRight | NamedKey::Space | NamedKey::PageDown) => {
            Some(Command::Next)
        }
        Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => Some(Command::Previous),
        _ => None,
    }
}

/// True if a point (window pixels) lies in a rectangle (left, top, right,
/// bottom).
fn hits(rect: [f32; 4], (x, y): (f32, f32)) -> bool {
    x >= rect[0] && x <= rect[2] && y >= rect[1] && y <= rect[3]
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

/// A connected display, reduced to what clients are told.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DisplaySummary {
    label: String,
    width: u32,
    height: u32,
    refresh_hz: Option<u32>,
    primary: bool,
    /// How display capture finds it (ADR-0079).
    capture: Option<protocol::CaptureSpot>,
}

/// The display list sent to clients: connected displays in the OS's order,
/// then assigned displays that aren't connected.
fn display_infos(
    connected: &[DisplaySummary],
    setup: &DisplaySetup,
    trials: &[&str],
    with_output: &[&str],
) -> Vec<DisplayInfo> {
    let mut infos: Vec<DisplayInfo> = connected
        .iter()
        .map(|display| {
            let on_trial = trials.contains(&display.label.as_str());
            DisplayInfo {
                label: display.label.clone(),
                width: display.width,
                height: display.height,
                refresh_hz: display.refresh_hz,
                primary: display.primary,
                connected: true,
                added: on_trial || setup.screen_of(&display.label).is_some(),
                on_trial,
                has_output: with_output.contains(&display.label.as_str()),
                capture: display.capture,
            }
        })
        .collect();
    for label in setup.labels() {
        if !connected.iter().any(|display| display.label == label) {
            infos.push(DisplayInfo {
                label,
                width: 0,
                height: 0,
                refresh_hz: None,
                primary: false,
                connected: false,
                added: true,
                on_trial: false,
                has_output: false,
                capture: None,
            });
        }
    }
    infos
}

impl Running {
    // ---------------------------------------------------------------------
    // Clients and commands
    // ---------------------------------------------------------------------

    fn client_event(&mut self, event: ClientEvent) -> Outcome {
        match event {
            ClientEvent::Hello {
                id,
                protocol_version,
                client,
                sender,
            } => {
                if protocol_version != PROTOCOL_VERSION {
                    tracing::warn!(
                        client = %client,
                        their_version = protocol_version,
                        our_version = PROTOCOL_VERSION,
                        "refusing a client with a different protocol version"
                    );
                    let _ = sender.send(ServerMessage::Rejected {
                        reason: format!(
                            "the output engine speaks protocol version {PROTOCOL_VERSION}, \
                             but this client speaks version {protocol_version}. \
                             Use matching versions of OpenPresenter"
                        ),
                        server_version: PROTOCOL_VERSION,
                    });
                    return Outcome::Continue;
                }
                tracing::info!(client = %client, "client connected");
                let welcome = ServerMessage::Welcome {
                    protocol_version: PROTOCOL_VERSION,
                    state: Box::new(OutputState {
                        name: self.presentation_name.clone(),
                        presentation: self.presentation.clone(),
                        live: self.show.live(),
                        displays: self.displays.clone(),
                        props: self.props.report(),
                    }),
                };
                if sender.send(welcome).is_ok() {
                    self.clients.insert(id, sender);
                }
                Outcome::Continue
            }
            ClientEvent::Command { id, command } => {
                tracing::debug!(client = id, ?command, "command");
                self.apply_command(command)
            }
            ClientEvent::Gone { id } => {
                if self.clients.remove(&id).is_some() {
                    // The output keeps showing: a crashed operator must not
                    // take the projector down (ADR-0005).
                    tracing::info!("client disconnected; output keeps running");
                }
                Outcome::Continue
            }
        }
    }

    /// Carries out a command from a client or an output-window key.
    fn apply_command(&mut self, command: Command) -> Outcome {
        match command {
            Command::Shutdown => return Outcome::Shutdown,
            Command::LoadPresentation { name, presentation } => {
                self.set_presentation(name, presentation, false);
            }
            Command::UpdatePresentation { name, presentation } => {
                self.set_presentation(name, presentation, true);
            }
            Command::AddDisplay { display } => self.add_display_on_trial(display),
            Command::ConfirmDisplay { display } => self.confirm_display(&display),
            Command::RemoveDisplay { display } => self.remove_display(&display),
            Command::SetScreens { screens } => self.set_screens(screens),
            Command::MediaChanged { media } => self.media_changed(&media),
            Command::SetDebugOverlay { on } => self.set_debug_overlay(on),
            Command::SetAudioOutput { device } => self.set_audio_output(device),
            Command::SetOutputLevel { percent } => self.set_output_level(percent),
            Command::SetSlideLevel { percent } => self.set_slide_level(percent),
            Command::HighlightDisplay { display } => {
                self.highlight = display;
                // The ring is drawn by the next check, which has the event
                // loop needed to open its windows.
                self.next_check = Instant::now();
            }
            Command::SetClassText { class, text } => {
                if self.class_changes.set_text(&class, &text) {
                    self.build_looks();
                }
            }
            Command::SetClassHidden { class, hidden } => {
                if self.class_changes.set_hidden(&class, hidden) {
                    self.build_looks();
                }
            }
            Command::ShowProp { .. } | Command::HideProp { .. } | Command::HideAllProps => {
                if self.props.apply(&command) {
                    self.broadcast(Event::PropsChanged {
                        props: self.props.report(),
                    });
                    self.update(Instant::now());
                }
            }
            live_command => {
                if self.show.apply(&live_command) {
                    self.broadcast(Event::LiveChanged(self.show.live()));
                    self.update(Instant::now());
                }
            }
        }
        Outcome::Continue
    }

    /// Each display's screen changed (ADR-0035): every image is drawn
    /// again, and each output cuts to its new look once it is ready.
    fn set_screens(&mut self, screens: Vec<protocol::DisplayScreen>) {
        self.sent_screens = screens;
        self.build_looks();
    }

    /// Builds each display's look from its screen, with the changes macros
    /// made to classes (ADR-0070), then draws every image again.
    fn build_looks(&mut self) {
        let old_looks = std::mem::take(&mut self.looks);
        let old_look_of = std::mem::take(&mut self.look_of);
        for protocol::DisplayScreen { display, screen } in &self.sent_screens {
            let screen = self.class_changes.apply(screen);
            let display = display.clone();
            let look = match self.looks.iter().position(|look| **look == screen) {
                Some(look) => look,
                None => {
                    self.looks.push(Arc::new(screen));
                    self.looks.len() - 1
                }
            };
            self.look_of.insert(display, look);
        }
        tracing::debug!(
            displays = self.look_of.len(),
            screens = self.looks.len(),
            "display screens changed"
        );
        // Only what changed is drawn again: with the same displays on the
        // same looks, a look whose screen is unchanged keeps its images
        // (a timer's text changes every second, ADR-0082, and other
        // displays mustn't redraw for it). Otherwise everything is.
        let same_places = old_look_of == self.look_of && old_looks.len() == self.looks.len();
        let changed: Vec<usize> = (0..self.looks.len())
            .filter(|look| !same_places || old_looks.get(*look) != self.looks.get(*look))
            .collect();
        if same_places && changed.is_empty() {
            return;
        }
        if same_places {
            // Queued drawings stay wanted (no new generation); one of a
            // changed look drawn from its old screen is dropped when it
            // arrives (see `slide_finished`).
            self.textures
                .retain(|(_, _, _, look), _| look.is_none_or(|look| !changed.contains(&look)));
            self.pending
                .retain(|(_, _, _, look)| look.is_none_or(|look| !changed.contains(&look)));
        } else {
            self.textures.clear();
            self.pending.clear();
            self.generation += 1;
        }
        for output in &mut self.outputs {
            let look = self.look_of.get(&output.label).copied();
            if !same_places || look.is_some_and(|look| changed.contains(&look)) {
                output.showing = None;
            }
        }
        self.refresh_live_pool();
        self.update(Instant::now());
    }

    /// How far the running fade is on display `label`: at its screen's own
    /// fade time if it has one (ADR-0036), else the deck's. 1.0 when no
    /// fade is running.
    fn fade_amount(&self, output: &Output, now: Instant) -> f32 {
        let Some(transition) = output.transition else {
            return 1.0;
        };
        let duration = self
            .look_of
            .get(&output.label)
            .and_then(|look| self.looks.get(*look))
            .and_then(|screen| screen.fade_ms)
            .map_or(transition.duration, |fade_ms| {
                Duration::from_millis(u64::from(fade_ms))
            });
        transition.amount_over(now, duration)
    }

    /// The size and look an output's images are drawn at.
    fn view_of(&self, output: &Output) -> ((u32, u32), Option<usize>) {
        (
            output.surface.size(),
            self.look_of.get(&output.label).copied(),
        )
    }

    /// Loads a new presentation (nothing live), or with `keep_live` an
    /// edited version of the same one (the live slide stays if it still
    /// exists; its image is redrawn and swapped in with an invisible fade).
    fn set_presentation(&mut self, name: String, presentation: Presentation, keep_live: bool) {
        let slides: Vec<Slide> = presentation.slides().cloned().collect();
        tracing::info!(name = %name, slides = slides.len(), keep_live, "presentation loaded");
        let enabled: Vec<bool> = slides.iter().map(|slide| !slide.disabled).collect();
        if keep_live {
            self.show.update(enabled);
        } else {
            self.show.load(enabled);
        }
        self.slides = Arc::from(slides);
        self.slide_sizes = presentation
            .slides_with_decks()
            .map(|(_, deck)| deck.slide_size)
            .collect();
        self.fades = presentation
            .slides_with_decks()
            .map(|(_, deck)| Duration::from_millis(u64::from(deck.fade())))
            .collect();
        self.presentation_version += 1;
        // Images of the old presentation are useless now.
        self.textures.clear();
        self.pending.clear();
        self.presentation_name = name.clone();
        self.presentation = presentation.clone();
        self.refresh_live_pool();
        self.broadcast(Event::PresentationChanged { name, presentation });
        self.broadcast(Event::LiveChanged(self.show.live()));
        self.update(Instant::now());
    }

    /// Starts showing the output on a display for a trial period. Unless
    /// it's confirmed in time, `check_for_changes` removes it again, so a
    /// display that hides the operator's screen can't lock anyone out
    /// (ADR-0007).
    fn add_display_on_trial(&mut self, label: String) {
        if self.setup.screen_of(&label).is_some()
            || self.trials.iter().any(|(trial, _)| *trial == label)
        {
            return;
        }
        tracing::info!(display = %label, seconds = DISPLAY_TRIAL_SECONDS, "display added on trial");
        let ends = Instant::now() + Duration::from_secs(DISPLAY_TRIAL_SECONDS);
        self.trials.push((label, ends));
        self.next_check = Instant::now();
    }

    /// Keeps a display that was added on trial, and saves it.
    fn confirm_display(&mut self, label: &str) {
        let before = self.trials.len();
        self.trials.retain(|(trial, _)| trial != label);
        if self.trials.len() == before {
            tracing::warn!(display = %label, "can't confirm a display that isn't on trial");
            return;
        }
        self.change_setup(|database| database.add_display(label, AUDIENCE_SCREEN));
        tracing::info!(display = %label, "display confirmed");
    }

    /// Stops showing the output on a display, and saves that.
    fn remove_display(&mut self, label: &str) {
        self.trials.retain(|(trial, _)| trial != label);
        self.change_setup(|database| database.remove_display(label).map(|_| ()));
        tracing::info!(display = %label, "display removed");
    }

    /// Changes the saved display setup and applies it right away.
    fn change_setup(&mut self, change: impl FnOnce(&Database) -> Result<(), database::DbError>) {
        match &self.database {
            Some(database) => {
                if let Err(error) = change(database) {
                    tracing::error!(%error, "could not save the display setup");
                }
            }
            None => tracing::error!("can't save the display setup: the database isn't open"),
        }
        self.load_assignments();
        self.next_check = Instant::now();
    }

    /// Sends an event to every client. Clients whose connection broke are
    /// forgotten.
    fn broadcast(&mut self, event: Event) {
        let message = ServerMessage::Event(event);
        self.clients
            .retain(|_, sender| sender.send(message.clone()).is_ok());
    }

    fn key_pressed(&mut self, event: &KeyEvent) {
        // Ignore auto-repeat so holding a key can't race through a deck.
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        if let Some(command) = command_for_key(event.logical_key.as_ref()) {
            self.apply_command(command);
        }
    }

    // ---------------------------------------------------------------------
    // Displays and output windows
    // ---------------------------------------------------------------------

    /// Reads which displays should be used, opening the database first if
    /// needed. A database that can't be opened or read is reported and
    /// treated as "nothing added", so nothing is shown by mistake.
    fn load_assignments(&mut self) {
        if self.database.is_none() {
            match database::default_path().and_then(|path| Database::open(&path)) {
                Ok(database) => {
                    // A write must never stall frames for long (reads never
                    // wait in WAL mode).
                    if let Err(error) = database.set_busy_timeout(Duration::from_millis(200)) {
                        tracing::warn!(%error, "could not shorten the database timeout");
                    }
                    self.database = Some(database);
                }
                Err(error) => {
                    tracing::error!(%error, "can't open the database; showing nothing");
                }
            }
        }
        let Some(database) = &self.database else {
            self.setup = DisplaySetup::default();
            return;
        };
        self.data_version = database.data_version().ok();
        self.setup = database.display_setup().unwrap_or_else(|error| {
            tracing::error!(%error, "can't read the display setup; showing nothing");
            DisplaySetup::default()
        });
    }

    /// Re-reads the display setup if the database changed, then matches the
    /// output windows to the connected displays and tells clients about
    /// changes.
    fn check_for_changes(&mut self, event_loop: &ActiveEventLoop) {
        let version = self
            .database
            .as_ref()
            .and_then(|database| database.data_version().ok());
        if self.database.is_none() || version != self.data_version {
            self.load_assignments();
        }
        let now = Instant::now();
        self.trials.retain(|(label, ends)| {
            let keep = *ends > now;
            if !keep {
                tracing::warn!(display = %label, "display wasn't confirmed in time; removed");
            }
            keep
        });
        let connected = displays::connected(event_loop);
        self.refresh_outputs(event_loop, &connected);
        self.refresh_ring(event_loop, &connected);
    }

    /// Draws the red ring on the highlighted display, or removes it.
    fn refresh_ring(&mut self, event_loop: &ActiveEventLoop, connected: &[ConnectedDisplay]) {
        if self.ring.as_ref().map(|ring| &ring.label) == self.highlight.as_ref() {
            return;
        }
        self.ring = None;
        let Some(label) = self.highlight.clone() else {
            return;
        };
        let Some(display) = connected.iter().find(|display| display.label == label) else {
            return;
        };
        if !ring::supported(event_loop) {
            tracing::debug!("this platform can't place the highlight ring");
            return;
        }
        let mut strips = Vec::new();
        for edge in ring::EDGES {
            let result = event_loop
                .create_window(ring::window_attributes(&display.monitor, edge))
                .map_err(anyhow::Error::from)
                .and_then(|window| {
                    let window = Arc::new(window);
                    ring::place(&window, &display.monitor, edge)?;
                    let mut surface = self.surface_for(event_loop, window.clone())?;
                    if let Some(gpu) = &self.gpu {
                        let red = gpu.solid(ring::COLOR);
                        surface.set_images(gpu, red.clone(), red);
                    }
                    window.request_redraw();
                    Ok(surface)
                });
            match result {
                Ok(surface) => strips.push(surface),
                Err(error) => tracing::warn!("could not draw the highlight ring: {error:#}"),
            }
        }
        self.ring = Some(Ring { label, strips });
    }

    /// Opens and closes output windows so that exactly the wanted,
    /// connected displays have one, then sends clients the display list if
    /// it changed.
    fn refresh_outputs(&mut self, event_loop: &ActiveEventLoop, connected: &[ConnectedDisplay]) {
        self.connected = connected.to_vec();
        let mut wanted = self.setup.labels();
        for (label, _) in &self.trials {
            if !wanted.contains(label) {
                wanted.push(label.clone());
            }
        }
        let connected_geometry: Vec<(String, Geometry)> = connected
            .iter()
            .map(|display| (display.label.clone(), display.geometry()))
            .collect();
        let open_geometry: Vec<(String, Geometry)> = self
            .outputs
            .iter()
            .map(|output| (output.label.clone(), output.geometry))
            .collect();
        let changes = plan_output_changes(&wanted, &connected_geometry, &open_geometry);
        if changes != OutputChanges::default() {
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
                    Err(error) => {
                        tracing::error!(display = %label, "could not open output: {error:#}")
                    }
                }
            }
            self.sizes_changed();
            self.update(Instant::now());
        }

        let summaries: Vec<DisplaySummary> = connected
            .iter()
            .map(|display| {
                let geometry = display.geometry();
                DisplaySummary {
                    label: display.label.clone(),
                    width: geometry.width,
                    height: geometry.height,
                    refresh_hz: display
                        .monitor
                        .refresh_rate_millihertz()
                        .map(|millihertz| (millihertz + 500) / 1000),
                    primary: display.primary,
                    capture: screen_of(display, false).map(|screen| protocol::CaptureSpot {
                        index: screen.index,
                        x: screen.rect.0,
                        y: screen.rect.1,
                        width: screen.rect.2,
                        height: screen.rect.3,
                    }),
                }
            })
            .collect();
        let with_output: Vec<&str> = self
            .outputs
            .iter()
            .map(|output| output.label.as_str())
            .collect();
        let trials: Vec<&str> = self
            .trials
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        let infos = display_infos(&summaries, &self.setup, &trials, &with_output);
        if infos != self.displays {
            self.displays = infos.clone();
            self.broadcast(Event::DisplaysChanged { displays: infos });
        }
        // Outputs opened, closed or resized, or a display to capture came
        // or went (ADR-0078).
        self.refresh_live_pool();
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

        let surface = self.surface_for(event_loop, window.clone())?;
        window.request_redraw();
        Ok(Output {
            label: target.label.clone(),
            geometry: target.geometry(),
            surface,
            showing: None,
            transition: None,
            prop_fades: Vec::new(),
            animating: false,
            moving: false,
            missed_frame: false,
            pointer_until: None,
            pointer_position: None,
            composer: None,
            stats: self
                .label_renderer
                .is_some()
                .then(|| FrameStats::new(Instant::now())),
        })
    }

    /// A drawing surface for `window`, opening the GPU device first if this
    /// is the first window.
    fn surface_for(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: Arc<Window>,
    ) -> anyhow::Result<OutputSurface> {
        if let Some(gpu) = &mut self.gpu {
            return gpu.create_surface(window);
        }
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(event_loop.owned_display_handle()),
            ));
        let (gpu, surface) = Gpu::new(instance, window)?;
        tracing::info!(
            adapter = gpu.adapter_summary(),
            elapsed_ms = self.launched.elapsed().as_millis(),
            "graphics ready"
        );
        self.gpu = Some(gpu);
        Ok(surface)
    }

    // ---------------------------------------------------------------------
    // The ✕ failsafe (ADR-0007)
    // ---------------------------------------------------------------------

    /// The mouse moved over an output window: show the pointer and the ✕
    /// for a few seconds.
    fn pointer_moved(&mut self, window_id: WindowId, position: (f32, f32)) {
        let Some(index) = self
            .outputs
            .iter()
            .position(|output| output.window().id() == window_id)
        else {
            return;
        };
        let was_shown = self.outputs[index].pointer_until.is_some();
        self.outputs[index].pointer_until = Some(Instant::now() + CURSOR_IDLE);
        self.outputs[index].pointer_position = Some(position);
        if was_shown {
            return;
        }
        let scale = self.outputs[index].window().scale_factor() as f32;
        let image = self
            .badge_renderer
            .get_or_insert_with(SlideRenderer::new)
            .render_label("  ×  ", CLOSE_BUTTON_FONT_SIZE * scale);
        let output = &mut self.outputs[index];
        output.window().set_cursor_visible(true);
        if let (Ok(image), Some(gpu)) = (image, &self.gpu) {
            output
                .surface
                .set_badge(gpu, Corner::TopRight, Some(&image));
            output.window().request_redraw();
        }
    }

    /// Hides the pointer and the ✕ on windows where the mouse has been
    /// still for a while.
    fn hide_idle_pointers(&mut self, now: Instant) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        for output in &mut self.outputs {
            if output.pointer_until.is_some_and(|until| until <= now) {
                output.pointer_until = None;
                output.window().set_cursor_visible(false);
                output.surface.set_badge(gpu, Corner::TopRight, None);
                output.window().request_redraw();
            }
        }
    }

    /// A click on an output window: on the ✕, that display is removed.
    fn clicked(&mut self, window_id: WindowId) {
        let Some(output) = self
            .outputs
            .iter()
            .find(|output| output.window().id() == window_id)
        else {
            return;
        };
        let on_close_button = output
            .surface
            .badge_rect(Corner::TopRight)
            .zip(output.pointer_position)
            .is_some_and(|(rect, position)| hits(rect, position));
        if on_close_button {
            let label = output.label.clone();
            tracing::info!(display = %label, "✕ clicked on the output window");
            self.remove_display(&label);
        }
    }

    /// When the window thread next needs to wake up: the next display
    /// check, the end of a trial, or hiding an idle pointer.
    fn next_wake(&self) -> Instant {
        self.trials
            .iter()
            .map(|(_, ends)| *ends)
            .chain(
                self.outputs
                    .iter()
                    .filter_map(|output| output.pointer_until),
            )
            .fold(self.next_check, Instant::min)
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

    // ---------------------------------------------------------------------
    // Slide images and crossfades
    // ---------------------------------------------------------------------

    /// What output `output` should show now: the live content, or black
    /// if its display is blacked out on its own (ADR-0068).
    fn target_for(&self, output: &Output, target: Content) -> Content {
        if self.show.display_black(&output.label) {
            Content::Black
        } else {
            target
        }
    }

    /// What should be on screen now.
    fn target_content(&self) -> Content {
        match self.show.live().visible_slide() {
            Some(index) => Content::Slide {
                presentation_version: self.presentation_version,
                index,
            },
            // No backgrounds yet, so "clear" and "black" both mean black.
            None => Content::Black,
        }
    }

    fn slide_finished(&mut self, finished: prerender::Finished) {
        let request = finished.request;
        // A prop's image (ADR-0069).
        if let Some(prop) = request.prop {
            let size = (request.width, request.height);
            self.pending_props
                .remove(&(prop, request.presentation_version, size));
            match finished.result {
                Ok(prerender::Drawn::Plain(image)) => {
                    if let Some(gpu) = &self.gpu {
                        let view = gpu.upload(&image);
                        self.prop_images
                            .insert((prop, size), (request.presentation_version, view));
                    }
                }
                Ok(prerender::Drawn::Moving { .. }) => {}
                Err(error) => tracing::error!(prop, %error, "could not draw a prop"),
            }
            self.update(Instant::now());
            return;
        }
        let key = (
            request.presentation_version,
            request.slide_index,
            (request.width, request.height),
            request.look,
        );
        // Drawn with a screen that has changed since (a timer's next
        // second, ADR-0082): its newer drawing is on its way.
        if let Some(look) = request.look
            && self.looks.get(look).map(|screen| &**screen) != request.screen.as_deref()
        {
            return;
        }
        if request.generation == self.generation {
            self.pending.remove(&key);
        }
        // Only the current presentation's sounds are worth keeping.
        let version = self.presentation_version;
        self.sounds_of
            .retain(|(presentation_version, _), _| *presentation_version == version);
        self.live_sounds_of
            .retain(|(presentation_version, _), _| *presentation_version == version);
        if request.presentation_version == version {
            self.sounds_of.insert(
                (request.presentation_version, request.slide_index),
                finished.sounds,
            );
            self.live_sounds_of.insert(
                (request.presentation_version, request.slide_index),
                finished.live_sounds,
            );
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
                    let image = match image {
                        prerender::Drawn::Plain(image) => SlideImage::Plain(gpu.upload(&image)),
                        prerender::Drawn::Moving {
                            layers,
                            pieces: found,
                        } => {
                            let mut pieces = Vec::new();
                            let mut found = found.into_iter();
                            let draws = layers
                                .draws
                                .iter()
                                .filter_map(|draw| match draw {
                                    slide_render::LayerDraw::Still(image) => {
                                        Some(GpuDraw::Still(gpu.upload(image)))
                                    }
                                    slide_render::LayerDraw::Moving { element, rect } => {
                                        let source = match (element, found.next()?) {
                                            (
                                                model::Element::Video(video),
                                                prerender::FoundPiece::Video(found),
                                            ) => PieceSource::Video(VideoPiece {
                                                media: video.media.clone(),
                                                file: found
                                                    .as_ref()
                                                    .and_then(|found| found.file.clone()),
                                                size: found.as_ref().map_or(
                                                    (video.frame.width, video.frame.height),
                                                    |found| found.size,
                                                ),
                                                looping: video.looping,
                                                trim: crate::video::Trim {
                                                    parts: video.play_parts(),
                                                },
                                                state: found.map_or(
                                                    model::MediaState::Converted,
                                                    |found| found.state,
                                                ),
                                                brightness: video.brightness_factor(),
                                                volume: video.volume_factor(),
                                            }),
                                            (_, prerender::FoundPiece::Gif { image, size }) => {
                                                PieceSource::Gif { image, size }
                                            }
                                            (
                                                model::Element::LiveInput(live),
                                                prerender::FoundPiece::Live,
                                            ) => PieceSource::Live(LivePiece {
                                                picture: live_picture(live),
                                                brightness: live.brightness_factor(),
                                            }),
                                            _ => return None,
                                        };
                                        pieces.push(Piece {
                                            rect: *rect,
                                            rotation: element.frame().rotation as f32,
                                            crop: element
                                                .crop()
                                                .map_or([0.0; 4], |crop| crop.fractions()),
                                            source,
                                        });
                                        Some(GpuDraw::Piece(pieces.len() - 1))
                                    }
                                })
                                .collect();
                            SlideImage::Moving { draws, pieces }
                        }
                    };
                    self.textures.insert(key, image);
                }
            }
            Err(error) => {
                tracing::error!(slide = request.slide_index, %error, "could not draw slide")
            }
        }
        self.update(Instant::now());
    }

    /// The key of `content`'s image for output `output`, or `None` for
    /// black.
    fn key_of(&self, content: Content, output: &Output) -> Option<ImageKey> {
        match content {
            Content::Black => None,
            Content::Slide {
                presentation_version,
                index,
            } => {
                let (size, look) = self.view_of(output);
                Some((presentation_version, index, size, look))
            }
        }
    }

    /// True if `content`'s image for output `output` is ready.
    fn ready(&self, content: Content, output: &Output) -> bool {
        self.key_of(content, output)
            .is_none_or(|key| self.textures.contains_key(&key))
    }

    /// The image of `content` for output `index`, if it's ready. For a slide
    /// with moving elements, the output's composer draws their current
    /// pictures into it (ADR-0037, ADR-0053).
    fn output_image(&mut self, content: Content, index: usize) -> Option<wgpu::TextureView> {
        let gpu = self.gpu.as_ref()?;
        let Some(key) = self.key_of(content, &self.outputs[index]) else {
            return Some(gpu.black());
        };
        match self.textures.get(&key)? {
            SlideImage::Plain(view) => Some(view.clone()),
            SlideImage::Moving { draws, pieces } => {
                let serial = self.playing_serial;
                let output = &mut self.outputs[index];
                let current = output
                    .composer
                    .as_ref()
                    .is_some_and(|(shown, shown_serial, _)| {
                        *shown == key && *shown_serial == serial
                    });
                if !current {
                    // A piece whose video isn't playing (it couldn't start,
                    // logged) is left out: its background shows.
                    let layers: Vec<crate::gpu::ComposerLayer<'_>> = draws
                        .iter()
                        .filter_map(|draw| match draw {
                            GpuDraw::Still(view) => Some((view, None, 1.0, 0.0, [0.0; 4])),
                            GpuDraw::Piece(index) => {
                                let piece = pieces.get(*index)?;
                                let playing = self
                                    .piece_players
                                    .get(*index)
                                    .and_then(|player| self.playing.get(*player))
                                    .filter(|playing| playing.key == piece.source.key())?;
                                Some((
                                    playing.texture.view(),
                                    Some(piece.rect),
                                    piece.source.brightness(),
                                    piece.rotation,
                                    piece.crop,
                                ))
                            }
                        })
                        .collect();
                    let composer = output.surface.composer(gpu, &layers);
                    output.composer = Some((key, serial, composer));
                }
                let (_, _, composer) = output.composer.as_ref()?;
                composer.compose(gpu);
                Some(composer.view())
            }
        }
    }

    /// Plays the videos of the slide that should be on screen, one player
    /// per moving piece, and stops any others (ADR-0037, ADR-0053). A video
    /// that was playing already carries on (motion backgrounds across
    /// slides), even from its old copy if it was converted meanwhile:
    /// never a switch on screen (ADR-0040). Only its Loop, Trim and Volume
    /// settings follow the slide (Trim from its next loop).
    fn play_target_video(&mut self, target: Content) {
        // A slide's volume set by a macro lasts only while it is live
        // (ADR-0081).
        if self.slide_level_for.is_some_and(|slide| slide != target) {
            self.slide_level = 1.0;
            self.slide_level_for = None;
        }
        self.play_target_sounds(target);
        // No window yet (or none any more): nothing to play into. The
        // first window to open starts the videos (see `update`).
        if self.outputs.is_empty() {
            self.playing_for = None;
            if !self.playing.is_empty() {
                self.playing.clear();
                self.piece_players.clear();
                self.playing_serial += 1;
            }
            self.note_playing();
            return;
        }
        self.playing_for = Some(target);
        // The pieces, and the size each is shown at: the largest of the
        // outputs showing it.
        let mut wanted: Option<Vec<(PieceSource, (u32, u32))>> = None;
        for output in &self.outputs {
            let Some(SlideImage::Moving { pieces, .. }) = self
                .key_of(target, output)
                .and_then(|key| self.textures.get(&key))
            else {
                continue;
            };
            let wanted = wanted.get_or_insert_with(|| {
                pieces
                    .iter()
                    .map(|piece| (piece.source.clone(), (0, 0)))
                    .collect()
            });
            for ((_, shown), piece) in wanted.iter_mut().zip(pieces) {
                // Cropped (ADR-0077), only part of its picture shows: the
                // whole is made larger, so that part stays sharp.
                let [left, top, right, bottom] = piece.crop;
                let width = piece.rect[2] / (1.0 - left - right).max(0.01);
                let height = piece.rect[3] / (1.0 - top - bottom).max(0.01);
                shown.0 = shown.0.max(width.round() as u32);
                shown.1 = shown.1.max(height.round() as u32);
            }
        }
        let Some(wanted) = wanted else {
            if !self.playing.is_empty() {
                tracing::info!("videos stopped");
                self.playing.clear();
                self.piece_players.clear();
                self.playing_serial += 1;
                for output in &mut self.outputs {
                    output.composer = None;
                }
            }
            self.note_playing();
            return;
        };
        let Some(gpu) = &self.gpu else {
            return;
        };
        let mut old = std::mem::take(&mut self.playing);
        let mut playing: Vec<Playing> = Vec::with_capacity(wanted.len());
        let mut piece_players = Vec::with_capacity(wanted.len());
        let mut failed = Vec::new();
        for (source, shown) in wanted {
            let key = source.key();
            // Another copy of this GIF or live picture on the slide: the
            // same player.
            if matches!(key, PieceKey::Gif(_) | PieceKey::Live(_))
                && let Some(index) = playing.iter().position(|playing| playing.key == key)
            {
                piece_players.push(index);
                continue;
            }
            piece_players.push(playing.len());
            if let Some(index) = old.iter().position(|playing| playing.key == key) {
                let mut kept = old.remove(index);
                if let (Some(player), PieceSource::Video(video)) = (&kept.player, &source) {
                    player.set_looping(video.looping);
                    player.set_trim(video.trim.clone());
                    player.set_volume(video.volume * self.level());
                }
                if let PieceSource::Video(video) = &source {
                    kept.volume = video.volume;
                }
                playing.push(kept);
                continue;
            }
            let id = self.next_player;
            self.next_player += 1;
            let video = match source {
                PieceSource::Video(video) => video,
                PieceSource::Gif { image, size } => {
                    // At its own size: GIFs are small, and the GPU
                    // stretches it to its box.
                    playing.push(Playing {
                        id,
                        key,
                        gif: self.start_gif(image),
                        live: None,
                        file: None,
                        player: None,
                        texture: gpu.video_texture(size.0, size.1),
                        state: model::MediaState::Converted,
                        route: self.audio.route(),
                        volume: 1.0,
                    });
                    continue;
                }
                PieceSource::Live(live) => {
                    // From the kept-open player (ADR-0078), at its size: the
                    // GPU stretches it to its box.
                    let size = live
                        .picture
                        .as_ref()
                        .and_then(|picture| self.live_pool.get(picture))
                        .map_or((2, 2), |warm| warm.size);
                    playing.push(Playing {
                        id,
                        key,
                        gif: None,
                        live: live.picture,
                        file: None,
                        player: None,
                        texture: gpu.video_texture(size.0, size.1),
                        state: model::MediaState::Converted,
                        route: self.audio.route(),
                        volume: 1.0,
                    });
                    continue;
                }
            };
            let size = made_size(video.size, shown);
            let route = self.audio.route();
            let player = video.file.as_deref().and_then(|path| {
                self.start_player(
                    id,
                    path,
                    crate::video::PlaySettings {
                        looping: video.looping,
                        trim: video.trim.clone(),
                        volume: video.volume * self.level(),
                        from_ms: None,
                        audio_sink: self.audio.sink(),
                        size: Some(size),
                        sound_only: false,
                    },
                )
            });
            if player.is_none() {
                failed.push(id);
            }
            playing.push(Playing {
                id,
                key,
                gif: None,
                live: None,
                file: video.file,
                player,
                texture: gpu.video_texture(size.0, size.1),
                state: video.state,
                route,
                volume: video.volume,
            });
        }
        // Videos no longer wanted stop here (their sound too); live
        // pictures off screen stay open but drop their pictures.
        drop(old);
        for (picture, warm) in &self.live_pool {
            warm.player.set_showing(
                playing
                    .iter()
                    .any(|playing| playing.live.as_ref() == Some(picture)),
            );
        }
        tracing::info!(videos = playing.len(), "playing the slide's videos");
        self.playing = playing;
        self.piece_players = piece_players;
        self.playing_serial += 1;
        for output in &mut self.outputs {
            output.composer = None;
        }
        self.note_playing();
        for id in failed {
            self.show_video_message(id);
        }
    }

    /// Plays the sounds of the slide that should be on screen and stops any
    /// others (ADR-0055). A sound that was playing carries on when the next
    /// slide has it too; its Loop, Trim and Volume follow the slide.
    fn play_target_sounds(&mut self, target: Content) {
        self.play_target_live_sounds(target);
        let wanted = match target {
            Content::Slide {
                presentation_version,
                index,
            } if !self.outputs.is_empty() => self
                .sounds_of
                .get(&(presentation_version, index))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut old = std::mem::take(&mut self.sounds);
        let mut sounds = Vec::with_capacity(wanted.len());
        for found in wanted {
            let trim = crate::video::Trim {
                parts: found.audio.play_parts(),
            };
            if let Some(index) = old.iter().position(|sound| sound.media == found.media) {
                let mut kept = old.remove(index);
                if let Some(player) = &kept.player {
                    player.set_looping(found.audio.looping);
                    player.set_trim(trim);
                    player.set_volume(found.audio.volume_factor() * self.level());
                }
                kept.volume = found.audio.volume_factor();
                sounds.push(kept);
                continue;
            }
            let id = self.next_player;
            self.next_player += 1;
            let route = self.audio.route();
            let player = found.file.as_deref().and_then(|path| {
                self.start_player(
                    id,
                    path,
                    crate::video::PlaySettings {
                        looping: found.audio.looping,
                        trim,
                        volume: found.audio.volume_factor() * self.level(),
                        from_ms: None,
                        audio_sink: self.audio.sink(),
                        size: None,
                        sound_only: true,
                    },
                )
            });
            if found.file.is_none() {
                tracing::warn!(sound = found.media.as_str(), "a sound's file is missing");
            }
            sounds.push(Sound {
                media: found.media,
                file: found.file,
                player,
                route,
                volume: found.audio.volume_factor(),
            });
        }
        // Sounds no longer wanted stop here.
        drop(old);
        if !sounds.is_empty() {
            tracing::info!(sounds = sounds.len(), "playing the slide's sounds");
        }
        self.sounds = sounds;
        self.note_playing();
    }

    /// Tells the sound device watcher whether anything plays (ADR-0047).
    fn note_playing(&self) {
        self.audio.set_playing(
            self.playing.iter().any(|playing| playing.player.is_some())
                || self.sounds.iter().any(|sound| sound.player.is_some())
                || self.live_sounds.iter().any(|sound| sound.player.is_some()),
        );
    }

    /// Starts playing the animated GIF `image` (ADR-0054). Its bytes are
    /// read from the database on its own thread, never the window's. Its
    /// new frames wake the window thread like videos' (`frames_pending`).
    fn start_gif(&self, image: model::ImageId) -> Option<crate::gif::GifPlayer> {
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        let load = move || {
            database::default_path()
                .and_then(|path| database::Database::open(&path))
                .ok()?
                .image(&image)
                .ok()
                .flatten()
                .map(|stored| stored.bytes)
        };
        crate::gif::GifPlayer::start(load, move || {
            if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                let _ = frames.send_event(UserEvent::VideoFrame);
            }
        })
        .map_err(|error| tracing::warn!(%error, "couldn't play an animated GIF"))
        .ok()
    }

    /// Starts player `id` for the file at `path`, or `None` (logged) if it
    /// can't start. Its new pictures wake the window thread through
    /// `frames_pending`, once for all players.
    fn start_player(
        &self,
        id: u64,
        path: &std::path::Path,
        settings: crate::video::PlaySettings,
    ) -> Option<crate::video::Player> {
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        let failures = self.proxy.clone();
        let lost = self.proxy.clone();
        let looping = settings.looping;
        match crate::video::Player::start(
            path,
            settings,
            move || {
                if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    let _ = frames.send_event(UserEvent::VideoFrame);
                }
            },
            move || {
                let _ = failures.send_event(UserEvent::VideoFailed(id));
            },
            move || {
                let _ = lost.send_event(UserEvent::AudioLost);
            },
        ) {
            Ok(player) => {
                tracing::info!(file = %path.display(), looping, "video playing");
                Some(player)
            }
            Err(error) => {
                tracing::error!(%error, file = %path.display(), "couldn't play the video");
                None
            }
        }
    }

    /// Every camera and display the playlist (its enabled slides) and the
    /// screens use, each with the largest size it is shown at on the open
    /// outputs (ADR-0078). None without outputs.
    fn wanted_live(&self) -> HashMap<LivePicture, (u32, u32)> {
        let mut wanted: HashMap<LivePicture, (u32, u32)> = HashMap::new();
        let sizes: Vec<(u32, u32)> = self
            .outputs
            .iter()
            .map(|output| output.surface.size())
            .collect();
        if sizes.is_empty() {
            return wanted;
        }
        let mut note = |element: &model::Element, slide_size: model::SlideSize| {
            let model::Element::LiveInput(live) = element else {
                return;
            };
            if live.hidden {
                return;
            }
            let Some(picture) = live_picture(live) else {
                return;
            };
            let scale = sizes
                .iter()
                .map(|&(width, height)| {
                    slide_render::Placement::fit(slide_size, width, height).scale
                })
                .fold(0.0, f32::max);
            // The whole picture, so a cropped one stays sharp (ADR-0077).
            let [_, _, width, height] = live.crop.whole(live.frame);
            let width = ((width as f32 * scale).round() as u32).clamp(2, 3840);
            let height = ((height as f32 * scale).round() as u32).clamp(2, 2160);
            let size = wanted.entry(picture).or_insert((2, 2));
            *size = (size.0.max(width), size.1.max(height));
        };
        for (slide, slide_size) in self.slides.iter().zip(self.slide_sizes.iter()) {
            if !slide.disabled {
                slide
                    .elements
                    .iter()
                    .for_each(|element| note(element, *slide_size));
            }
        }
        for look in &self.looks {
            look.slide
                .elements
                .iter()
                .for_each(|element| note(element, look.slide_size));
        }
        wanted
    }

    /// Keeps open every camera and display the playlist and screens use,
    /// and closes the others (ADR-0078). One shown larger than it was
    /// opened for opens again at the new size; a live picture on screen
    /// then gets a texture of that size.
    fn refresh_live_pool(&mut self) {
        let wanted = self.wanted_live();
        let before = self.live_pool.len();
        self.live_pool
            .retain(|picture, _| wanted.contains_key(picture));
        let mut resized = false;
        for (picture, size) in wanted {
            let current = self.live_pool.get(&picture).map(|warm| warm.size);
            if current.is_some_and(|current| current.0 >= size.0 && current.1 >= size.1) {
                continue;
            }
            let size = current.map_or(size, |current| {
                (current.0.max(size.0), current.1.max(size.1))
            });
            // The old one lets go of the camera first.
            let was_open = self.live_pool.remove(&picture).is_some();
            resized |= was_open;
            if let Some(player) = self.start_live(&picture, size) {
                tracing::info!(?picture, ?size, "live input kept open");
                self.live_pool.insert(picture, WarmLive { player, size });
            }
        }
        if self.live_pool.len() != before || resized {
            // What plays starts again, from the new players.
            self.playing.retain(|playing| playing.live.is_none());
            self.playing_for = None;
            for output in &mut self.outputs {
                output.composer = None;
            }
        }
    }

    /// Opens camera or display `picture`, its pictures made at `size`
    /// (ADR-0073, ADR-0076), not shown yet (ADR-0078); `None` if the display
    /// isn't connected. Its pictures wake the window thread like videos'.
    fn start_live(
        &self,
        picture: &LivePicture,
        size: (u32, u32),
    ) -> Option<crate::live::LivePlayer> {
        let picture = match picture {
            LivePicture::Camera(id) => crate::live::Picture::Camera(id.clone()),
            LivePicture::Display { label, pointer } => {
                let Some(display) = self
                    .connected
                    .iter()
                    .find(|display| display.label == *label)
                else {
                    tracing::info!(display = label, "a display to capture isn't connected");
                    return None;
                };
                crate::live::Picture::Screen(screen_of(display, *pointer)?)
            }
        };
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        crate::live::LivePlayer::start(
            crate::live::LiveSettings {
                picture: Some(picture),
                sound: None,
                volume: 1.0,
                audio_sink: None,
                size,
                showing: false,
            },
            move || {
                if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    let _ = frames.send_event(UserEvent::VideoFrame);
                }
            },
            || {},
        )
        .map_err(|error| tracing::error!(%error, "couldn't start the live input"))
        .ok()
    }

    /// Opens the sound input `device`, playing at `volume` (times Audio
    /// Output's volume, ADR-0080) through Audio Output (ADR-0076).
    fn start_live_sound(&self, device: &str, volume: f64) -> Option<crate::live::LivePlayer> {
        let lost = self.proxy.clone();
        crate::live::LivePlayer::start(
            crate::live::LiveSettings {
                picture: None,
                sound: Some(device.into()),
                volume: volume * self.level(),
                audio_sink: self.audio.sink(),
                size: (2, 2),
                showing: true,
            },
            || {},
            move || {
                let _ = lost.send_event(UserEvent::AudioLost);
            },
        )
        .map_err(|error| tracing::error!(%error, "couldn't start the live sound"))
        .ok()
    }

    /// Plays the live sound inputs of the slide on screen and stops any
    /// others (ADR-0076). One that was playing carries on; its volume
    /// follows the slide.
    fn play_target_live_sounds(&mut self, target: Content) {
        let wanted = match target {
            Content::Slide {
                presentation_version,
                index,
            } if !self.outputs.is_empty() => self
                .live_sounds_of
                .get(&(presentation_version, index))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut old = std::mem::take(&mut self.live_sounds);
        let mut sounds = Vec::with_capacity(wanted.len());
        for found in wanted {
            if sounds
                .iter()
                .any(|sound: &LiveSound| sound.device == found.device)
            {
                continue;
            }
            if let Some(index) = old.iter().position(|sound| sound.device == found.device) {
                let mut kept = old.remove(index);
                if let Some(player) = &kept.player {
                    player.set_volume(found.volume * self.level());
                }
                kept.volume = found.volume;
                sounds.push(kept);
                continue;
            }
            sounds.push(LiveSound {
                player: self.start_live_sound(&found.device, found.volume),
                device: found.device,
                volume: found.volume,
                route: self.audio.route(),
            });
        }
        drop(old);
        self.live_sounds = sounds;
    }

    /// Settings → Audio → Audio Output's volume (ADR-0080): every sound
    /// plays at `percent` of its own volume, at once.
    fn set_output_level(&mut self, percent: u32) {
        self.output_level = f64::from(percent.min(100)) / 100.0;
        tracing::info!(percent, "output volume");
        self.apply_levels();
    }

    /// A macro set the live slide's volume (ADR-0081): its sound plays at
    /// `percent` until another slide goes live.
    fn set_slide_level(&mut self, percent: u32) {
        self.slide_level = f64::from(percent.min(100)) / 100.0;
        self.slide_level_for = Some(self.shown);
        tracing::info!(percent, "slide volume");
        self.apply_levels();
    }

    /// How much every sound is multiplied by now: Audio Output's volume
    /// times the live slide's (ADR-0080, ADR-0081).
    fn level(&self) -> f64 {
        self.output_level * self.slide_level
    }

    /// Plays everything playing at the volumes now.
    fn apply_levels(&self) {
        let level = self.level();
        for playing in &self.playing {
            if let Some(player) = &playing.player {
                player.set_volume(playing.volume * level);
            }
        }
        for sound in &self.sounds {
            if let Some(player) = &sound.player {
                player.set_volume(sound.volume * level);
            }
        }
        for sound in &self.live_sounds {
            if let Some(player) = &sound.player {
                player.set_volume(sound.volume * level);
            }
        }
    }

    /// Settings → Audio → Audio Output (ADR-0046): videos play their sound
    /// through `device` (`None`: the default output), playing ones at once.
    fn set_audio_output(&mut self, device: Option<String>) {
        tracing::info!(?device, "sound device chosen");
        let proxy = self.proxy.clone();
        self.audio.choose(device, move || {
            let _ = proxy.send_event(UserEvent::AudioDevicesChanged);
        });
        self.move_sound(false);
    }

    /// Moves playing videos' sound to where it should go now (another
    /// device chosen, or the chosen one plugged in or out): each starts
    /// again from where it was, with the new sound sink (a moment's
    /// stutter). With `force`, even if the route looks the same (its
    /// device failed).
    fn move_sound(&mut self, force: bool) {
        let route = self.audio.route();
        let mut failed = Vec::new();
        for index in 0..self.playing.len() {
            let playing = &self.playing[index];
            if !force && playing.route == route {
                continue;
            }
            let (Some(old), Some(path)) = (&playing.player, playing.file.clone()) else {
                continue;
            };
            let settings = crate::video::PlaySettings {
                audio_sink: self.audio.sink(),
                ..old.settings_now()
            };
            let id = playing.id;
            // The old one lets go of its device first.
            self.playing[index].player = None;
            let player = self.start_player(id, &path, settings);
            if player.is_none() {
                failed.push(id);
            }
            let playing = &mut self.playing[index];
            playing.player = player;
            playing.route = route;
        }
        // Live sound inputs open again with the new sound sink (ADR-0076).
        for index in 0..self.live_sounds.len() {
            let sound = &self.live_sounds[index];
            if !force && sound.route == route {
                continue;
            }
            let (device, volume) = (sound.device.clone(), sound.volume);
            self.live_sounds[index].player = None;
            let player = self.start_live_sound(&device, volume);
            let sound = &mut self.live_sounds[index];
            sound.player = player;
            sound.route = route;
        }
        // Sounds on slides move too (ADR-0055).
        for index in 0..self.sounds.len() {
            let sound = &self.sounds[index];
            if !force && sound.route == route {
                continue;
            }
            let (Some(old), Some(path)) = (&sound.player, sound.file.clone()) else {
                continue;
            };
            let settings = crate::video::PlaySettings {
                audio_sink: self.audio.sink(),
                ..old.settings_now()
            };
            self.sounds[index].player = None;
            let id = self.next_player;
            self.next_player += 1;
            let player = self.start_player(id, &path, settings);
            let sound = &mut self.sounds[index];
            sound.player = player;
            sound.route = route;
        }
        tracing::info!(?route, "the sound moved");
        for id in failed {
            self.show_video_message(id);
        }
    }

    /// Player `id` can't play its video (ADR-0039): it stops, and a message
    /// shows in its place, saying why as far as is known.
    fn video_failed(&mut self, id: u64) {
        if let Some(playing) = self.playing.iter_mut().find(|playing| playing.id == id) {
            playing.player = None;
        }
        self.show_video_message(id);
    }

    /// Draws the message for player `id`'s video, which can't play, into
    /// its texture, and shows it on every output.
    fn show_video_message(&mut self, id: u64) {
        let Some(playing) = self.playing.iter().find(|playing| playing.id == id) else {
            return;
        };
        let (width, height) = playing.texture.size();
        let missing = playing.file.as_ref().is_none_or(|file| !file.is_file());
        let text = match playing.state {
            // The most useful thing to say first.
            _ if missing => "Video File Missing\nPlease add video",
            model::MediaState::Converting => {
                "This video is still converting.\nIt will play here once it's ready."
            }
            model::MediaState::Original => {
                "This computer can't play this video.\nTurn on video conversion in Settings → Video to play it."
            }
            model::MediaState::Unconvertible => {
                "This video couldn't be converted or played on this computer."
            }
            model::MediaState::Converted => "This video can't be played.",
        };
        let renderer = self.badge_renderer.get_or_insert_with(SlideRenderer::new);
        let message = match video_message(renderer, text, width, height) {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!(%error, "couldn't draw the video's message");
                return;
            }
        };
        let Some(gpu) = &self.gpu else {
            return;
        };
        let Some(playing) = self.playing.iter().find(|playing| playing.id == id) else {
            return;
        };
        gpu.write_video_frame(&playing.texture, width, height, width * 4, &message.rgba);
        for output in &self.outputs {
            if let Some((_, _, composer)) = &output.composer {
                composer.compose(gpu);
                output.window().request_redraw();
            }
        }
    }

    /// Shows or hides the frame-time overlay on every output (Settings →
    /// Debug, ADR-0040).
    fn set_debug_overlay(&mut self, on: bool) {
        if on {
            self.label_renderer.get_or_insert_with(SlideRenderer::new);
        } else {
            self.label_renderer = None;
        }
        let now = Instant::now();
        for output in &mut self.outputs {
            output.stats = on.then(|| FrameStats::new(now));
            if !on && let Some(gpu) = &self.gpu {
                output.surface.set_badge(gpu, Corner::TopLeft, None);
            }
            output.window().request_redraw();
        }
    }

    /// A video's file changed (it finished converting, ADR-0039): every
    /// image is drawn again, so slides showing it use the new file, and the
    /// video starts again from it.
    fn media_changed(&mut self, media: &model::MediaId) {
        tracing::info!(video = media.as_str(), "a video's file changed");
        self.textures.clear();
        self.pending.clear();
        self.generation += 1;
        for output in &mut self.outputs {
            output.showing = None;
            output.composer = None;
        }
        self.update(Instant::now());
    }

    /// Playing videos have new pictures: copies each to the GPU once, then
    /// draws every output showing them once (however many videos moved),
    /// and asks those windows to redraw (ADR-0053).
    fn video_frame(&mut self) {
        self.frames_pending
            .store(false, std::sync::atomic::Ordering::Release);
        let Some(gpu) = &self.gpu else {
            return;
        };
        let mut moved = false;
        for playing in &self.playing {
            if let Some(frame) = playing
                .gif
                .as_ref()
                .and_then(crate::gif::GifPlayer::take_frame)
            {
                gpu.write_video_frame(
                    &playing.texture,
                    frame.width,
                    frame.height,
                    frame.width * 4,
                    &frame.rgba,
                );
                moved = true;
                continue;
            }
            let Some(frame) = playing
                .player
                .as_ref()
                .and_then(crate::video::Player::take_frame)
                .or_else(|| {
                    playing
                        .live
                        .as_ref()
                        .and_then(|picture| self.live_pool.get(picture))
                        .and_then(|warm| warm.player.take_frame())
                })
            else {
                continue;
            };
            frame.with_pixels(|width, height, stride, pixels| {
                gpu.write_video_frame(&playing.texture, width, height, stride, pixels);
            });
            moved = true;
        }
        if !moved {
            return;
        }
        for output in &self.outputs {
            if let Some((_, _, composer)) = &output.composer {
                composer.compose(gpu);
                output.window().request_redraw();
            }
        }
    }

    /// Starts a crossfade on every output if what should be on screen
    /// changed and its image is ready everywhere, brings new or resized
    /// outputs up to date, then asks for nearby slides to be drawn.
    fn update(&mut self, now: Instant) {
        let target = self.target_content();
        // What each output should show (one blacked out on its own shows
        // black, ADR-0068).
        let wanted: Vec<Content> = self
            .outputs
            .iter()
            .map(|output| self.target_for(output, target))
            .collect();
        let changed =
            target != self.shown
                || self.outputs.iter().zip(&wanted).any(|(output, wanted)| {
                    output.showing.is_some_and(|showing| showing != *wanted)
                });

        if changed
            && self
                .outputs
                .iter()
                .zip(&wanted)
                .all(|(output, wanted)| self.ready(*wanted, output))
        {
            if target != self.shown {
                self.play_target_video(target);
            }
            for index in 0..self.outputs.len() {
                let wanted = wanted[index];
                if self.outputs[index].showing == Some(wanted) {
                    continue;
                }
                let fading_amount = Some(self.fade_amount(&self.outputs[index], now))
                    .filter(|amount| *amount < 1.0);
                let Some(image) = self.output_image(wanted, index) else {
                    continue;
                };
                let Some(gpu) = &self.gpu else {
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
                output.showing = Some(wanted);
                // The fade into a slide is its deck's; to black, the default.
                output.transition = Some(Transition {
                    started: now,
                    duration: match wanted {
                        Content::Slide { index, .. } => {
                            self.fades.get(index).copied().unwrap_or(FADE)
                        }
                        Content::Black => FADE,
                    },
                });
                output.window().request_redraw();
            }
            self.shown = target;
        }

        // A window opened while a slide was already live (a display
        // connected, or the first one opened): its videos start now.
        if !self.outputs.is_empty()
            && self.playing_for != Some(self.shown)
            && self
                .outputs
                .iter()
                .all(|output| self.ready(self.shown, output))
        {
            self.play_target_video(self.shown);
        }

        // New or resized outputs: cut straight to what they should show.
        for index in 0..self.outputs.len() {
            if self.outputs[index].showing.is_some() {
                continue;
            }
            let wanted = self.target_for(&self.outputs[index], self.shown);
            let Some(image) = self.output_image(wanted, index) else {
                continue;
            };
            let Some(gpu) = &self.gpu else {
                continue;
            };
            let output = &mut self.outputs[index];
            output.surface.set_images(gpu, image.clone(), image);
            output.showing = Some(wanted);
            output.window().request_redraw();
        }

        self.prepare_nearby_slides();
        self.update_props(now);
    }

    /// Props on screen (ADR-0069): each output fades each prop on or off
    /// as it should show there (not while that display is black), once its
    /// image is drawn at the output's size.
    fn update_props(&mut self, now: Instant) {
        for index in 0..self.outputs.len() {
            let label = self.outputs[index].label.clone();
            let size = self.outputs[index].surface.size();
            let black = self.show.display_black(&label);
            let mut changed = false;
            for prop in self.props.iter() {
                let wanted = prop.on(&label) && !black;
                let drawn = self
                    .prop_images
                    .get(&(prop.id, size))
                    .map(|(version, _)| *version);
                if wanted
                    && drawn != Some(prop.version)
                    && self.pending_props.insert((prop.id, prop.version, size))
                {
                    self.prerenderer.request(prerender::Request {
                        slides: Arc::from(vec![prop.design.slide.clone()]),
                        slide_size: prop.design.slide_size,
                        presentation_version: prop.version,
                        slide_index: 0,
                        screen: None,
                        look: None,
                        width: size.0,
                        height: size.1,
                        generation: self.generation,
                        prop: Some(prop.id),
                    });
                }
                // An older image shows until the new one is drawn.
                let show = wanted && drawn.is_some();
                let fades = &mut self.outputs[index].prop_fades;
                let fade = match fades.iter().position(|fade| fade.id == prop.id) {
                    Some(found) => &mut fades[found],
                    None => {
                        fades.push(crate::props::PropFade::new(prop.id, now));
                        let last = fades.len() - 1;
                        &mut fades[last]
                    }
                };
                if fade.shown != show {
                    fade.turn(show, prop.fade(), now);
                    changed = true;
                }
            }
            if changed {
                self.outputs[index].window().request_redraw();
            }
        }
    }

    /// Every slide image worth having right now: the live, next and previous
    /// slides at each output's size and look, most urgent first.
    fn wanted_images(&self) -> Vec<ImageKey> {
        let mut views: Vec<((u32, u32), Option<usize>)> = Vec::new();
        for output in &self.outputs {
            let view = self.view_of(output);
            if !views.contains(&view) {
                views.push(view);
            }
        }
        let mut wanted = Vec::new();
        for slide_index in self.show.slides_to_prepare() {
            for (size, look) in &views {
                wanted.push((self.presentation_version, slide_index, *size, *look));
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
                let (presentation_version, slide_index, (width, height), look) = key;
                self.prerenderer.request(prerender::Request {
                    slides: self.slides.clone(),
                    slide_size: self
                        .slide_sizes
                        .get(slide_index)
                        .copied()
                        .unwrap_or_default(),
                    presentation_version,
                    slide_index,
                    screen: look.and_then(|look| self.looks.get(look).cloned()),
                    look,
                    width,
                    height,
                    generation: self.generation,
                    prop: None,
                });
            }
        }
    }

    fn redraw(&mut self, window_id: WindowId) {
        let now = Instant::now();
        // Each display fades at its screen's pace, if it has its own.
        let amount = self
            .outputs
            .iter()
            .find(|output| output.window().id() == window_id)
            .map_or(1.0, |output| self.fade_amount(output, now));
        let Some(gpu) = &self.gpu else {
            return;
        };
        let label_renderer = &mut self.label_renderer;
        if let Some(ring) = &mut self.ring
            && let Some(strip) = ring
                .strips
                .iter_mut()
                .find(|strip| strip.window().id() == window_id)
        {
            // Solid red: one frame is enough.
            let size = strip.window().inner_size();
            strip.resize(gpu, size.width, size.height);
            let _ = strip.draw(gpu, 1.0);
            return;
        }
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
                Ok(image) => output.surface.set_badge(gpu, Corner::TopLeft, Some(&image)),
                Err(error) => tracing::warn!(%error, "could not draw debug overlay"),
            }
        }

        // Props over the picture, at how far each has faded (ADR-0069).
        let size = output.surface.size();
        let mut props = Vec::new();
        let mut props_fading = false;
        for prop in self.props.iter() {
            let Some(fade) = output.prop_fades.iter().find(|fade| fade.id == prop.id) else {
                continue;
            };
            props_fading |= fade.fading(now);
            let opacity = fade.opacity(now);
            if opacity > 0.001
                && let Some((version, view)) = self.prop_images.get(&(prop.id, size))
            {
                props.push(((prop.id, *version), view, opacity));
            }
        }
        output.surface.set_props(gpu, &props);

        let outcome = output.surface.draw(gpu, amount);
        let finished = Instant::now();
        let animating = amount < 1.0 || props_fading;
        // A playing video draws frame after frame too: they count towards
        // the overlay's frames per second like a fade's.
        let moving = animating || output.composer.is_some();

        if let FrameOutcome::Presented { waited } = outcome {
            if let Some(stats) = &mut output.stats {
                let work = (finished - now).saturating_sub(waited);
                stats.record(finished, work, output.moving);
            }
            if !self.startup_logged && matches!(output.showing, Some(Content::Slide { .. })) {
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
        output.moving = moving;
    }

    /// The OS says a window became visible: draw the frame it missed.
    fn window_visible(&mut self, window_id: WindowId) {
        // Ring strips are drawn once and skipped while hidden (macOS reports
        // new windows as hidden at first), so draw them when they show up.
        if let Some(strip) = self
            .ring
            .iter()
            .flat_map(|ring| &ring.strips)
            .find(|strip| strip.window().id() == window_id)
        {
            strip.window().request_redraw();
            return;
        }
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

/// Window settings that make the output cover `monitor`.
///
/// On Windows and Linux this is winit's borderless fullscreen (on Wayland, a
/// fullscreen-on-output request). On macOS that would be the system's own
/// fullscreen mode, which can show the menu bar on the projector, so the
/// window is instead a borderless window placed and raised by
/// `macos::cover_display`. That is plain text, not a doc link, because the
/// `macos` module only exists in macOS builds and the docs are also built
/// on Linux.
/// Where a live input's picture comes from (ADR-0076): `None` for a sound
/// input, or before a source is chosen.
fn live_picture(live: &model::LiveInputBox) -> Option<LivePicture> {
    let source = live.source.as_ref()?;
    match live.kind {
        model::LiveKind::Video => Some(LivePicture::Camera(source.id.clone())),
        model::LiveKind::Display => Some(LivePicture::Display {
            label: source.id.clone(),
            pointer: live.show_pointer,
        }),
        model::LiveKind::Audio | model::LiveKind::None => None,
    }
}

/// How the system's capture source finds `display` (ADR-0076). Must be
/// called on the main thread (macOS reads its screen list there).
fn screen_of(display: &ConnectedDisplay, pointer: bool) -> Option<crate::live::Screen> {
    let geometry = display.geometry();
    #[cfg(target_os = "macos")]
    let index = crate::macos::screen_index(&display.monitor)? as u64;
    #[cfg(target_os = "windows")]
    let index = {
        use winit::platform::windows::MonitorHandleExtWindows;
        display.monitor.hmonitor() as u64
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let index = 0;
    Some(crate::live::Screen {
        index,
        rect: (geometry.x, geometry.y, geometry.width, geometry.height),
        pointer,
    })
}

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

/// A video's message (ADR-0039, ADR-0041), drawn at the video's size:
/// light text, centered, on gray (so the video's shape shows on black).
fn video_message(
    renderer: &mut SlideRenderer,
    text: &str,
    width: u32,
    height: u32,
) -> Result<slide_render::RenderedSlide, slide_render::RenderError> {
    let size = model::SlideSize {
        width: width.max(1),
        height: height.max(1),
    };
    let mut background = model::Rectangle::new_on(size);
    background.frame = model::Frame {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
        rotation: 0,
    };
    background.fill = model::Color::rgb(0x3A, 0x3A, 0x45);
    let mut message = model::TextBox::filling(size, text);
    message.style.font_size = (size.height / 18).max(8);
    message.style.color = model::Color::rgb(0xE8, 0xE8, 0xEE);
    let slide = Slide {
        elements: vec![
            model::Element::Rectangle(background),
            model::Element::Text(message),
        ],
        ..Slide::default()
    };
    renderer.render(&slide, size, size.width, size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_are_made_at_the_size_shown_but_never_larger() {
        // A quarter of a 4K screen: a 1080p video is made at that size.
        assert_eq!(made_size((1920, 1080), (1028, 664)), (1028, 664));
        // Full screen on a bigger display: the video's own size.
        assert_eq!(made_size((1920, 786), (4112, 2658)), (1920, 786));
        // Odd sizes become even; nothing known yet: the video's size.
        assert_eq!(made_size((1920, 1080), (641, 361)), (642, 362));
        assert_eq!(made_size((1280, 720), (0, 0)), (1280, 720));
    }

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
    fn a_video_message_fills_the_video_with_text_on_gray() {
        let mut renderer = SlideRenderer::new();
        let message = video_message(&mut renderer, "This video is still converting.", 640, 360)
            .expect("draws");
        assert_eq!((message.width, message.height), (640, 360));
        assert_eq!(message.rgba.len(), 640 * 360 * 4);
        assert_eq!(&message.rgba[..4], &[0x3A, 0x3A, 0x45, 255], "gray, opaque");
        let light = message
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[0] > 200)
            .count();
        assert!(light > 100, "the text is drawn ({light} light pixels)");
    }

    #[test]
    fn transition_progress() {
        let start = Instant::now();
        let transition = Transition {
            started: start,
            duration: Duration::from_millis(400),
        };
        let deck = transition.duration;
        assert_eq!(transition.amount_over(start, deck), 0.0);
        assert!(
            (transition.amount_over(start + Duration::from_millis(100), deck) - 0.25).abs() < 1e-6
        );
        assert_eq!(
            transition.amount_over(start + Duration::from_secs(1), deck),
            1.0
        );
        // A screen's own, longer fade is still under way.
        let screen = Duration::from_secs(2);
        assert!(
            (transition.amount_over(start + Duration::from_secs(1), screen) - 0.5).abs() < 1e-6
        );
        assert_eq!(
            transition.amount_over(start, Duration::ZERO),
            1.0,
            "0 is a cut"
        );
    }

    #[test]
    fn keys_on_an_output_window_become_commands() {
        let named = |key| command_for_key(Key::Named(key));
        assert_eq!(named(NamedKey::ArrowRight), Some(Command::Next));
        assert_eq!(named(NamedKey::Space), Some(Command::Next));
        assert_eq!(named(NamedKey::PageDown), Some(Command::Next));
        assert_eq!(named(NamedKey::ArrowLeft), Some(Command::Previous));
        assert_eq!(named(NamedKey::PageUp), Some(Command::Previous));
    }

    #[test]
    fn escape_does_not_quit_the_output() {
        // Closing the output is the operator's job (Phase 3 exit criterion).
        assert_eq!(command_for_key(Key::Named(NamedKey::Escape)), None);
    }

    #[test]
    fn clear_and_black_have_no_keys() {
        // The owner decided clear and black belong in macros (later).
        for text in ["c", "C", "b", "B", "."] {
            assert_eq!(command_for_key(Key::Character(text)), None, "{text}");
        }
    }

    #[test]
    fn the_close_button_hit_test() {
        let rect = [900.0, 12.0, 988.0, 60.0];
        assert!(hits(rect, (950.0, 30.0)));
        assert!(hits(rect, (900.0, 12.0)), "edges count");
        assert!(!hits(rect, (899.0, 30.0)));
        assert!(!hits(rect, (950.0, 61.0)));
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

    #[test]
    fn display_list_marks_added_trial_outputs_and_missing_displays() {
        let assignments = DisplaySetup {
            displays: vec![
                ("PJ".to_string(), "Audience".to_string()),
                ("Hall TV".to_string(), "Audience".to_string()),
            ],
        };
        let connected = vec![
            DisplaySummary {
                label: "Built-in".into(),
                width: 3456,
                height: 2234,
                refresh_hz: Some(120),
                primary: true,
                capture: None,
            },
            DisplaySummary {
                label: "PJ".into(),
                width: 1024,
                height: 768,
                refresh_hz: Some(75),
                primary: false,
                capture: None,
            },
        ];
        let infos = display_infos(&connected, &assignments, &["Built-in"], &["PJ"]);
        assert_eq!(infos.len(), 3);
        assert_eq!(infos[0].label, "Built-in");
        assert!(
            infos[0].added && infos[0].on_trial,
            "on trial counts as added"
        );
        assert!(!infos[0].has_output);
        assert!(infos[1].added && !infos[1].on_trial);
        assert!(infos[1].has_output && infos[1].connected);
        assert_eq!(infos[2].label, "Hall TV");
        assert!(!infos[2].connected);
        assert!(infos[2].added);
    }
}
