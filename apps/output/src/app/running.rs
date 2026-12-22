//! What the output engine keeps while it runs.

use crate::app::UserEvent;
use crate::app::content::image::{Content, ImageKey, SlideImage};
use crate::app::playing::live_input::{LivePicture, LiveSound, WarmLive};
use crate::app::playing::sound::Sound;
use crate::app::playing::video::Playing;
use crate::app::transition::Transition;
use crate::displays::connected::{ConnectedDisplay, Geometry};
use crate::gpu::device::Gpu;
use crate::gpu::frame_stats::FrameStats;
use crate::gpu::surface::OutputSurface;
use crate::gpu::window_surface::WindowSurface;
use crate::server::ClientId;
use crate::slides::prerender::{self, Prerenderer};
use crate::slides::show::Show;
use database::{Database, DisplaySetup};
use model::{Presentation, Slide, SlideSize};
use protocol::{DisplayInfo, ServerMessage};
use slide_render::SlideRenderer;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::Instant;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

/// The window covering one display. Its outputs draw into it: one, or one
/// per part of a split display (ADR-0003).
pub(crate) struct OutputWindow {
    /// The display's label.
    pub(crate) label: String,
    pub(crate) geometry: Geometry,
    pub(crate) window: Arc<Window>,
    /// Its surface, and the thread that fetches its frame buffers so each
    /// display keeps its own refresh rate (ADR-0002).
    pub(crate) target: WindowSurface,
    /// True if a frame was skipped because the window wasn't visible, so it
    /// must be drawn when the window becomes visible.
    pub(crate) missed_frame: bool,
}

/// One output: a whole display, or one part of a split one (ADR-0003).
/// Everything shown goes to outputs, by label.
pub(crate) struct Output {
    /// Its own label: the display's, or its part's
    /// (`DisplaySplit::part_label`).
    pub(crate) label: String,
    /// The display it is on (its window's label).
    pub(crate) display: String,
    pub(crate) window: Arc<Window>,
    /// Its top-left corner in its window, in pixels.
    pub(crate) origin: (u32, u32),
    pub(crate) surface: OutputSurface,
    /// What this window's "to" image shows at its current size. `None` for
    /// a new or resized window still waiting for its image.
    pub(crate) showing: Option<Content>,
    /// The transition into what it shows (each window has its own: one
    /// display can be blacked out alone, ADR-0014).
    pub(crate) transition: Option<Transition>,
    /// How far each prop has come on or gone off (ADR-0014).
    pub(crate) prop_transitions: Vec<crate::slides::props::PropTransition>,
    /// True if the last frame drawn was part of a crossfade.
    pub(crate) animating: bool,
    /// True if the last frame drawn was part of a crossfade or a playing
    /// video (for the overlay's frames per second).
    pub(crate) moving: bool,
    /// While set, the mouse pointer and the ✕ are shown (until then).
    pub(crate) pointer_until: Option<Instant>,
    /// Where the mouse pointer last was, in this output's pixels.
    pub(crate) pointer_position: Option<(f32, f32)>,
    /// Frame-time statistics, only with `--debug`.
    pub(crate) stats: Option<FrameStats>,
    /// While it shows a slide with moving elements: which image, for which
    /// playing list (`Running::playing_serial`), and what draws them into
    /// it (ADR-0011).
    pub(crate) composer: Option<(ImageKey, u64, crate::gpu::composer::Composer)>,
}

/// The red ring along a display's edges (see `ring`).
pub(crate) struct Ring {
    pub(crate) label: String,
    /// One window per edge, each filled with red.
    pub(crate) strips: Vec<(Arc<Window>, WindowSurface)>,
}

impl Output {
    pub(crate) fn window(&self) -> &Arc<Window> {
        &self.window
    }

    /// Whether a point in its window, in pixels, is on this output.
    pub(crate) fn contains(&self, (x, y): (f32, f32)) -> bool {
        let (left, top) = (self.origin.0 as f32, self.origin.1 as f32);
        let (width, height) = self.surface.size();
        x >= left && y >= top && x < left + width as f32 && y < top + height as f32
    }
}

