//! Pictures, stored once each.

use crate::Database;
use crate::designs::{DesignId, DesignKind};
use crate::error::DbError;
use crate::library::decks::DeckId;
use crate::media::files::{kind_name, kind_of};
use crate::paths::IMAGES_FOLDER;
use model::{ImageId, ImageKind, Slide, StoredImage};
use rusqlite::{OptionalExtension, params};
use std::path::{Path, PathBuf};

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

    /// Stores a picture (ADR-0009): its file in the pictures' folder,
    /// and its record. A picture already stored (same name) is left as it
    /// is, unless its file has gone missing.
    pub fn put_image(&self, image: &StoredImage) -> Result<(), DbError> {
        let file = self.image_file(&image.id, image.kind);
        if !file.is_file() {
            write_whole(&file, &image.bytes)?;
        }
        self.connection.execute(
            "INSERT OR IGNORE INTO images (id, kind, width, height) VALUES (?1, ?2, ?3, ?4)",
            params![
                image.id.as_str(),
                kind_name(image.kind),
                image.width,
                image.height
            ],
        )?;
        Ok(())
    }

    /// Where picture `id` of `kind` is kept: `<fingerprint>.webp` (or
    /// `.gif`, `.svg`) in the pictures' folder.
    pub(crate) fn image_file(&self, id: &ImageId, kind: ImageKind) -> PathBuf {
        self.media_folder
            .join(IMAGES_FOLDER)
            .join(format!("{}.{}", id.as_str(), kind_name(kind)))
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

    /// A stored picture, if it is there. A record whose file has gone
    /// (deleted by hand) counts as missing.
    pub fn image(&self, id: &ImageId) -> Result<Option<StoredImage>, DbError> {
        let Some((kind, width, height)) = self.image_info(id)? else {
            return Ok(None);
        };
        let file = self.image_file(id, kind);
        match std::fs::read(&file) {
            Ok(bytes) => Ok(Some(StoredImage {
                id: id.clone(),
                kind,
                width,
                height,
                bytes,
            })),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(DbError::File { path: file, source }),
        }
    }

    /// How many pictures are stored.
    pub fn image_count(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))?)
    }
}

/// Writes `bytes` to `file` under a temporary name first, so a crash
/// never leaves half a picture under its real name.
fn write_whole(file: &Path, bytes: &[u8]) -> Result<(), DbError> {
    let error = |source| DbError::File {
        path: file.to_path_buf(),
        source,
    };
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(error)?;
    }
    let mut partial = file.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    std::fs::write(&partial, bytes).map_err(error)?;
    std::fs::rename(&partial, file).map_err(error)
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
