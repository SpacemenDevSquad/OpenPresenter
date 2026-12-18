//! Pausing a video or sound and moving it about (Show's play button and
//! bar under the live preview).

use crate::video::player::Player;
use crate::video::player::trim::{Trim, first_part, play_part};
use gstreamer as gst;
use gstreamer::prelude::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

impl Player {
    /// Pauses it, or plays it again: from the start of its first part if
    /// it had ended.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        if !paused && self.ended.load(Ordering::Relaxed) {
            self.seek(0);
        }
        let state = if paused {
            gst::State::Paused
        } else {
            gst::State::Playing
        };
        if let Err(error) = self.pipeline.set_state(state) {
            tracing::warn!(%error, paused, "couldn't pause or play the video");
        }
    }

    /// Paused, or ended without looping.
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed) || self.ended.load(Ordering::Relaxed)
    }

    /// Moves it to `position_ms` from its file's beginning, or the start of
    /// the next part that plays (ADR-0011); past the last part, to the start.
    /// While another jump is under way, this one waits for it (dragging
    /// Show's bar asks for many).
    pub fn seek(&self, position_ms: u64) {
        // Playing again after this must not start over.
        self.ended.store(false, Ordering::Relaxed);
        let Ok(mut seeking) = self.seeking.lock() else {
            return;
        };
        if let Some(position_ms) = seeking.request(position_ms, Instant::now())
            && !jump(
                &self.pipeline,
                &self.trim,
                &self.next_part,
                &self.ended,
                position_ms,
            )
        {
            seeking.failed();
        }
    }

    /// How long its file is, in milliseconds, once known.
    pub fn duration_ms(&self) -> Option<u64> {
        self.pipeline
            .query_duration::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }
}

/// Jumps to `position_ms` (see [`Player::seek`]) at once. False if it
/// couldn't.
pub(crate) fn jump(
    pipeline: &gst::Element,
    trim: &Mutex<Trim>,
    next_part: &AtomicUsize,
    ended: &AtomicBool,
    position_ms: u64,
) -> bool {
    let parts = trim
        .lock()
        .map(|trim| trim.parts.clone())
        .unwrap_or_default();
    let Some((part, after)) = first_part(&parts, Some(position_ms)) else {
        return false;
    };
    if let Err(error) = play_part(pipeline, part, true) {
        tracing::warn!(%error, "couldn't move the video");
        return false;
    }
    next_part.store(after, Ordering::Relaxed);
    ended.store(false, Ordering::Relaxed);
    true
}

#[cfg(test)]
#[path = "../../../tests/unit/video/player/control.rs"]
mod tests;
