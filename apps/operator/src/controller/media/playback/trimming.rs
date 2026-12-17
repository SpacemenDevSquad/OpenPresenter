//! Where the video starts and stops, and the parts it skips.

use crate::controller::Controller;
use crate::controller::media::playback::times::{format_time, parse_time};
use model::VideoSkip;

/// The shortest part (or skip) that can be chosen.
pub(crate) const MIN_LENGTH_MS: u64 = 100;

/// How long a new skip is, if there is room.
const SKIP_LENGTH_MS: u64 = 5000;

impl Controller {
    /// The start bar was dragged (`ms`) or the start time typed: moves the
    /// start, never past the end. It plays (or shows) from there.
    pub fn playback_set_start(&mut self, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        session.start_ms = (ms.max(0.0) as u64).min(session.end_ms.saturating_sub(MIN_LENGTH_MS));
        let start = session.start_ms;
        session.jump(start);
        self.show_playback(true);
    }

    /// The end bar was dragged (`ms`) or the end time typed: moves the
    /// end, never before the start or past the video's end. Paused, it
    /// shows that picture; playing, it carries on and now stops there.
    pub fn playback_set_end(&mut self, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        session.end_ms = (ms.max(0.0) as u64).clamp(
            session.start_ms + MIN_LENGTH_MS,
            session.duration_ms.max(session.start_ms + MIN_LENGTH_MS),
        );
        let end = session.end_ms;
        session.show_or_carry_on(end);
        self.show_playback(true);
    }

    /// The start time was typed in. Something that isn't a time puts the
    /// old one back.
    pub fn playback_set_start_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.playback_set_start(ms as f32),
            None => self.show_playback(true),
        }
    }

    /// The end time was typed in.
    pub fn playback_set_end_text(&mut self, text: &str) {
        match parse_time(text) {
            Some(ms) => self.playback_set_end(ms as f32),
            None => self.show_playback(true),
        }
    }

    /// Add Skip (ADR-0011): a 5-second skip from the play line (shorter if
    /// another skip or the end bar comes first), selected. On a skip,
    /// selects that one instead.
    pub fn playback_add_skip(&mut self) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let at = session
            .position()
            .min(session.end_ms.saturating_sub(MIN_LENGTH_MS));
        if let Some(index) = session
            .skips
            .iter()
            .position(|skip| skip.start_ms <= at && at < skip.end_ms)
        {
            session.selected_skip = Some(index);
        } else {
            let limit = session
                .skips
                .iter()
                .map(|skip| skip.start_ms)
                .filter(|&start| start > at)
                .min()
                .unwrap_or(session.end_ms)
                .min(session.end_ms);
            let end = (at + SKIP_LENGTH_MS).min(limit);
            if end >= at + MIN_LENGTH_MS {
                session.skips.push(VideoSkip {
                    start_ms: at,
                    end_ms: end,
                });
                session.skips.sort_by_key(|skip| skip.start_ms);
                session.selected_skip = session.skips.iter().position(|skip| skip.start_ms == at);
                session.show_or_carry_on(at);
            }
        }
        self.show_playback(true);
    }

    /// Remove Skip, or Delete: removes the selected skip.
    pub fn playback_remove_skip(&mut self) {
        let Some(session) = &mut self.playback else {
            return;
        };
        if let Some(index) = session.selected_skip.take()
            && index < session.skips.len()
        {
            session.skips.remove(index);
            let position = session.position();
            session.show_or_carry_on(position);
        }
        self.show_playback(true);
    }

    /// A skip was clicked (`index`; -1 for none).
    pub fn playback_select_skip(&mut self, index: i32) {
        if let Some(session) = &mut self.playback {
            session.selected_skip = usize::try_from(index)
                .ok()
                .filter(|&index| index < session.skips.len());
        }
        self.show_playback(true);
    }

    /// Skip `index`'s start bar was dragged (`ms`) or its time typed:
    /// moves it, never over the skip before it or past its own end.
    pub fn playback_set_skip_start(&mut self, index: i32, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|&index| index < session.skips.len())
        else {
            return;
        };
        let lower = index
            .checked_sub(1)
            .map_or(0, |before| session.skips[before].end_ms);
        let upper = session.skips[index]
            .end_ms
            .saturating_sub(MIN_LENGTH_MS)
            .max(lower);
        let start = (ms.max(0.0) as u64).clamp(lower, upper);
        session.skips[index].start_ms = start;
        session.selected_skip = Some(index);
        session.show_or_carry_on(start);
        self.show_playback(true);
    }

    /// Skip `index`'s end bar was dragged (`ms`) or its time typed: moves
    /// it, never before its own start or over the skip after it.
    pub fn playback_set_skip_end(&mut self, index: i32, ms: f32) {
        let Some(session) = &mut self.playback else {
            return;
        };
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|&index| index < session.skips.len())
        else {
            return;
        };
        let lower = session.skips[index].start_ms + MIN_LENGTH_MS;
        let upper = session
            .skips
            .get(index + 1)
            .map_or(session.duration_ms, |after| after.start_ms)
            .max(lower);
        let end = (ms.max(0.0) as u64).clamp(lower, upper);
        session.skips[index].end_ms = end;
        session.selected_skip = Some(index);
        session.show_or_carry_on(end);
        self.show_playback(true);
    }

    /// The selected skip's start time was typed in.
    pub fn playback_set_skip_start_text(&mut self, text: &str) {
        let selected = self.selected_skip();
        match (parse_time(text), selected) {
            (Some(ms), Some(index)) => self.playback_set_skip_start(index, ms as f32),
            _ => self.show_playback(true),
        }
    }

    /// The selected skip's end time was typed in.
    pub fn playback_set_skip_end_text(&mut self, text: &str) {
        let selected = self.selected_skip();
        match (parse_time(text), selected) {
            (Some(ms), Some(index)) => self.playback_set_skip_end(index, ms as f32),
            _ => self.show_playback(true),
        }
    }

    pub(crate) fn selected_skip(&self) -> Option<i32> {
        self.playback
            .as_ref()?
            .selected_skip
            .and_then(|index| i32::try_from(index).ok())
    }

    /// Times typed but not yet entered count too (Done was clicked while
    /// typing).
    pub(crate) fn apply_typed_times(&mut self) {
        let Some(session) = &self.playback else {
            return;
        };
        let window = &session.window;
        let typed = |text: slint::SharedString, ms: u64| {
            (text != format_time(ms)).then(|| text.to_string())
        };
        let start = typed(window.get_start_text(), session.start_ms);
        let end = typed(window.get_end_text(), session.end_ms);
        let skip = session
            .selected_skip
            .and_then(|index| session.skips.get(index))
            .copied();
        let skip_start = skip.and_then(|skip| typed(window.get_skip_start_text(), skip.start_ms));
        let skip_end = skip.and_then(|skip| typed(window.get_skip_end_text(), skip.end_ms));
        if let Some(text) = start {
            self.playback_set_start_text(&text);
        }
        if let Some(text) = end {
            self.playback_set_end_text(&text);
        }
        if let Some(text) = skip_start {
            self.playback_set_skip_start_text(&text);
        }
        if let Some(text) = skip_end {
            self.playback_set_skip_end_text(&text);
        }
    }
}
