//! The open playlist for remotes (ADR-0023): its slides, pictures, videos'
//! posters and fonts, offered to Controllers so the web remote draws the
//! live slide itself. Remotes get the playlist as it was opened or saved,
//! never unsaved edits; the pieces are read only when a device asks.

use crate::controller::Controller;
use database::Database;
use model::{ImageId, MediaHasher, MediaId, Presentation};
use network::{LiveSlide, Playlist, PlaylistItem, PlaylistOffer, PlaylistSource};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

/// Sizes of pictures already measured, by piece name. Pictures are named
/// by their bytes, so a size never changes.
static MEASURED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

impl Controller {
    /// Another playlist was opened or started: remotes get it as it is
    /// now once `presentation_changed` runs.
    pub(crate) fn forget_remote_copy(&mut self) {
        self.network.remote_copy = None;
    }

    /// The playlist changed. Remotes are told only if it is another file,
    /// or one never saved; edits to a saved one wait for the next save.
    pub(crate) fn playlist_changed_for_remotes(&mut self) {
        if !needs_new_copy(self.file.as_deref(), self.network.remote_copy.as_ref()) {
            return;
        }
        self.network.remote_copy = self
            .file
            .clone()
            .map(|file| (file, self.presentation.clone()));
        self.offer_playlist_to_remotes();
    }

    /// `presentation` was saved to `file`: remotes get it, unless they
    /// have it already.
    pub(crate) fn playlist_saved_for_remotes(&mut self, file: &Path, presentation: &Presentation) {
        let copy = self.network.remote_copy.as_ref();
        if is_new_save(self.file.as_deref(), copy, file, presentation) {
            self.network.remote_copy = Some((file.to_path_buf(), presentation.clone()));
            self.offer_playlist_to_remotes();
        }
    }

    /// Offers remotes the saved copy, gathered on a thread of its own, or
    /// says the playlist isn't saved.
    pub(crate) fn offer_playlist_to_remotes(&mut self) {
        if !self.network.controls_ready || self.network.server.is_none() {
            return;
        }
        self.network.playlist_generation += 1;
        let Some((file, presentation)) = self.network.remote_copy.clone() else {
            let offer = if self.presentation.slide_count() == 0 {
                PlaylistOffer::Nothing
            } else {
                PlaylistOffer::Unsaved
            };
            return self.offer_to_remotes(offer, None);
        };
        let generation = self.network.playlist_generation;
        let ccli_license = self.ccli_license();
        let gathering = std::thread::Builder::new()
            .name("remote-playlist".into())
            .spawn(move || {
                let playlist = gather(&presentation, &file, ccli_license, open_database());
                crate::controller::with_controller_later(move |controller| {
                    if generation == controller.network.playlist_generation {
                        let id = playlist.as_ref().map(|playlist| playlist.id.clone());
                        let offer = playlist.map_or(PlaylistOffer::Nothing, PlaylistOffer::Saved);
                        controller.offer_to_remotes(offer, id);
                    }
                });
            });
        if let Err(error) = gathering {
            tracing::warn!(%error, "couldn't gather the playlist for remotes");
        }
    }

    fn offer_to_remotes(&mut self, offer: PlaylistOffer, id: Option<String>) {
        let Some(server) = &self.network.server else {
            return;
        };
        self.network.playlist_id = id;
        server.set_playlist(offer);
        self.send_controls();
    }

    /// The live slide as remotes are told it, and ask to move from.
    pub(crate) fn live_for_remotes(&self) -> LiveSlide {
        LiveSlide {
            playlist: self.network.playlist_id.clone(),
            slide: self.live.slide,
        }
    }
}

/// The playlist as it was last opened or saved, and its file.
pub(crate) type RemoteCopy = (PathBuf, Presentation);

/// Whether remotes need a new copy after a change: the open file is
/// another one, or the playlist has never been saved.
fn needs_new_copy(file: Option<&Path>, copy: Option<&RemoteCopy>) -> bool {
    file.is_none_or(|file| copy.is_none_or(|(copy_file, _)| copy_file != file))
}

/// Whether saving `saved` to `saved_file` gives remotes something new: it
/// is the open file, and not the copy they have.
fn is_new_save(
    open_file: Option<&Path>,
    copy: Option<&RemoteCopy>,
    saved_file: &Path,
    saved: &Presentation,
) -> bool {
    open_file == Some(saved_file)
        && copy.is_none_or(|(copy_file, copy)| copy_file != saved_file || copy != saved)
}

