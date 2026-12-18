//! The play button and bar under the output preview: the live slide's
//! video or sound, when it has only one.

use crate::controller::Controller;
use crate::ui;
use protocol::{Command, Playback};
use slint::ComponentHandle;

impl Controller {
    /// The output engine says where the live slide's video or sound is.
    pub(crate) fn playback_changed(&mut self, playback: Option<Playback>) {
        self.live_playback = playback;
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let live_media = ui.global::<ui::LiveMedia>();
        live_media.set_shown(playback.is_some());
        let Some(playback) = playback else {
            return;
        };
        live_media.set_paused(playback.paused);
        live_media.set_position(playback.position_ms as f32);
        live_media.set_duration(playback.duration_ms.unwrap_or(0) as f32);
        live_media.set_position_text(clock(playback.position_ms).into());
        live_media.set_duration_text(playback.duration_ms.map_or("–".into(), clock).into());
    }

    /// The play button: pauses, or plays again.
    pub fn toggle_media_paused(&mut self) {
        if let Some(playback) = self.live_playback {
            self.link.send(Command::SetMediaPaused {
                paused: !playback.paused,
            });
        }
    }

    /// The bar was pressed: a playing video or sound holds still, silent,
    /// while it is dragged, and plays on when let go.
    pub fn scrub_started(&mut self) {
        let playing = self.live_playback.is_some_and(|playback| !playback.paused);
        self.resume_after_scrub = playing;
        if playing {
            self.link.send(Command::SetMediaPaused { paused: true });
        }
    }

    /// The bar was dragged to `position_ms`: the output shows that picture
    /// at once (it drops jumps it can't keep up with).
    pub fn scrubbed(&mut self, position_ms: f32) {
        let position_ms = position_ms.max(0.0) as u64;
        self.link.send(Command::SeekMedia { position_ms });
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::LiveMedia>()
                .set_position_text(clock(position_ms).into());
        }
    }

    /// The bar was let go at `position_ms`.
    pub fn scrub_ended(&mut self, position_ms: f32) {
        self.scrubbed(position_ms);
        if std::mem::take(&mut self.resume_after_scrub) {
            self.link.send(Command::SetMediaPaused { paused: false });
        }
    }
}

/// A time as a clock shows it: 0:05, 12:30, 1:02:03.
pub(crate) fn clock(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/output/playback.rs"]
mod tests;
