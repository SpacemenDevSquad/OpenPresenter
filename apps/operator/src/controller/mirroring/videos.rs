//! Videos while mirroring (ADR-0024). Their records and posters travel
//! with the changes, as pictures do, so everyone's editor shows them. The
//! files are large and only the master plays them: when a mirror adds a
//! video, the master pulls the file from it a part at a time, asking for
//! the next only once the last is written, so a long video never sits in
//! memory. Reading and writing happen on threads of their own.

use super::wire::{self, SharedVideo, ToMaster, ToMirror};
use crate::controller::media::folders::carried_file;
use crate::controller::{Controller, with_controller_later};
use model::{MediaId, MediaState, StoredMedia};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

/// How much of a file goes in one message: well inside the network's
/// limit.
const PART: u64 = 8 * 1024 * 1024;

/// A video file coming from a mirror.
pub(crate) struct Receiving {
    connection: u64,
    media: StoredMedia,
    /// How much is written.
    offset: u64,
    /// Where it is written until it is whole.
    part_file: PathBuf,
}

impl Controller {
    /// The records and posters of `ids`, to send.
    pub(super) fn shared_videos(&self, ids: &[MediaId]) -> Vec<SharedVideo> {
        let Some(database) = self.database() else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|id| database.media(id).ok().flatten())
            .filter(|media| media.kind == model::MediaKind::Video)
            .map(|media| SharedVideo {
                poster: database.media_poster(&media.id).ok().flatten(),
                media,
            })
            .collect()
    }

    /// Keeps the records and posters of videos not known here. The file
    /// isn't here yet, so the record says it was kept as added: nothing
    /// tries to convert it.
    pub(super) fn store_shared_videos(&self, videos: &[SharedVideo]) {
        let Some(database) = self.database() else {
            return;
        };
        for video in videos {
            if database.media(&video.media.id).ok().flatten().is_some() {
                continue;
            }
            let mut media = video.media.clone();
            media.state = MediaState::Original;
            let Some(file) = carried_file(&media) else {
                continue;
            };
            media.file = file;
            if let Err(error) = database.put_media(&media) {
                tracing::warn!(%error, "couldn't record a mirrored video");
                continue;
            }
            if let Some(poster) = &video.poster
                && let Err(error) = database.set_media_poster(&media.id, poster)
            {
                tracing::warn!(%error, "couldn't keep a mirrored video's poster");
            }
        }
    }

    /// The master: a mirror's change brought these videos. Those whose file
    /// isn't here are asked for.
    pub(super) fn fetch_videos(&mut self, connection: u64, videos: &[SharedVideo]) {
        let Ok(folder) = database::media_folder() else {
            return;
        };
        for video in videos {
            let id = &video.media.id;
            let here = self
                .database()
                .and_then(|database| database.media(id).ok().flatten())
                .is_some_and(|stored| folder.join(stored.file).is_file());
            if here || self.mirroring.receiving.contains_key(id.as_str()) {
                continue;
            }
            let part_file = folder
                .join(model::MediaKind::Video.folder())
                .join(format!("{}.part", id.as_str()));
            self.mirroring.receiving.insert(
                id.as_str().to_owned(),
                Receiving {
                    connection,
                    media: video.media.clone(),
                    offset: 0,
                    part_file,
                },
            );
            tracing::info!(video = video.media.name, "getting a video from a mirror");
            self.ask_for_video(connection, id.clone(), 0);
        }
    }

    fn ask_for_video(&self, connection: u64, id: MediaId, offset: u64) {
        if let Some(bytes) = wire::encode(&ToMirror::SendVideo { id, offset }) {
            self.send_to_mirror(connection, bytes);
        }
    }

    /// A mirror: the master asked for part of a video's file. It is read on
    /// a thread of its own and sent from here.
    pub(super) fn master_wants_video(&mut self, id: &MediaId, offset: u64) {
        let media = self
            .database()
            .and_then(|database| database.media(id).ok().flatten());
        let (Some(media), Ok(folder)) = (media, database::media_folder()) else {
            return;
        };
        let file = folder.join(&media.file);
        let reading = std::thread::Builder::new()
            .name("mirror-video".into())
            .spawn(move || {
                let (total, bytes) = read_part(&file, offset).unwrap_or_else(|error| {
                    tracing::warn!(%error, "couldn't read a video for the master");
                    (0, Vec::new())
                });
                with_controller_later(move |controller| {
                    let part = ToMaster::VideoPart {
                        media,
                        offset,
                        total,
                        bytes,
                    };
                    if let Some(joined) = &controller.mirroring.joined {
                        joined.send(&part);
                    }
                });
            });
        if let Err(error) = reading {
            tracing::warn!(%error, "couldn't start reading a video");
        }
    }

    /// The master: part of a video arrived. It is written on a thread of
    /// its own, and then the next part asked for.
    pub(super) fn video_part(
        &mut self,
        connection: u64,
        media: StoredMedia,
        offset: u64,
        total: u64,
        bytes: Vec<u8>,
    ) {
        let key = media.id.as_str().to_owned();
        let Some(receiving) =
            self.mirroring.receiving.get_mut(&key).filter(|receiving| {
                receiving.connection == connection && receiving.offset == offset
            })
        else {
            return;
        };
        if total == 0 || (bytes.is_empty() && offset < total) {
            tracing::warn!(video = media.name, "the mirror couldn't send a video");
            self.stop_receiving(&key);
            return;
        }
        // The mirror finished converting it meanwhile: its file is another.
        if media.file != receiving.media.file {
            receiving.media = media;
            receiving.offset = 0;
            let id = receiving.media.id.clone();
            self.ask_for_video(connection, id, 0);
            return;
        }
        let part_file = receiving.part_file.clone();
        let next = offset + bytes.len() as u64;
        let writing = std::thread::Builder::new()
            .name("mirror-video".into())
            .spawn(move || {
                let written = write_part(&part_file, offset, &bytes);
                if let Err(error) = &written {
                    tracing::warn!(%error, "couldn't write a video from a mirror");
                }
                with_controller_later(move |controller| {
                    controller.video_part_written(&key, next, total, written.is_ok());
                });
            });
        if let Err(error) = writing {
            tracing::warn!(%error, "couldn't start writing a video");
        }
    }

    /// A part was written: the next is asked for, or the video is whole.
    fn video_part_written(&mut self, key: &str, offset: u64, total: u64, written: bool) {
        if !written {
            self.stop_receiving(key);
            return;
        }
        let Some(receiving) = self.mirroring.receiving.get_mut(key) else {
            return;
        };
        receiving.offset = offset;
        if offset < total {
            let (connection, id) = (receiving.connection, receiving.media.id.clone());
            self.ask_for_video(connection, id, offset);
            return;
        }
        if let Some(receiving) = self.mirroring.receiving.remove(key) {
            self.video_received(receiving);
        }
    }

    /// A video from a mirror is whole: it goes where its record says, and
    /// is converted if the mirror hadn't yet.
    fn video_received(&mut self, receiving: Receiving) {
        let (Ok(folder), Some(file)) = (database::media_folder(), carried_file(&receiving.media))
        else {
            return;
        };
        let mut media = receiving.media;
        media.file = file;
        let target = folder.join(&media.file);
        let moved = target
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::rename(&receiving.part_file, &target));
        if let Err(error) = moved {
            tracing::warn!(%error, "couldn't keep a video from a mirror");
            return;
        }
        if let Some(database) = self.database()
            && let Err(error) = database.put_media(&media)
        {
            tracing::warn!(%error, "couldn't record a video from a mirror");
            return;
        }
        tracing::info!(video = media.name, "got a video from a mirror");
        if media.state == MediaState::Converting {
            self.convert_stored(media);
        }
    }

    /// Stops getting video `key`, and throws away what came of it.
    fn stop_receiving(&mut self, key: &str) {
        if let Some(receiving) = self.mirroring.receiving.remove(key) {
            let _ = std::fs::remove_file(receiving.part_file);
        }
    }

    /// The master: a mirror left, or every mirror did (`None`): their
    /// videos stop coming.
    pub(super) fn stop_receiving_from(&mut self, connection: Option<u64>) {
        let keys: Vec<String> = self
            .mirroring
            .receiving
            .iter()
            .filter(|(_, receiving)| connection.is_none_or(|left| receiving.connection == left))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.stop_receiving(&key);
        }
    }
}

/// Up to [`PART`] bytes of `file` from `offset`, and its whole length.
pub(crate) fn read_part(file: &std::path::Path, offset: u64) -> std::io::Result<(u64, Vec<u8>)> {
    let mut opened = std::fs::File::open(file)?;
    let total = opened.metadata()?.len();
    opened.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    opened.take(PART).read_to_end(&mut bytes)?;
    Ok((total, bytes))
}

/// Writes `bytes` at `offset` of `file`; at 0 the file starts again.
pub(crate) fn write_part(file: &std::path::Path, offset: u64, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut opened = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(offset == 0)
        .open(file)?;
    opened.seek(SeekFrom::Start(offset))?;
    opened.write_all(bytes)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/videos.rs"]
mod tests;