/// Everything that exists once the event loop runs. There may be no output
/// windows at all (nothing assigned or connected).
pub(crate) struct Running {
    /// Created with the first window, since there may be none at startup.
    pub(crate) gpu: Option<Gpu>,
    /// A window on each display shown, and the outputs drawn into them, in
    /// the windows' order.
    pub(crate) windows: Vec<OutputWindow>,
    pub(crate) outputs: Vec<Output>,
    /// Displays split into several outputs, by label (ADR-0003).
    pub(crate) splits: HashMap<String, model::DisplaySplit>,
    /// The props put on screen (ADR-0014), their images (by prop and
    /// output size: the version drawn, and the image), and the images
    /// being drawn.
    pub(crate) props: crate::slides::props::Props,
    pub(crate) prop_images: HashMap<(i64, (u32, u32)), (u64, wgpu::TextureView)>,
    pub(crate) pending_props: HashSet<(i64, u64, (u32, u32))>,
    /// The local database (ADR-0004), or `None` if it couldn't be opened
    /// (then nothing is shown, and opening is retried at every check).
    pub(crate) database: Option<Database>,
    /// The display setup, as last read from the database.
    pub(crate) setup: DisplaySetup,
    /// The database's data version when the setup was last read, to notice
    /// changes.
    pub(crate) data_version: Option<i64>,
    /// When displays and the database are checked next.
    pub(crate) next_check: Instant,
    /// Displays as last sent to clients, to send only changes.
    pub(crate) displays: Vec<DisplayInfo>,
    /// Displays added on trial and when the trial ends (ADR-0003).
    pub(crate) trials: Vec<(String, Instant)>,
    /// The display that should have the red ring, if any.
    pub(crate) highlight: Option<String>,
    /// The ring as drawn.
    pub(crate) ring: Option<Ring>,
    /// Pop-out preview windows, and those asked for and not yet opened.
    pub(crate) previews: Vec<crate::app::previews::Preview>,
    pub(crate) preview_requests: Vec<crate::app::previews::PreviewRequest>,
    /// How previews look: the operator's theme.
    pub(crate) preview_look: protocol::PreviewLook,

    pub(crate) presentation_name: String,
    pub(crate) presentation: Presentation,
    /// The church's CCLI license number (ADR-0010), for Song info text
    /// boxes.
    pub(crate) ccli_license: Option<u32>,
    /// The presentation's slides in running order, with what macros
    /// changed by class (ADR-0014), shared with the drawing thread.
    pub(crate) slides: Arc<[Slide]>,
    /// The size each slide is designed at: its deck's (ADR-0005).
    pub(crate) slide_sizes: Vec<SlideSize>,
    /// The transition into each slide: its own, or its deck's (ADR-0005).
    pub(crate) transitions: Vec<model::Transition>,
    /// Bumped on every new presentation.
    pub(crate) presentation_version: u64,
    /// The version the presentation had when it was loaded: later versions
    /// are edits of it, whose slides are the same slides.
    pub(crate) loaded_version: u64,
    pub(crate) show: Show,

