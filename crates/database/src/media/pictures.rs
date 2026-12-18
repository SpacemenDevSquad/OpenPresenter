//! Pictures, stored once each.

use crate::Database;
use crate::designs::{DesignId, DesignKind};
use crate::error::DbError;
use crate::library::decks::DeckId;
use crate::media::files::{kind_name, kind_of, media_row_with_id};
use model::{ImageId, ImageKind, MediaId, Slide, StoredImage, StoredMedia};
use rusqlite::{OptionalExtension, params};

/// A stored picture, without its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureInfo {
    /// Its name in slides ([`ImageId::of`] its bytes).
    pub id: ImageId,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The file it came from, such as `sunset.jpg`; empty if it came
    /// inside a playlist, deck or bundle.
    pub name: String,
}

impl Database {
    /// Records which pictures design `id` uses, so they are kept.
    pub(crate) fn set_design_images(
        &self,
        kind: DesignKind,
        id: DesignId,
        slide: &Slide,
    ) -> Result<(), DbError> {
        let table = kind.images_table();
        self.connection
            .execute(&format!("DELETE FROM {table} WHERE design_id = ?1"), [id])?;
        for file in files_used(std::slice::from_ref(slide)) {
            self.connection.execute(
                &format!("INSERT OR IGNORE INTO {table} (design_id, image_id) VALUES (?1, ?2)"),
                params![id, file],
            )?;
        }
        Ok(())
    }

    /// Records which pictures deck `id` uses (ADR-0009), so pictures no
    /// deck uses can be removed.
    pub(crate) fn set_deck_images(&self, id: DeckId, slides: &[Slide]) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM deck_images WHERE deck_id = ?1", [id])?;
        for file in files_used(slides) {
            self.connection.execute(
                "INSERT OR IGNORE INTO deck_images (deck_id, image_id) VALUES (?1, ?2)",
                params![id, file],
            )?;
        }
        Ok(())
    }

    /// Stores a picture (ADR-0009). A picture already stored (same name)
    /// is left as it is.
    pub fn put_image(&self, image: &StoredImage) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO images (id, kind, width, height, data) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                image.id.as_str(),
                kind_name(image.kind),
                image.width,
                image.height,
                image.bytes
            ],
        )?;
        Ok(())
    }

    /// Gives a stored picture the name of the file it came from, such as
    /// `sunset.jpg`. Only database-wide: files carry pictures without
    /// names. A picture already named keeps its first name.
    pub fn name_image(&self, id: &ImageId, name: &str) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE images SET name = ?2 WHERE id = ?1 AND name = ''",
            params![id.as_str(), name],
        )?;
        Ok(())
    }

    /// A stored picture's kind and size, without its bytes (the output
    /// engine asks which pictures move, ADR-0009).
    pub fn image_info(&self, id: &ImageId) -> Result<Option<(ImageKind, u32, u32)>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT kind, width, height FROM images WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, u32>(2)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.and_then(|(kind, width, height)| Some((kind_of(&kind)?, width, height))))
    }

    /// Every stored picture but videos' posters, newest first (Add
    /// Element's list of what is already in OpenPresenter).
    pub fn pictures(&self) -> Result<Vec<PictureInfo>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT id, width, height, name FROM images
             WHERE id NOT IN (SELECT poster FROM media WHERE poster IS NOT NULL)
             ORDER BY rowid DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let mut pictures = Vec::new();
        for row in rows {
            let (id, width, height, name) = row?;
            if let Some(id) = ImageId::from_hex(&id) {
                pictures.push(PictureInfo {
                    id,
                    width,
                    height,
                    name,
                });
            }
        }
        Ok(pictures)
    }

    /// A stored picture, if it is there.
    pub fn image(&self, id: &ImageId) -> Result<Option<StoredImage>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT kind, width, height, data FROM images WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, u32>(2)?,
                        row.get::<_, Vec<u8>>(3)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.and_then(|(kind, width, height, bytes)| {
            Some(StoredImage {
                id: id.clone(),
                kind: kind_of(&kind)?,
                width,
                height,
                bytes,
            })
        }))
    }

    /// Removes every stored picture that no library deck, prop, theme or
    /// screen uses, that isn't a video's poster, and that
    /// isn't in `in_use` (what the operator has open: the playlist, undo
    /// history, the clipboard). Returns how many were removed. This is how
    /// a playlist's pictures leave the database once it is closed, unless
    /// its decks were added to the library (ADR-0009).
    pub fn remove_unused_images(&self, in_use: &[ImageId]) -> Result<usize, DbError> {
        let stored: Vec<String> = self
            .connection
            .prepare(
                "SELECT id FROM images
                 WHERE id NOT IN (SELECT image_id FROM deck_images)
                   AND id NOT IN (SELECT image_id FROM prop_images)
                   AND id NOT IN (SELECT image_id FROM theme_images)
                   AND id NOT IN (SELECT image_id FROM screen_images)
                   AND id NOT IN (SELECT poster FROM media WHERE poster IS NOT NULL)",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut removed = 0;
        for id in stored {
            if !in_use.iter().any(|used| used.as_str() == id) {
                removed += self
                    .connection
                    .execute("DELETE FROM images WHERE id = ?1", [&id])?;
            }
        }
        Ok(removed)
    }

    /// Forgets every sound (ADR-0012) that no library deck, prop, theme or
    /// screen uses and that isn't in `in_use` (what the operator has open),
    /// and returns their records, for the caller to delete their files.
    /// Sounds are cleaned up like pictures, since files carry them;
    /// videos aren't (a saved playlist only refers to them, ADR-0011).
    pub fn remove_unused_sounds(&self, in_use: &[MediaId]) -> Result<Vec<StoredMedia>, DbError> {
        let unused: Vec<StoredMedia> = self
            .connection
            .prepare(
                "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
                 WHERE kind = 'audio'
                   AND id NOT IN (SELECT image_id FROM deck_images)
                   AND id NOT IN (SELECT image_id FROM prop_images)
                   AND id NOT IN (SELECT image_id FROM theme_images)
                   AND id NOT IN (SELECT image_id FROM screen_images)",
            )?
            .query_map([], media_row_with_id)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|sound| !in_use.contains(&sound.id))
            .collect();
        for sound in &unused {
            self.connection
                .execute("DELETE FROM media WHERE id = ?1", [sound.id.as_str()])?;
        }
        Ok(unused)
    }

    /// How many pictures are stored.
    pub fn image_count(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))?)
    }
}

/// The names of every picture and video `slides` use, as the `*_images`
/// tables record them.
fn files_used(slides: &[Slide]) -> Vec<String> {
    let pictures = model::images_used(slides)
        .into_iter()
        .map(|id| id.as_str().to_string());
    let videos = model::media_used(slides)
        .into_iter()
        .map(|id| id.as_str().to_string());
    pictures.chain(videos).collect()
}

#[cfg(test)]
#[path = "../../tests/unit/media/pictures.rs"]
mod tests;
