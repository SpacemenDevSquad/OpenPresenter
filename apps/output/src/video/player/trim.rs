//! The part of a video that plays.

use gstreamer as gst;
use gstreamer::prelude::*;

/// The parts of a video that play (ADR-0011), in order: each a
/// start and an end (`None`: the video's end), in milliseconds from its
/// beginning ([`model::play_parts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trim {
    /// The parts; empty if everything is skipped (nothing plays).
    pub parts: Vec<(u64, Option<u64>)>,
}

impl Default for Trim {
    /// The whole video.
    fn default() -> Self {
        Self {
            parts: vec![(0, None)],
        }
    }
}

impl Trim {
    /// The whole video: nothing to jump to.
    pub(crate) fn is_whole(&self) -> bool {
        self.parts == [(0, None)]
    }
}

/// Plays `part` as a segment: GStreamer says when it ends instead of
/// ending the stream. `flush` drops what was playing (a jump); without it
/// the part follows what is playing seamlessly.
pub(crate) fn play_part(
    pipeline: &gst::Element,
    (start_ms, end_ms): (u64, Option<u64>),
    flush: bool,
) -> Result<(), gst::glib::BoolError> {
    let mut flags = gst::SeekFlags::ACCURATE | gst::SeekFlags::SEGMENT;
    if flush {
        flags |= gst::SeekFlags::FLUSH;
    }
    let stop = end_ms.map(gst::ClockTime::from_mseconds);
    pipeline.seek(
        1.0,
        flags,
        gst::SeekType::Set,
        Some(gst::ClockTime::from_mseconds(start_ms)),
        // Always set: without an end, to the video's end (`None`).
        // Leaving it unset keeps an earlier stop, which may be before
        // the new start.
        gst::SeekType::Set,
        stop,
    )
}

/// The first part to play from `from_ms` (or from the start), and the
/// index of the part after it.
pub(crate) fn first_part(
    parts: &[(u64, Option<u64>)],
    from_ms: Option<u64>,
) -> Option<((u64, Option<u64>), usize)> {
    let from_start = || parts.first().map(|&part| (part, 1));
    let Some(at) = from_ms else {
        return from_start();
    };
    parts
        .iter()
        .enumerate()
        .find(|&(_, &(_, end))| end.is_none_or(|end| at < end))
        .map(|(index, &(start, end))| ((at.max(start), end), index + 1))
        .or_else(from_start)
}

#[cfg(test)]
#[path = "../../../tests/unit/video/player/trim.rs"]
mod tests;
