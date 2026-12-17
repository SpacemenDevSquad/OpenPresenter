//! Show's play button and bar under the live preview: the live slide's
//! video or sound, when it has only one, can be paused and moved, and
//! where it is goes to the operator a few times a second while it plays.

use crate::app::playing::video::PieceKey;
use crate::app::running::Running;
use crate::video::player::Player;
use protocol::{Event, Playback};
use std::time::{Duration, Instant};

/// How often where it is goes to the operator while it plays: often
/// enough for the bar to move smoothly, rarely enough to cost nothing.
const REPORT_INTERVAL: Duration = Duration::from_millis(250);

impl Running {
    /// The live slide's video or sound, if it has exactly one.
    fn controlled_player(&self) -> Option<&Player> {
        let videos = self
            .playing
            .iter()
            .filter(|playing| matches!(playing.key, PieceKey::Video(_)))
            .map(|playing| playing.player.as_ref());
        let sounds = self.sounds.iter().map(|sound| sound.player.as_ref());
        let mut players = videos.chain(sounds);
        let only = players.next()?;
        if players.next().is_some() {
            return None;
        }
        only
    }

    /// Where the live slide's only video or sound is.
    pub(crate) fn playback(&self) -> Option<Playback> {
        let player = self.controlled_player()?;
        Some(Playback {
            position_ms: player.position_ms().unwrap_or(0),
            duration_ms: player.duration_ms(),
            paused: player.is_paused(),
        })
    }

    /// Pauses or plays the live slide's only video or sound.
    pub(crate) fn set_media_paused(&mut self, paused: bool) {
        if let Some(player) = self.controlled_player() {
            player.set_paused(paused);
        }
        self.next_playback_report = Instant::now();
    }

    /// Moves the live slide's only video or sound.
    pub(crate) fn seek_media(&mut self, position_ms: u64) {
        if let Some(player) = self.controlled_player() {
            player.seek(position_ms);
        }
        self.next_playback_report = Instant::now();
    }

    /// Tells the operator where it is, when it is time to and it changed.
    pub(crate) fn report_playback(&mut self, now: Instant) {
        if now < self.next_playback_report {
            return;
        }
        self.next_playback_report = now + REPORT_INTERVAL;
        let playback = self.playback();
        if playback != self.reported_playback {
            self.reported_playback = playback;
            self.broadcast(Event::PlaybackChanged(playback));
        }
    }

    /// When to report next: only while something plays, so a still slide
    /// wakes nothing.
    pub(crate) fn playback_wake(&self) -> Option<Instant> {
        self.reported_playback
            .filter(|playback| !playback.paused)
            .map(|_| self.next_playback_report)
    }
}
