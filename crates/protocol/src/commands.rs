//! What the operator asks the output engine to do.

use crate::displays::SplitDisplay;
use crate::previews::PreviewLook;
use model::Presentation;
use serde::{Deserialize, Serialize};

/// How long a display added with [`Command::AddDisplay`] stays without
/// being confirmed before the output engine removes it again.
pub const DISPLAY_TRIAL_SECONDS: u64 = 15;

/// Things a client can ask the output engine to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Replace the presentation. Nothing goes live until a slide is chosen.
    LoadPresentation {
        /// Name to show for it, such as the file name.
        name: String,
        /// The presentation.
        presentation: Presentation,
    },
    /// Replace the presentation with an edited version of the same one (for
    /// example after importing more slides). The live slide stays up if it
    /// still exists, so the projector doesn't flicker.
    UpdatePresentation {
        /// Name to show for it, such as the file name.
        name: String,
        /// The edited presentation.
        presentation: Presentation,
    },
    /// Show a slide, counting across all items in running order. Also turns
    /// clear and black off. Out-of-range indexes are ignored.
    GoToSlide {
        /// Slide number, starting at 0.
        index: usize,
    },
    /// Show the next slide (the first one if none is live yet). Also turns
    /// clear and black off.
    Next,
    /// Show the previous slide. Also turns clear and black off.
    Previous,
    /// Hide (or bring back) the slide text.
    SetClear {
        /// True to clear.
        on: bool,
    },
    /// Black out (or bring back) every output. Clears any one display's
    /// own black ([`Command::SetDisplayBlack`]).
    SetBlack {
        /// True for black.
        on: bool,
    },
    /// Black out (or bring back) one display only (ADR-0014), whatever the
    /// others show. Moving to a slide brings it back, as with
    /// [`Command::SetBlack`].
    SetDisplayBlack {
        /// Display label, as in [`DisplayInfo::label`](crate::DisplayInfo::label).
        display: String,
        /// True for black.
        on: bool,
    },
    /// Lays a prop over whatever shows (ADR-0014), on one display or on
    /// every display (`display` `None`, displays added later included). It
    /// fades on over its own fade time and stays, through slide changes,
    /// until taken off; a blacked-out display hides it. Sent whole, as the
    /// output engine doesn't open the library; sending it again with an
    /// edited design updates it.
    ShowProp {
        /// Which prop (its id in the library).
        prop: i64,
        /// The prop.
        design: Box<model::Design>,
        /// Display label, as in [`DisplayInfo::label`](crate::DisplayInfo::label); `None` for every
        /// display.
        display: Option<String>,
    },
    /// Takes a prop off one display, or off every display (`None`), fading
    /// out over its fade time.
    HideProp {
        /// Which prop.
        prop: i64,
        /// Display label; `None` for every display.
        display: Option<String>,
    },
    /// Takes every prop off every display.
    HideAllProps,
    /// Text boxes of class `class`, on the slides, props and screens, show
    /// `text` instead of their own (ADR-0014). Not saved: gone when the
    /// output engine restarts.
    SetClassText {
        /// The class name (as set in an element's Config).
        class: String,
        /// What they show.
        text: String,
    },
    /// What the library's timers show now (ADR-0014), for text boxes
    /// showing one (ADR-0010): sent when any of them changes, about once a
    /// second while one runs. Every timer, each time.
    SetTimerTexts {
        /// Each timer's text and whether it is past zero.
        timers: Vec<TimerText>,
    },
    /// Hides (or shows again) the elements of class `class`, on the
    /// slides, props and screens (ADR-0014). Not saved: gone when the output engine restarts.
    SetClassHidden {
        /// The class name.
        class: String,
        /// True to hide.
        hidden: bool,
    },
    /// Start showing the output on a display, **on trial**: unless
    /// [`Command::ConfirmDisplay`] arrives within [`DISPLAY_TRIAL_SECONDS`],
    /// the output engine removes it again by itself. This way a display
    /// that covers the operator's own screen can't lock anyone out
    /// (ADR-0003). Not saved until confirmed.
    AddDisplay {
        /// Display label, as in [`DisplayInfo::label`](crate::DisplayInfo::label).
        display: String,
    },
    /// Keep a display added with [`Command::AddDisplay`]. Saved in the
    /// output engine's local database (ADR-0004).
    ConfirmDisplay {
        /// Display label.
        display: String,
    },
    /// Stop showing the output on a display (confirmed or on trial). Saved.
    RemoveDisplay {
        /// Display label.
        display: String,
    },
    /// Draw a red ring along the edges of a display, or of one output of a
    /// split display, over whatever it shows, so the user can see which
    /// one they're choosing; or remove the ring with `None`.
    HighlightDisplay {
        /// Display or output label, or `None` for no ring.
        display: Option<String>,
    },
    /// The screen each display uses (ADR-0010): displays not listed show
    /// the default look. Replaces the previous list. The operator sends it
    /// after connecting and whenever a screen or a display's choice
    /// changes. Pictures on screens are read from the shared database, as
    /// for slides.
    SetScreens {
        /// Each display that has a screen, by display label.
        screens: Vec<DisplayScreen>,
    },
    /// A video's file changed (ADR-0011): it finished converting, so slides
    /// showing it now play the converted file. The output engine reads the
    /// video's new file from the database and draws again.
    MediaChanged {
        /// The video.
        media: model::MediaId,
    },
    /// Shows or hides the frame-time overlay (draw time and frames per
    /// second) in a corner of every output window (Settings → Maintenance → Developer,
    /// ADR-0011), as `--debug` does.
    SetDebugOverlay {
        /// Shown.
        on: bool,
    },
    /// The church's CCLI license number (Settings → Deck), for the last
    /// line of Song info text boxes (ADR-0010). Sent after connecting and
    /// whenever it changes.
    SetCcliLicense {
        /// The number; `None` leaves the line out.
        number: Option<u32>,
    },
    /// The sound device slides play their sound through (Settings → Audio
    /// → Audio Output, ADR-0012). Sent after connecting and whenever it
    /// changes; a playing video moves to it at once.
    SetAudioOutput {
        /// The device's id as GStreamer's device monitor gives it (on
        /// macOS its Core Audio unique id), or `None` for the computer's
        /// default output. A device that isn't plugged in plays nothing
        /// until it is.
        device: Option<String>,
    },
    /// How loud everything the output engine plays is (Settings → Audio →
    /// Audio Output's volume, ADR-0012): `percent` of each sound's own
    /// volume, 100 (the default) as it is. Sent after connecting and
    /// whenever it changes.
    SetOutputLevel {
        /// From 0 (silent) to 100.
        percent: u32,
    },
    /// How loud the live slide's sound is (a macro's "set this slide's
    /// volume", ADR-0014): `percent` of its videos', sounds' and live
    /// sound inputs' own volumes, until another slide goes live (then 100
    /// again). Never saved.
    SetSlideLevel {
        /// From 0 (silent) to 100.
        percent: u32,
    },
    /// Pauses (or plays again) the live slide's video or sound, when it has
    /// only one ([`Event::PlaybackChanged`](crate::Event::PlaybackChanged)).
    /// Played again after it ended, it starts over.
    SetMediaPaused {
        /// True to pause.
        paused: bool,
    },
    /// Moves the live slide's only video or sound to `position_ms` from its
    /// beginning. Skipped parts (ADR-0011) are jumped over.
    SeekMedia {
        /// Milliseconds from the beginning of its file.
        position_ms: u64,
    },
    /// Which video decoders the output engine uses (Settings → Video →
    /// Video decoder, ADR-0011). Sent after connecting and whenever it
    /// changes; videos already playing keep theirs.
    SetVideoDecoder {
        /// The choice.
        decoder: VideoDecoder,
    },
    /// Open a window on the computer's own screen that shows what a
    /// display shows, or bring it forward if it is open already. It closes
    /// with its close button, or when the display goes.
    PopOutPreview {
        /// Which display (its label).
        display: String,
        /// The display's name, shown at the top of the window.
        title: String,
    },
    /// The displays split into several outputs (ADR-0003); displays not
    /// listed show one output. Replaces the previous list. The operator
    /// sends it after connecting and whenever a split changes.
    SetDisplaySplits {
        /// Each split display.
        splits: Vec<SplitDisplay>,
    },
    /// How pop-out previews look: the operator's theme. Sent after
    /// connecting and whenever the theme changes; open previews follow.
    SetPreviewLook {
        /// The colors.
        look: PreviewLook,
    },
    /// Close the output engine. Sent when the operator quits normally.
    Shutdown,
}

/// Which video decoders play videos (ADR-0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VideoDecoder {
    /// Whichever GStreamer ranks best (usually the hardware's).
    #[default]
    Auto,
    /// Only the system's hardware decoders: VideoToolbox on macOS,
    /// Direct3D 11 on Windows, VA-API on Linux. A video they can't decode
    /// shows a message instead.
    Hardware,
    /// Only software decoders.
    Software,
}

/// A display and the screen it uses (ADR-0010).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayScreen {
    /// The display's label (see [`DisplayInfo::label`](crate::DisplayInfo::label)).
    pub display: String,
    /// The screen.
    pub screen: model::Screen,
}

/// What one of the library's timers shows now (ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerText {
    /// The timer's id in the library.
    pub timer: i64,
    /// As the Show tab's Timers list shows it, such as "4:59".
    pub text: String,
    /// It keeps counting and is past zero.
    pub overtime: bool,
}
