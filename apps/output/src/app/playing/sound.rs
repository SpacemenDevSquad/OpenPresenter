//! Playing the sounds on the live slide.

use crate::app::UserEvent;
use crate::app::content::image::Content;
use crate::app::running::Running;

/// A sound playing while its slide is live (ADR-0012).
pub(crate) struct Sound {
    /// Which sound: it keeps playing when the next slide has it too.
    pub(crate) media: model::MediaId,
    pub(crate) file: Option<std::path::PathBuf>,
    /// `None` if it couldn't start (logged).
    pub(crate) player: Option<crate::video::player::Player>,
    /// Where its sound goes (ADR-0012).
    pub(crate) route: crate::audio::output::Route,
    /// How much its sound is multiplied by, before Audio Output's volume
    /// (ADR-0012).
    pub(crate) volume: f64,
}

impl Running {
    /// Plays the sounds of the slide that should be on screen and stops any
    /// others (ADR-0012). A sound that was playing carries on when the next
    /// slide has it too; its Loop, Trim and Volume follow the slide.
    pub(crate) fn play_target_sounds(&mut self, target: Content) {
        self.play_target_live_sounds(target);
        let wanted = match target {
            Content::Slide {
                presentation_version,
                index,
            } if !self.outputs.is_empty() => self
                .sounds_of
                .get(&(presentation_version, index))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut old = std::mem::take(&mut self.sounds);
        let mut sounds = Vec::with_capacity(wanted.len());
        for found in wanted {
            let trim = crate::video::player::trim::Trim {
                parts: found.audio.play_parts(),
            };
            if let Some(index) = old.iter().position(|sound| sound.media == found.media) {
                let mut kept = old.remove(index);
                if let Some(player) = &kept.player {
                    player.set_looping(found.audio.looping);
                    player.set_trim(trim);
                    player.set_volume(found.audio.volume_factor() * self.level());
                }
                kept.volume = found.audio.volume_factor();
                sounds.push(kept);
                continue;
            }
            let id = self.next_player;
            self.next_player += 1;
            let route = self.audio.route();
            let player = found.file.as_deref().and_then(|path| {
                self.start_player(
                    id,
                    path,
                    crate::video::player::PlaySettings {
                        looping: found.audio.looping,
                        trim,
                        volume: found.audio.volume_factor() * self.level(),
                        from_ms: None,
                        audio_sink: self.audio.sink(),
                        size: None,
                        sound_only: true,
                    },
                )
            });
            if found.file.is_none() {
                tracing::warn!(sound = found.media.as_str(), "a sound's file is missing");
            }
            sounds.push(Sound {
                media: found.media,
                file: found.file,
                player,
                route,
                volume: found.audio.volume_factor(),
            });
        }
        // Sounds no longer wanted stop here.
        drop(old);
        if !sounds.is_empty() {
            tracing::info!(sounds = sounds.len(), "playing the slide's sounds");
        }
        self.sounds = sounds;
        self.note_playing();
    }

    /// Settings → Audio → Audio Output (ADR-0012): videos play their sound
    /// through `device` (`None`: the default output), playing ones at once.
    pub(crate) fn set_audio_output(&mut self, device: Option<String>) {
        tracing::info!(?device, "sound device chosen");
        let proxy = self.proxy.clone();
        self.audio.choose(device, move || {
            let _ = proxy.send_event(UserEvent::AudioDevicesChanged);
        });
        self.move_sound(false);
    }

    /// Moves playing videos' sound to where it should go now (another
    /// device chosen, or the chosen one plugged in or out): each starts
    /// again from where it was, with the new sound sink (a moment's
    /// stutter). With `force`, even if the route looks the same (its
    /// device failed).
    pub(crate) fn move_sound(&mut self, force: bool) {
        let route = self.audio.route();
        let mut failed = Vec::new();
        for index in 0..self.playing.len() {
            let playing = &self.playing[index];
            if !force && playing.route == route {
                continue;
            }
            let (Some(old), Some(path)) = (&playing.player, playing.file.clone()) else {
                continue;
            };
            let settings = crate::video::player::PlaySettings {
                audio_sink: self.audio.sink(),
                ..old.settings_now()
            };
            let id = playing.id;
            // The old one lets go of its device first.
            self.playing[index].player = None;
            let player = self.start_player(id, &path, settings);
            if player.is_none() {
                failed.push(id);
            }
            let playing = &mut self.playing[index];
            playing.player = player;
            playing.route = route;
        }
        // Live sound inputs open again with the new sound sink (ADR-0013).
        for index in 0..self.live_sounds.len() {
            let sound = &self.live_sounds[index];
            if !force && sound.route == route {
                continue;
            }
            let (device, volume) = (sound.device.clone(), sound.volume);
            self.live_sounds[index].player = None;
            let player = self.start_live_sound(&device, volume);
            let sound = &mut self.live_sounds[index];
            sound.player = player;
            sound.route = route;
        }
        // Sounds on slides move too (ADR-0012).
        for index in 0..self.sounds.len() {
            let sound = &self.sounds[index];
            if !force && sound.route == route {
                continue;
            }
            let (Some(old), Some(path)) = (&sound.player, sound.file.clone()) else {
                continue;
            };
            let settings = crate::video::player::PlaySettings {
                audio_sink: self.audio.sink(),
                ..old.settings_now()
            };
            self.sounds[index].player = None;
            let id = self.next_player;
            self.next_player += 1;
            let player = self.start_player(id, &path, settings);
            let sound = &mut self.sounds[index];
            sound.player = player;
            sound.route = route;
        }
        tracing::info!(?route, "the sound moved");
        for id in failed {
            self.show_video_message(id);
        }
    }
}
