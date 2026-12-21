//! Removing pictures, videos and sounds that nothing uses.
//!
//! Sounds go on their own once nothing uses them (ADR-0012). Pictures and
//! videos stay until purged in Settings (ADR-0009, ADR-0011), since a
//! saved playlist may still use one; a purge removes only those no library
//! deck, prop, theme or screen uses, and that the operator doesn't have
//! open.

use crate::Database;
use crate::error::DbError;
use crate::media::files::{kind_of, media_row_with_id};
use crate::paths::IMAGES_FOLDER;
use model::{ImageId, MediaId, StoredMedia};

/// The library's uses of a file, as the `*_images` tables record them.
const USED_IN_LIBRARY: &str = "SELECT image_id FROM deck_images
     UNION SELECT image_id FROM prop_images
     UNION SELECT image_id FROM theme_images
     UNION SELECT image_id FROM screen_images";

impl Database {
    /// Settings → Images → Purge (ADR-0009): deletes every picture that no
    /// library deck, prop, theme or screen uses, that isn't a kept
    /// video's poster, and that isn't in `in_use` (what the operator has
    /// open: the playlist, undo history, the clipboard). Files in the
    /// pictures' folder that no record names go too. Returns the pictures
    /// deleted.
    pub fn purge_pictures(&self, in_use: &[ImageId]) -> Result<Vec<ImageId>, DbError> {
        let unused: Vec<(String, String)> = self
            .connection
            .prepare(&format!(
                "SELECT id, kind FROM images
                 WHERE id NOT IN ({USED_IN_LIBRARY})
                   AND id NOT IN (SELECT poster FROM media WHERE poster IS NOT NULL)"
            ))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut purged = Vec::new();
        for (id, kind) in unused {
            let (Some(image), Some(kind)) = (ImageId::from_hex(&id), kind_of(&kind)) else {
                continue;
            };
            if in_use.contains(&image) {
                continue;
            }
            remove_file(&self.image_file(&image, kind))?;
            self.connection
                .execute("DELETE FROM images WHERE id = ?1", [&id])?;
            purged.push(image);
        }
        self.remove_unrecorded_pictures()?;
        Ok(purged)
    }

    /// Deletes the files in the pictures' folder that no record names:
    /// half-written ones, and any put there by hand.
    fn remove_unrecorded_pictures(&self) -> Result<(), DbError> {
        let Ok(entries) = std::fs::read_dir(self.media_folder.join(IMAGES_FOLDER)) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let recorded = match name.split_once('.') {
                Some((id, kind)) => match (ImageId::from_hex(id), kind_of(kind)) {
                    (Some(id), Some(kind)) => self
                        .image_info(&id)?
                        .is_some_and(|(recorded, _, _)| recorded == kind),
                    _ => false,
                },
                None => false,
            };
            if !recorded && path.is_file() {
                remove_file(&path)?;
            }
        }
        Ok(())
    }

    /// Settings → Video → Purge (ADR-0011): forgets every video that no
    /// library deck, prop, theme or screen uses and that isn't in `in_use`
    /// (what the operator has open), and returns their records, for the
    /// caller to delete their files. Sounds aren't touched.
    pub fn purge_videos(&self, in_use: &[MediaId]) -> Result<Vec<StoredMedia>, DbError> {
        self.forget_unused_media("video", in_use)
    }

    /// Forgets every sound (ADR-0012) that no library deck, prop, theme or
    /// screen uses and that isn't in `in_use` (what the operator has open),
    /// and returns their records, for the caller to delete their files.
    /// Sounds are cleaned up as soon as nothing uses them, since files
    /// carry them.
    pub fn remove_unused_sounds(&self, in_use: &[MediaId]) -> Result<Vec<StoredMedia>, DbError> {
        self.forget_unused_media("audio", in_use)
    }

    fn forget_unused_media(
        &self,
        kind: &str,
        in_use: &[MediaId],
    ) -> Result<Vec<StoredMedia>, DbError> {
        let unused: Vec<StoredMedia> = self
            .connection
            .prepare(&format!(
                "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
                 WHERE kind = ?1 AND id NOT IN ({USED_IN_LIBRARY})"
            ))?
            .query_map([kind], media_row_with_id)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|media| !in_use.contains(&media.id))
            .collect();
        for media in &unused {
            self.connection
                .execute("DELETE FROM media WHERE id = ?1", [media.id.as_str()])?;
        }
        Ok(unused)
    }
}

/// Deletes `path`; one already gone is fine.
fn remove_file(path: &std::path::Path) -> Result<(), DbError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(DbError::File {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/media/purging.rs"]
mod tests;