    pub(crate) prerenderer: Prerenderer,
    /// Bumped whenever the set of output sizes changes, so the drawing
    /// thread can skip requests for sizes no longer needed.
    pub(crate) generation: u64,
    /// The screens displays use (ADR-0010), each once.
    pub(crate) looks: Vec<Arc<model::Screen>>,
    /// Each display's screen as the operator sent it, the changes macros
    /// made by class (ADR-0014), and what the timers show (ADR-0010):
    /// `looks` are the screens with these filled in, as are `slides`.
    pub(crate) sent_screens: Vec<protocol::DisplayScreen>,
    pub(crate) class_changes: crate::slides::classes::ClassChanges,
    pub(crate) live_texts: crate::slides::live_texts::LiveTexts,
    /// When the time of day next changes, while a slide, screen or prop
    /// shows it (ADR-0010); otherwise nothing ticks.
    pub(crate) next_clock: Option<Instant>,
    /// Which of `looks` each display (by label) uses; others show the
    /// default look.
    pub(crate) look_of: HashMap<String, usize>,
    /// Uploaded slide images.
    pub(crate) textures: HashMap<ImageKey, SlideImage>,
    /// The videos being played, one per moving piece of the slide on
    /// screen, in its order (ADR-0011).
    pub(crate) playing: Vec<Playing>,
    /// Each slide's sounds (ADR-0012), by presentation version and slide,
    /// as the drawing thread found them.
    pub(crate) sounds_of: HashMap<(u64, usize), Vec<prerender::FoundSound>>,
    /// The sounds playing: those of the slide on screen.
    pub(crate) sounds: Vec<Sound>,
    /// Every camera and display the playlist and screens use, kept open
    /// (ADR-0013).
    pub(crate) live_pool: HashMap<LivePicture, WarmLive>,
    /// Settings → Audio → Audio Output's volume (ADR-0012): every sound is
    /// multiplied by it, 1.0 (the most) by default.
    pub(crate) output_level: f64,
    /// The live slide's volume set by a macro (ADR-0014), and which slide
    /// it is for: back to 1.0 when another goes live.
    pub(crate) slide_level: f64,
    pub(crate) slide_level_for: Option<Content>,
    /// The live sound inputs playing (ADR-0013), and each slide's.
    pub(crate) live_sounds: Vec<LiveSound>,
    pub(crate) live_sounds_of: HashMap<(u64, usize), Vec<prerender::FoundLiveSound>>,
    /// The connected displays, as last listed: what display capture
    /// finds a display by (ADR-0013).
    pub(crate) connected: Vec<ConnectedDisplay>,
    /// For each moving piece of the slide on screen, in its order, which
    /// of `playing` draws it. Copies of one GIF share a player and its
    /// texture (they show the same frames, ADR-0009); each video has its
    /// own (copies may be trimmed differently).
    pub(crate) piece_players: Vec<usize>,
    /// Changes whenever `playing` changes, so composers are made again.
    pub(crate) playing_serial: u64,
    /// What `playing` was chosen for: the slide its videos belong to, once
    /// a window showed it. `None` while no window could (none open yet).
    pub(crate) playing_for: Option<Content>,
    /// The next player's id.
    pub(crate) next_player: u64,
    /// Where the live slide's only video or sound was last reported to be,
    /// and when to look again (`transport`).
    pub(crate) reported_playback: Option<protocol::Playback>,
    pub(crate) next_playback_report: Instant,
    /// Set while a `VideoFrame` event is on its way: players' new pictures
    /// wake the window thread once, however many videos play.
    pub(crate) frames_pending: Arc<std::sync::atomic::AtomicBool>,
    /// The sound device videos play through (ADR-0012).
    pub(crate) audio: crate::audio::output::AudioOutput,
    /// Wakes the window thread when the video has a new picture.
    pub(crate) proxy: EventLoopProxy<UserEvent>,
    /// Images requested from the drawing thread and not yet received.
    pub(crate) pending: HashSet<ImageKey>,
    /// What every output shows, or is fading to (an output blacked out on
    /// its own shows black instead, ADR-0014).
    pub(crate) shown: Content,

    /// Connected clients that completed the handshake, with their queues.
    pub(crate) clients: HashMap<ClientId, mpsc::Sender<ServerMessage>>,

    /// Draws the `--debug` overlay labels.
    pub(crate) label_renderer: Option<SlideRenderer>,
    /// Draws the ✕; created the first time it's needed.
    pub(crate) badge_renderer: Option<SlideRenderer>,
    pub(crate) launched: Instant,
    pub(crate) startup_logged: bool,
    /// Dropping this lets the keep-awake thread end.
    pub(crate) _keep_awake: mpsc::Sender<()>,
}
