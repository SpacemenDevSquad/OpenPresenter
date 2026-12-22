//! The displays the output engine has.

use serde::{Deserialize, Serialize};

/// One display, as the output engine sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayInfo {
    /// Unique name, used to assign it (see ADR-0003).
    pub label: String,
    /// Width in pixels (0 if not connected).
    pub width: u32,
    /// Height in pixels (0 if not connected).
    pub height: u32,
    /// Refresh rate in Hz, if known.
    pub refresh_hz: Option<u32>,
    /// The OS's main display.
    pub primary: bool,
    /// Connected right now.
    pub connected: bool,
    /// Added: the output shows on it whenever it's connected.
    pub added: bool,
    /// Added on trial and not confirmed yet (see [`Command::AddDisplay`](crate::Command::AddDisplay)).
    pub on_trial: bool,
    /// An output window is open on it right now.
    pub has_output: bool,
    /// How this computer's display capture finds it (ADR-0013), for the
    /// editor's preview of a display capture; `None` if it isn't
    /// connected (or can't be captured).
    pub capture: Option<CaptureSpot>,
}

/// Where a connected display is for display capture (ADR-0013): what each
/// system's capture source finds it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSpot {
    /// Its place in AppKit's screen list (macOS), its `HMONITOR`
    /// (Windows), or 0 (Linux).
    pub index: u64,
    /// Left edge, in physical pixels (Linux under X11).
    pub x: i32,
    /// Top edge, in physical pixels.
    pub y: i32,
    /// Width, in physical pixels.
    pub width: u32,
    /// Height, in physical pixels.
    pub height: u32,
}

/// A display split into several outputs (ADR-0003). Each output's label
/// ([`model::DisplaySplit::part_label`]) stands for it in every other
/// command, like a display's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitDisplay {
    /// The display's label (see [`DisplayInfo::label`]).
    pub display: String,
    /// How it is split.
    pub split: model::DisplaySplit,
}
