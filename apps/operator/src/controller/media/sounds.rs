//! Sounds stored like pictures (ADR-0012).
//!
//! A sound's file stays in the media folder (it is converted there like a
//! video, ADR-0012), but it is kept only while something uses it, as
//! pictures are: the open playlist and what the operator has open, or a
//! library deck, prop, theme or screen. Otherwise it is deleted with the
//! pictures nothing uses. It travels inside `.opp`, `.opd` and `.oplib`
//! files (sounds are small), and comes back out when one is opened.

use crate::controller::Controller;
use model::{MediaKind, MediaState, Slide, StoredMedia};
use presentation_file::PackedSound;
use std::path::PathBuf;

impl Controller {
    /// The sounds `slides` use whose file is in the media folder, each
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

    /// Puts the sounds of an opened file into the media folder and the
    /// database, unless they are there already. One still waiting to be
    /// converted when the file was saved is converted now.
    pub(crate) fn store_sounds(&mut self, sounds: Vec<PackedSound>) {
        let (Some(database), Ok(folder)) = (self.database(), database::media_folder()) else {
            return;
        };
        let mut waiting = Vec::new();
        for PackedSound { media, bytes } in sounds {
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

    /// Deletes the sounds nothing uses (ADR-0012): those no library deck,
    /// prop, theme or screen uses, and that the operator doesn't have open,
    /// isn't converting and isn't playing on screen. Run when a playlist is
    /// closed or replaced, library decks or designs are deleted, and on
    /// quit.
    pub(crate) fn clean_up_sounds(&self) {
        let Some(database) = self.database() else {
            return;
        };
        let mut in_use =
            self.with_slides_in_use(|slides| model::media_used(slides.iter().copied()));
        in_use.extend(self.media_converting_now());
        let removed = match database.remove_unused_sounds(&in_use) {
            Ok(removed) => removed,
            Err(error) => {
                tracing::warn!(%error, "couldn't remove unused sounds");
                return;
            }
        };
        if removed.is_empty() {
            return;
        }
        if let Ok(folder) = database::media_folder() {
            for sound in &removed {
                match std::fs::remove_file(folder.join(&sound.file)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        tracing::warn!(%error, file = sound.file, "couldn't delete a sound")
                    }
                }
            }
        }
        tracing::info!(removed = removed.len(), "removed sounds nothing uses");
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
