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

    /// The bar was clicked or dragged to `position_ms`.
    pub fn seek_media(&mut self, position_ms: f32) {
        self.link.send(Command::SeekMedia {
            position_ms: position_ms.max(0.0) as u64,
        });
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
