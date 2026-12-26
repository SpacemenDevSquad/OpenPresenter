//! Remotes: devices that make an encrypted channel, pair once as a
//! Controller (with a password, if one is required), sign in with the
//! secret they were given, and then move through slides, run pinned
//! macros, put props on and off, and start, stop and reset timers. They
//! are sent the open playlist ahead, to draw the live slide themselves.

pub(crate) mod connection;
pub(crate) mod controls;
mod messages;
pub(crate) mod pictures;
pub(crate) mod playlist;
pub(crate) mod secure;

/// What a remote asks for. Each says what it wants, not what to toggle,
/// so it is safe to send twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteAction {
    /// The next slide (the first, if none is live), only if `from` is
    /// still live.
    Next {
        /// What the remote saw live.
        from: controls::LiveSlide,
    },
    /// The previous slide, only if `from` is still live.
    Previous {
        /// What the remote saw live.
        from: controls::LiveSlide,
    },
    /// Slide `slide` of `playlist`, counted in running order in the
    /// playlist as offered: only if that is still the open playlist,
    /// unchanged since.
    GoTo {
        /// The offered playlist's id.
        playlist: String,
        /// The slide's number in it.
        slide: usize,
    },
    /// Run the pinned macro `id`.
    RunMacro {
        /// The library's id for it.
        id: i64,
    },
    /// Put prop `id` on every display, or take it off.
    SetProp {
        /// The library's id for it.
        id: i64,
        /// On screen.
        on: bool,
    },
    /// Start or stop timer `id`.
    SetTimer {
        /// The library's id for it.
        id: i64,
        /// Counting.
        running: bool,
    },
    /// Reset timer `id`.
    ResetTimer {
        /// The library's id for it.
        id: i64,
    },
}
