//! Cameras, displays and sound inputs on the live slide.

use crate::app::UserEvent;
use crate::app::content::image::Content;
use crate::app::display_setup::screen_of;
use crate::app::running::Running;
use std::collections::HashMap;

/// What to show for a live picture (ADR-0013).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LivePiece {
    /// Where it comes from; `None` if none is chosen (nothing shows).
    pub(crate) picture: Option<LivePicture>,
    /// How much its colors are multiplied by (ADR-0011).
    pub(crate) brightness: f32,
}

/// Where a live picture comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum LivePicture {
    /// The camera or capture card with this id.
    Camera(String),
    /// The display with this label, with or without the mouse pointer.
    Display { label: String, pointer: bool },
}

/// A camera or display the playlist or a screen uses, kept open all the
/// time (ADR-0013) so it shows the moment its slide goes live. Off screen
/// its pictures are dropped as they come.
pub(crate) struct WarmLive {
    pub(crate) player: crate::live_input::LivePlayer,
    /// The size its pictures are made at: the largest it is shown at.
    pub(crate) size: (u32, u32),
}

/// A live sound input playing while its slide is live (ADR-0013).
pub(crate) struct LiveSound {
    /// Which input: it keeps playing when the next slide has it too.
    pub(crate) device: String,
    pub(crate) volume: f64,
    /// `None` if it couldn't start (logged).
    pub(crate) player: Option<crate::live_input::LivePlayer>,
    /// Where its sound goes (ADR-0012).
    pub(crate) route: crate::audio::output::Route,
}

impl Running {
    /// Every camera and display the playlist (its enabled slides) and the
    /// screens use, each with the largest size it is shown at on the open
    /// outputs (ADR-0013). None without outputs.
    fn wanted_live(&self) -> HashMap<LivePicture, (u32, u32)> {
        let mut wanted: HashMap<LivePicture, (u32, u32)> = HashMap::new();
        let sizes: Vec<(u32, u32)> = self
            .outputs
            .iter()
            .map(|output| output.surface.size())
            .collect();
        if sizes.is_empty() {
            return wanted;
        }
        let mut note = |element: &model::Element, slide_size: model::SlideSize| {
            let model::Element::LiveInput(live) = element else {
                return;
            };
            if live.hidden {
                return;
            }
            let Some(picture) = live_picture(live) else {
                return;
            };
            let scale = sizes
                .iter()
                .map(|&(width, height)| {
                    slide_render::Placement::fit(slide_size, width, height).scale
                })
                .fold(0.0, f32::max);
            // The whole picture, so a cropped one stays sharp (ADR-0006).
            let [_, _, width, height] = live.crop.whole(live.frame);
            let width = ((width as f32 * scale).round() as u32).clamp(2, 3840);
            let height = ((height as f32 * scale).round() as u32).clamp(2, 2160);
            let size = wanted.entry(picture).or_insert((2, 2));
            *size = (size.0.max(width), size.1.max(height));
        };
        for (slide, slide_size) in self.slides.iter().zip(self.slide_sizes.iter()) {
            if !slide.disabled {
                slide
                    .elements
                    .iter()
                    .for_each(|element| note(element, *slide_size));
            }
        }
        // Only the screens an output uses: one turned off, or on a display
        // that isn't there, starts no camera (ADR-0003).
        let in_use = self
            .outputs
            .iter()
            .filter_map(|output| self.look_of.get(&output.label))
            .filter_map(|look| self.looks.get(*look));
        for look in in_use {
            look.slide
                .elements
                .iter()
                .for_each(|element| note(element, look.slide_size));
        }
        wanted
    }

    /// Keeps open every camera and display the playlist and screens use,
    /// and closes the others (ADR-0013). One shown larger than it was
    /// opened for opens again at the new size; a live picture on screen
    /// then gets a texture of that size.
    pub(crate) fn refresh_live_pool(&mut self) {
        let wanted = self.wanted_live();
        let before = self.live_pool.len();
        self.live_pool
            .retain(|picture, _| wanted.contains_key(picture));
        let mut resized = false;
        for (picture, size) in wanted {
            let current = self.live_pool.get(&picture).map(|warm| warm.size);
            if current.is_some_and(|current| current.0 >= size.0 && current.1 >= size.1) {
                continue;
            }
            let size = current.map_or(size, |current| {
                (current.0.max(size.0), current.1.max(size.1))
            });
            // The old one lets go of the camera first.
            let was_open = self.live_pool.remove(&picture).is_some();
            resized |= was_open;
            if let Some(player) = self.start_live(&picture, size) {
                tracing::info!(?picture, ?size, "live input kept open");
                self.live_pool.insert(picture, WarmLive { player, size });
            }
        }
        if self.live_pool.len() != before || resized {
            // What plays starts again, from the new players.
            self.playing.retain(|playing| playing.live.is_none());
            self.playing_for = None;
            for output in &mut self.outputs {
                output.composer = None;
            }
        }
    }

