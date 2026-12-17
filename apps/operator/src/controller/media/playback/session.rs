//! The video that is open in the Playback window.

use crate::controller::editor::state::EditorPlace;
use crate::ui::{PlaybackWindow, SkipData};
use media::VideoPreview;
use model::VideoSkip;
use slint::VecModel;
use std::rc::Rc;

/// Closer than this to a part's end counts as at its end: Play goes on
/// from the next part.
pub(crate) const END_MARGIN_MS: u64 = 50;

/// The open Playback window.
pub(crate) struct PlaybackSession {
    pub(crate) window: PlaybackWindow,
    /// `None` if the video can't be played (its message is shown).
    pub(crate) preview: Option<VideoPreview>,
    /// Which video element it is for.
    pub(crate) place: EditorPlace,
    pub(crate) element: usize,
    pub(crate) media: model::MediaId,
    pub(crate) duration_ms: u64,
    pub(crate) start_ms: u64,
    pub(crate) end_ms: u64,
    /// In order, not overlapping.
    pub(crate) skips: Vec<VideoSkip>,
    pub(crate) selected_skip: Option<usize>,
    /// The timebar's skips, changed row by row so a dragged bar keeps its
    /// drag.
    pub(crate) skip_model: Rc<VecModel<SkipData>>,
    pub(crate) looping: bool,
    pub(crate) playing: bool,
    /// How loud, in percent: 50 as recorded (ADR-0011).
    pub(crate) volume: u32,
    /// Where the part playing now stops.
    pub(crate) stop_ms: u64,
    /// Tells this window's preview reports from an earlier window's.
    pub(crate) serial: u64,
}

impl PlaybackSession {
    /// Where the preview is, kept between the bars.
    pub(crate) fn position(&self) -> u64 {
        self.preview
            .as_ref()
            .and_then(VideoPreview::position_ms)
            .unwrap_or(self.start_ms)
            .clamp(self.start_ms, self.end_ms)
    }

    /// The parts that play: between the bars, without the skips.
    pub(crate) fn parts(&self) -> Vec<(u64, Option<u64>)> {
        model::play_parts(self.start_ms, Some(self.end_ms), &self.skips)
    }

    /// Plays from `from` to the end of its part; from the next part if
    /// `from` is skipped, or from the first if it is past them all. Returns
    /// false if nothing plays (all skipped, or no preview).
    pub(crate) fn play_from(&mut self, from: u64) -> bool {
        let parts = self.parts();
        let part = parts
            .iter()
            .copied()
            .find(|&(_, end)| end.is_none_or(|end| from + END_MARGIN_MS < end))
            .or_else(|| parts.first().copied());
        let (Some((start, end)), Some(preview)) = (part, &self.preview) else {
            return false;
        };
        let end = end.unwrap_or(self.end_ms);
        let from = if from < start || from + END_MARGIN_MS >= end {
            start
        } else {
            from
        };
        self.stop_ms = end;
        preview.seek(from, Some(end));
        preview.play();
        true
    }

    /// Jumps to `ms` (between the bars). While playing it carries on from
    /// there; while paused it shows that picture.
    pub(crate) fn jump(&mut self, ms: u64) {
        let ms = ms.clamp(self.start_ms, self.end_ms);
        if self.playing {
            self.play_from(ms);
        } else if let Some(preview) = &self.preview {
            preview.seek(ms, None);
        }
    }

    /// Shows the picture at `ms` while paused (a dragged bar); while
    /// playing, carries on, stopping where the parts now end.
    pub(crate) fn show_or_carry_on(&mut self, ms: u64) {
        if self.playing {
            let position = self.position();
            self.play_from(position);
        } else if let Some(preview) = &self.preview {
            preview.seek(ms, None);
        }
    }
}
