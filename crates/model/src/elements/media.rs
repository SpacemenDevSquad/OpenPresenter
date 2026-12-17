//! The pictures, videos and sounds elements use.

use crate::elements::element::Element;
use crate::elements::video::Playback;
use crate::slides::slide::Slide;
use crate::stored_media::{ImageId, MediaId};

impl Element {
    /// The picture this element shows, if it is one.
    pub fn image(&self) -> Option<&ImageId> {
        match self {
            Self::Image(image) => Some(&image.image),
            Self::Text(_)
            | Self::Rectangle(_)
            | Self::Ellipse(_)
            | Self::Shape(_)
            | Self::Line(_)
            | Self::Video(_)
            | Self::Audio(_)
            | Self::LiveInput(_) => None,
        }
    }

    /// The video this element plays, if it is one.
    pub fn video(&self) -> Option<&MediaId> {
        match self {
            Self::Video(video) => Some(&video.media),
            _ => None,
        }
    }

    /// How this video or sound plays (the Playback window's settings), if
    /// it is one (ADR-0011, ADR-0012).
    pub fn playback(&self) -> Option<Playback> {
        let (start_ms, end_ms, skips, looping, volume) = match self {
            Self::Video(video) => (
                video.start_ms,
                video.end_ms,
                &video.skips,
                video.looping,
                video.volume,
            ),
            Self::Audio(audio) => (
                audio.start_ms,
                audio.end_ms,
                &audio.skips,
                audio.looping,
                audio.volume,
            ),
            _ => return None,
        };
        Some(Playback {
            start_ms,
            end_ms,
            skips: skips.clone(),
            looping,
            volume,
        })
    }

    /// Changes how this video or sound plays; nothing for other elements.
    pub fn set_playback(&mut self, playback: Playback) {
        let Playback {
            start_ms,
            end_ms,
            skips,
            looping,
            volume,
        } = playback;
        match self {
            Self::Video(video) => {
                (
                    video.start_ms,
                    video.end_ms,
                    video.skips,
                    video.looping,
                    video.volume,
                ) = (start_ms, end_ms, skips, looping, volume);
            }
            Self::Audio(audio) => {
                (
                    audio.start_ms,
                    audio.end_ms,
                    audio.skips,
                    audio.looping,
                    audio.volume,
                ) = (start_ms, end_ms, skips, looping, volume);
            }
            _ => {}
        }
    }

    /// The video or sound this element plays, if any (ADR-0012).
    pub fn media(&self) -> Option<&MediaId> {
        match self {
            Self::Video(video) => Some(&video.media),
            Self::Audio(audio) => Some(&audio.media),
            _ => None,
        }
    }
}

/// Every picture used on `slides` (each once, in order of first use).
pub fn images_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<ImageId> {
    let mut images: Vec<ImageId> = Vec::new();
    for slide in slides {
        for image in slide.elements.iter().filter_map(Element::image) {
            if !images.contains(image) {
                images.push(image.clone());
            }
        }
    }
    images
}

/// Every video used on `slides` (each once, in order of first use).
pub fn media_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<MediaId> {
    let mut media: Vec<MediaId> = Vec::new();
    for slide in slides {
        for used in slide.elements.iter().filter_map(Element::media) {
            if !media.contains(used) {
                media.push(used.clone());
            }
        }
    }
    media
}

/// Every video used on `slides`, without sounds (each once, in order of
/// first use): what a bundle carries (ADR-0004, ADR-0012).
pub fn videos_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<MediaId> {
    let mut videos: Vec<MediaId> = Vec::new();
    for slide in slides {
        for video in slide.elements.iter().filter_map(Element::video) {
            if !videos.contains(video) {
                videos.push(video.clone());
            }
        }
    }
    videos
}