    /// Opens camera or display `picture`, its pictures made at `size`
    /// (ADR-0013), not shown yet (ADR-0013); `None` if the display
    /// isn't connected. Its pictures wake the window thread like videos'.
    fn start_live(
        &self,
        picture: &LivePicture,
        size: (u32, u32),
    ) -> Option<crate::live_input::LivePlayer> {
        let picture = match picture {
            LivePicture::Camera(id) => crate::live_input::Picture::Camera(id.clone()),
            LivePicture::Display { label, pointer } => {
                let Some(display) = self
                    .connected
                    .iter()
                    .find(|display| display.label == *label)
                else {
                    tracing::info!(display = label, "a display to capture isn't connected");
                    return None;
                };
                crate::live_input::Picture::Screen(screen_of(display, *pointer)?)
            }
        };
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        crate::live_input::LivePlayer::start(
            crate::live_input::LiveSettings {
                picture: Some(picture),
                sound: None,
                volume: 1.0,
                audio_sink: None,
                size,
                showing: false,
            },
            move || {
                if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    let _ = frames.send_event(UserEvent::VideoFrame);
                }
            },
            || {},
        )
        .map_err(|error| tracing::error!(%error, "couldn't start the live input"))
        .ok()
    }

    /// Opens the sound input `device`, playing at `volume` (times Audio
    /// Output's volume, ADR-0012) through Audio Output (ADR-0013).
    pub(crate) fn start_live_sound(
        &self,
        device: &str,
        volume: f64,
    ) -> Option<crate::live_input::LivePlayer> {
        let lost = self.proxy.clone();
        crate::live_input::LivePlayer::start(
            crate::live_input::LiveSettings {
                picture: None,
                sound: Some(device.into()),
                volume: volume * self.level(),
                audio_sink: self.audio.sink(),
                size: (2, 2),
                showing: true,
            },
            || {},
            move || {
                let _ = lost.send_event(UserEvent::AudioLost);
            },
        )
        .map_err(|error| tracing::error!(%error, "couldn't start the live sound"))
        .ok()
    }

    /// Plays the live sound inputs of the slide on screen and stops any
    /// others (ADR-0013). One that was playing carries on; its volume
    /// follows the slide.
    pub(crate) fn play_target_live_sounds(&mut self, target: Content) {
        let wanted = match target {
            Content::Slide {
                presentation_version,
                index,
            } if !self.outputs.is_empty() => self
                .live_sounds_of
                .get(&(presentation_version, index))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut old = std::mem::take(&mut self.live_sounds);
        let mut sounds = Vec::with_capacity(wanted.len());
        for found in wanted {
            if sounds
                .iter()
                .any(|sound: &LiveSound| sound.device == found.device)
            {
                continue;
            }
            if let Some(index) = old.iter().position(|sound| sound.device == found.device) {
                let mut kept = old.remove(index);
                if let Some(player) = &kept.player {
                    player.set_volume(found.volume * self.level());
                }
                kept.volume = found.volume;
                sounds.push(kept);
                continue;
            }
            sounds.push(LiveSound {
                player: self.start_live_sound(&found.device, found.volume),
                device: found.device,
                volume: found.volume,
                route: self.audio.route(),
            });
        }
        drop(old);
        self.live_sounds = sounds;
    }
}

/// Window settings that make the output cover `monitor`.
///
/// On Windows and Linux this is winit's borderless fullscreen (on Wayland, a
/// fullscreen-on-output request). On macOS that would be the system's own
/// fullscreen mode, which can show the menu bar on the projector, so the
/// window is instead a borderless window placed and raised by
/// `macos::cover_display`. That is plain text, not a doc link, because the
/// `macos` module only exists in macOS builds and the docs are also built
/// on Linux.
/// Where a live input's picture comes from (ADR-0013): `None` for a sound
/// input, or before a source is chosen.
pub(crate) fn live_picture(live: &model::LiveInputBox) -> Option<LivePicture> {
    let source = live.source.as_ref()?;
    match live.kind {
        model::LiveKind::Video => Some(LivePicture::Camera(source.id.clone())),
        model::LiveKind::Display => Some(LivePicture::Display {
            label: source.id.clone(),
            pointer: live.show_pointer,
        }),
        model::LiveKind::Audio | model::LiveKind::None => None,
    }
}