/// The library database, for reading pictures off the window's thread.
fn open_database() -> Option<Database> {
    database::library_path()
        .and_then(|path| Database::open(&path))
        .inspect_err(|error| tracing::warn!(%error, "remotes can't be sent pictures"))
        .ok()
}

/// What a piece is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Image(ImageId),
    Poster(MediaId),
    FontFile(PathBuf),
    FontBytes(Arc<[u8]>),
}

/// The playlist's pieces, read from the library when a device asks.
struct LibraryPieces {
    pieces: HashMap<String, Piece>,
    database: Mutex<Option<Database>>,
}

impl PlaylistSource for LibraryPieces {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let database = || self.database.lock().unwrap_or_else(PoisonError::into_inner);
        match self.pieces.get(name)? {
            Piece::Image(id) => postcard::to_allocvec(&database().as_ref()?.image(id).ok()??).ok(),
            Piece::Poster(media) => {
                postcard::to_allocvec(&database().as_ref()?.media_poster(media).ok()??).ok()
            }
            Piece::FontFile(file) => std::fs::read(file).ok(),
            Piece::FontBytes(bytes) => Some(bytes.to_vec()),
        }
    }
}

/// `presentation`, saved as `file`, as remotes are offered it, its pieces
/// read from `database`; `None` when it has no slides.
pub(crate) fn gather(
    presentation: &Presentation,
    file: &Path,
    ccli_license: Option<u32>,
    database: Option<Database>,
) -> Option<Playlist> {
    if presentation.slide_count() == 0 {
        return None;
    }
    let data: Arc<[u8]> = postcard::to_allocvec(presentation).ok()?.into();
    let mut pieces = HashMap::new();
    let mut items = Vec::new();
    let mut add = |name: String, size: u64, piece: Piece| {
        if pieces.insert(name.clone(), piece).is_none() {
            items.push(PlaylistItem { name, size });
        }
    };
    let slides: Vec<&model::Slide> = presentation.slides().collect();
    if let Some(database) = &database {
        for id in model::images_used(slides.iter().copied()) {
            let name = format!("image/{}", id.as_str());
            let size = measured(&name, || database.image(&id).ok().flatten());
            if let Some(size) = size {
                add(name, size, Piece::Image(id));
            }
        }
        for media in model::videos_used(slides.iter().copied()) {
            let name = format!("poster/{}", media.as_str());
            // Posters are made after their video is added: not kept.
            let poster = database.media_poster(&media).ok().flatten();
            if let Some(size) = poster.and_then(|poster| postcard::to_allocvec(&poster).ok()) {
                add(name, size.len() as u64, Piece::Poster(media));
            }
        }
    }
    let mut families = model::font_families_used(slides.iter().copied());
    // Placeholders, and text in a font the remote lacks, use it.
    families.push(slide_render::DEFAULT_FAMILY.to_string());
    let (bundled, carried): (Vec<String>, Vec<String>) = families
        .into_iter()
        .partition(|family| slide_render::is_bundled(family));
    for file in bundled
        .iter()
        .flat_map(|family| slide_render::bundled_files_of(family))
    {
        if let Ok(bytes) = std::fs::read(&file) {
            add(font_name(&bytes), bytes.len() as u64, Piece::FontFile(file));
        }
    }
    // Fonts that came with this computer's system can't be passed on: the
    // remote shows Noto Sans instead, as other computers do.
    for (_, bytes) in slide_render::fonts_to_carry(&carried).files {
        let size = bytes.len() as u64;
        add(font_name(&bytes), size, Piece::FontBytes(bytes.into()));
    }
    let mut hasher = MediaHasher::default();
    hasher.update(&data);
    for item in &items {
        hasher.update(item.name.as_bytes());
    }
    Some(Playlist {
        id: hasher.finish().as_str().to_string(),
        name: file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        fingerprint: model::DATA_FINGERPRINT.to_string(),
        ccli_license,
        data,
        items,
        source: Arc::new(LibraryPieces {
            pieces,
            database: Mutex::new(database),
        }),
    })
}

/// A font's piece name: its bytes' hash.
fn font_name(bytes: &[u8]) -> String {
    format!("font/{}", ImageId::of(bytes).as_str())
}

/// The size of picture `name` as sent, measured from `load` the first time.
fn measured(name: &str, load: impl FnOnce() -> Option<model::StoredImage>) -> Option<u64> {
    let known = MEASURED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(name)
        .copied();
    if known.is_some() {
        return known;
    }
    let size = postcard::to_allocvec(&load()?).ok()?.len() as u64;
    MEASURED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_string(), size);
    Some(size)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/playlist.rs"]
mod tests;
