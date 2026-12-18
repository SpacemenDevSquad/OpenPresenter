//! Videos and sounds.

use crate::Database;
use crate::error::DbError;
use crate::media::pictures::PictureInfo;
use model::{ImageId, ImageKind, MediaId, StoredImage, StoredMedia};
use rusqlite::{OptionalExtension, params};

impl Database {
    /// Records a video in the media folder (ADR-0011), or updates its
    /// record (when it has been converted, ADR-0011).
    pub fn put_media(&self, media: &StoredMedia) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO media (id, kind, width, height, duration_ms, file, source, state, name)
             VALUES (?1, ?8, ?2, ?3, ?4, ?5, ?1, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET width = excluded.width, height = excluded.height,
                 duration_ms = excluded.duration_ms, file = excluded.file, state = excluded.state,
                 name = excluded.name, kind = excluded.kind",
            params![
                media.id.as_str(),
                media.width,
                media.height,
                i64::try_from(media.duration_ms).unwrap_or(i64::MAX),
                media.file,
                media.state.name(),
                media.name,
                media.kind.name()
            ],
        )?;
        Ok(())
    }

    /// A recorded video, if it is there.
    pub fn media(&self, id: &MediaId) -> Result<Option<StoredMedia>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT width, height, duration_ms, file, state, name, kind FROM media WHERE id = ?1",
                [id.as_str()],
                |row| media_row(id.clone(), row),
            )
            .optional()?)
    }

    /// Every video still waiting to be converted (ADR-0011): their
    /// conversion carries on after a restart.
    pub fn media_converting(&self) -> Result<Vec<StoredMedia>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
             WHERE state = 'converting'",
        )?;
        let rows = statement.query_map([], media_row_with_id)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every stored video, or every stored sound, by name (Add Element's
    /// list of what is already in OpenPresenter).
    pub fn all_media(&self, kind: model::MediaKind) -> Result<Vec<StoredMedia>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
             WHERE kind = ?1 ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([kind.name()], media_row_with_id)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every video without a poster yet (ADR-0011): added before posters
    /// were made, or whose poster couldn't be made. Sounds have none.
    pub fn media_without_poster(&self) -> Result<Vec<StoredMedia>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
             WHERE poster IS NULL AND kind = 'video'",
        )?;
        let rows = statement.query_map([], media_row_with_id)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Stores `poster` (a picture from the video, ADR-0011) and makes it
    /// video `id`'s poster. Nothing happens if the video isn't recorded.
    pub fn set_media_poster(&self, id: &MediaId, poster: &StoredImage) -> Result<(), DbError> {
        self.in_transaction(|database| {
            database.put_image(poster)?;
            database.connection.execute(
                "UPDATE media SET poster = ?2 WHERE id = ?1",
                params![id.as_str(), poster.id.as_str()],
            )?;
            Ok(())
        })
    }

    /// Video `id`'s poster without its bytes, if it has one (a tile in Add
    /// Element's list).
    pub fn media_poster_info(&self, id: &MediaId) -> Result<Option<PictureInfo>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT images.id, images.width, images.height FROM media
                 JOIN images ON images.id = media.poster
                 WHERE media.id = ?1",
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
        Ok(row.and_then(|(poster, width, height)| {
            Some(PictureInfo {
                id: ImageId::from_hex(&poster)?,
                width,
                height,
                name: String::new(),
            })
        }))
    }

    /// Video `id`'s poster, if it has one.
    pub fn media_poster(&self, id: &MediaId) -> Result<Option<StoredImage>, DbError> {
        let poster: Option<String> = self
            .connection
            .query_row(
                "SELECT poster FROM media WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        match poster {
            Some(poster) => match ImageId::from_hex(&poster) {
                Some(poster) => self.image(&poster),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }

    /// Forgets every video (Settings → Video → Purge, ADR-0011) and
    /// returns their names and files, for the caller to delete from the
    /// media folder. Videos aren't removed automatically like pictures: a
    /// saved playlist may still need one.
    pub fn clear_media(&self) -> Result<Vec<(MediaId, String)>, DbError> {
        let stored: Vec<(String, String)> = self
            .connection
            .prepare("SELECT id, file FROM media")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        self.connection.execute("DELETE FROM media", [])?;
        Ok(stored
            .into_iter()
            .filter_map(|(id, file)| Some((MediaId::from_hex(&id)?, file)))
            .collect())
    }
}

/// How a picture's kind is written in the database.
pub(crate) fn kind_name(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::WebP => "webp",
        ImageKind::Gif => "gif",
        ImageKind::Svg => "svg",
    }
}

pub(crate) fn kind_of(name: &str) -> Option<ImageKind> {
    match name {
        "webp" => Some(ImageKind::WebP),
        "gif" => Some(ImageKind::Gif),
        "svg" => Some(ImageKind::Svg),
        _ => None,
    }
}

/// A `media` row (width, height, duration, file, state) as a video.
fn media_row(id: MediaId, row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMedia> {
    Ok(StoredMedia {
        id,
        width: row.get(0)?,
        height: row.get(1)?,
        duration_ms: u64::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
        file: row.get(3)?,
        state: model::MediaState::from_name(&row.get::<_, String>(4)?),
        name: row.get(5)?,
        kind: model::MediaKind::from_name(&row.get::<_, String>(6)?),
    })
}

/// A video or sound from a row of `width, height, duration_ms, file,
/// state, name, kind, id`.
pub(crate) fn media_row_with_id(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMedia> {
    let id = MediaId::from_hex(&row.get::<_, String>(7)?).ok_or_else(|| {
        rusqlite::Error::InvalidColumnType(7, "id".into(), rusqlite::types::Type::Text)
    })?;
    media_row(id, row)
}

#[cfg(test)]
#[path = "../../tests/unit/media/files.rs"]
mod tests;
