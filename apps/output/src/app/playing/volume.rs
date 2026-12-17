//! How loud everything is.

use crate::app::running::Running;

impl Running {
    /// Settings → Audio → Audio Output's volume (ADR-0012): every sound
    /// plays at `percent` of its own volume, at once.
    pub(crate) fn set_output_level(&mut self, percent: u32) {
        self.output_level = f64::from(percent.min(100)) / 100.0;
        tracing::info!(percent, "output volume");
        self.apply_levels();
    }

    /// A macro set the live slide's volume (ADR-0014): its sound plays at
    /// `percent` until another slide goes live.
    pub(crate) fn set_slide_level(&mut self, percent: u32) {
        self.slide_level = f64::from(percent.min(100)) / 100.0;
        self.slide_level_for = Some(self.shown);
        tracing::info!(percent, "slide volume");
        self.apply_levels();
    }

    /// How much every sound is multiplied by now: Audio Output's volume
    /// times the live slide's (ADR-0012, ADR-0014).
    pub(crate) fn level(&self) -> f64 {
        self.output_level * self.slide_level
    }

    /// Plays everything playing at the volumes now.
    fn apply_levels(&self) {
        let level = self.level();
        for playing in &self.playing {
            if let Some(player) = &playing.player {
                player.set_volume(playing.volume * level);
            }
        }
        for sound in &self.sounds {
            if let Some(player) = &sound.player {
                player.set_volume(sound.volume * level);
            }
        }
        for sound in &self.live_sounds {
            if let Some(player) = &sound.player {
                player.set_volume(sound.volume * level);
            }
        }
    }
}
