//! Sounds carried in files (ADR-0012).
//!
//! A sound's file is in the media folder's `sounds` folder (it is
//! converted there like a video, ADR-0012) and stays until purged in
//! Settings → Media. It travels inside `.opp`, `.opd` and `.oplib` files
//! (sounds are small), and comes back out when one is opened.

use crate::controller::Controller;
use crate::controller::media::folders::carried_file;
use model::{MediaKind, MediaState, Slide, StoredMedia};
use presentation_file::PackedSound;
use std::path::PathBuf;

impl Controller {
    /// The sounds `slides` use whose file is in the sounds' folder, each
    /// with that file, to pack into a file being saved.
    pub(crate) fn sound_files<'a>(
        &self,
        slides: impl IntoIterator<Item = &'a Slide>,
    ) -> Vec<(StoredMedia, PathBuf)> {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return Vec::new();
        };
        model::media_used(slides)
            .into_iter()
            .filter_map(|id| {
                let media = database.media(&id).ok().flatten()?;
                if media.kind != MediaKind::Audio {
                    return None;
                }
                let file = folder.join(&media.file);
                if !file.is_file() {
                    tracing::warn!(file = media.file, "a sound to save isn't there");
                    return None;
                }
                Some((media, file))
            })
            .collect()
    }

    /// The sounds `slides` use, read, to pack into a file being saved now.
    pub(crate) fn packed_sounds<'a>(
        &self,
        slides: impl IntoIterator<Item = &'a Slide>,
    ) -> Vec<PackedSound> {
        read_sounds(self.sound_files(slides))
    }

    /// Puts the sounds of an opened file into the sounds' folder and the
    /// database, unless they are there already. One still waiting to be
    /// converted when the file was saved is converted now.
    pub(crate) fn store_sounds(&mut self, sounds: Vec<PackedSound>) {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return;
        };
        let mut waiting = Vec::new();
        for PackedSound { mut media, bytes } in sounds {
            let Some(file) = carried_file(&media) else {
                tracing::warn!(file = media.file, "a carried sound has no file name");
                continue;
            };
            media.file = file;
            let there = database
                .media(&media.id)
                .ok()
                .flatten()
                .is_some_and(|stored| folder.join(stored.file).is_file());
            if there {
                continue;
            }
            let file = folder.join(&media.file);
            let written = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&file, &bytes));
            if let Err(error) = written {
                tracing::warn!(%error, file = media.file, "couldn't store a sound");
                continue;
            }
            if let Err(error) = database.put_media(&media) {
                tracing::warn!(%error, "couldn't record a sound");
                continue;
            }
            if media.state == MediaState::Converting {
                waiting.push(media);
            }
        }
        for media in waiting {
            self.convert_stored(media);
        }
    }
}

/// Reads sound files to pack (`sound_files`); ones that can't be read are
/// left out (logged).
pub(crate) fn read_sounds(files: Vec<(StoredMedia, PathBuf)>) -> Vec<PackedSound> {
    files
        .into_iter()
        .filter_map(|(media, file)| match std::fs::read(&file) {
            Ok(bytes) => Some(PackedSound { media, bytes }),
            Err(error) => {
                tracing::warn!(%error, file = %file.display(), "couldn't read a sound to save");
                None
            }
        })
        .collect()
}
