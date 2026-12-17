//! Pausing a video or sound and moving it about (Show's play button and
//! bar under the live preview).

use crate::video::player::Player;
use crate::video::player::trim::{first_part, play_part};
use gstreamer as gst;
use gstreamer::prelude::*;
use std::sync::atomic::Ordering;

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
    pub fn seek(&self, position_ms: u64) {
        let parts = self
            .trim
            .lock()
            .map(|trim| trim.parts.clone())
            .unwrap_or_default();
        let Some((part, after)) = first_part(&parts, Some(position_ms)) else {
            return;
        };
        if let Err(error) = play_part(&self.pipeline, part, true) {
            tracing::warn!(%error, "couldn't move the video");
            return;
        }
        self.next_part.store(after, Ordering::Relaxed);
        self.ended.store(false, Ordering::Relaxed);
    }

    /// How long its file is, in milliseconds, once known.
    pub fn duration_ms(&self) -> Option<u64> {
        self.pipeline
            .query_duration::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/video/player/control.rs"]
mod tests;
