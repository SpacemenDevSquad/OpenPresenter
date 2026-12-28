//! The pictures, sounds and fonts sent along with the playlist (ADR-0024),
//! as `.opp` files carry them, and videos' records and posters: each once,
//! to those who don't have it yet. Video files go only to the master
//! (`videos`).

use super::wire::Media;
use crate::controller::Controller;
use model::{MediaKind, Slide};

impl Controller {
    /// What the playlist uses that the others haven't been sent; it counts
    /// as sent from now on.
    pub(super) fn media_to_share(&mut self) -> Media {
        self.gather_media(true)
    }

    /// Everything the playlist uses, for a mirror that just signed in.
    pub(super) fn all_media(&mut self) -> Media {
        self.gather_media(false)
    }

    fn gather_media(&mut self, only_new: bool) -> Media {
        let slides: Vec<&Slide> = self.presentation.slides().collect();
        let known = &self.mirroring.known_media;
        let new = |name: &str| !only_new || !known.contains(name);
        let image_ids: Vec<_> = model::images_used(slides.iter().copied())
            .into_iter()
            .filter(|id| new(id.as_str()))
            .collect();
        let media_ids: Vec<_> = model::media_used(slides.iter().copied())
            .into_iter()
            .filter(|id| new(id.as_str()))
            .collect();
        let families: Vec<String> = model::font_families_used(slides.iter().copied())
            .into_iter()
            .filter(|family| new(family))
            .collect();
        if image_ids.is_empty() && media_ids.is_empty() && families.is_empty() {
            return Media::default();
        }
        let mut media = Media::default();
        if let Some(database) = self.database() {
            media.images = image_ids
                .iter()
                .filter_map(|id| database.image(id).ok().flatten())
                .collect();
            let sounds = media_ids
                .iter()
                .filter_map(|id| database.media(id).ok().flatten())
                .filter(|stored| stored.kind == MediaKind::Audio);
            let folder = database::media_folder().ok();
            media.videos = self.shared_videos(&media_ids);
            media.sounds = crate::controller::media::sounds::read_sounds(
                sounds
                    .filter_map(|stored| {
                        let file = folder.as_ref()?.join(&stored.file);
                        Some((stored, file))
                    })
                    .collect(),
            );
        }
        if !families.is_empty() {
            media.fonts = self.fonts_of(&families);
        }
        let known = &mut self.mirroring.known_media;
        known.extend(image_ids.iter().map(|id| id.as_str().to_owned()));
        known.extend(media_ids.iter().map(|id| id.as_str().to_owned()));
        known.extend(families);
        media
    }

    /// Keeps what came with someone else's change.
    pub(super) fn keep_media(&mut self, media: Media) {
        if media.is_empty() {
            return;
        }
        let known = &mut self.mirroring.known_media;
        known.extend(
            media
                .images
                .iter()
                .map(|image| image.id.as_str().to_owned()),
        );
        known.extend(
            media
                .sounds
                .iter()
                .map(|sound| sound.media.id.as_str().to_owned()),
        );
        known.extend(
            media
                .videos
                .iter()
                .map(|video| video.media.id.as_str().to_owned()),
        );
        self.store_images(&media.images);
        self.store_shared_videos(&media.videos);
        self.store_sounds(media.sounds);
        self.store_fonts(&media.fonts);
    }
}
