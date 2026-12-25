//! The open playlist for remotes (ADR-0023): its slides, pictures, videos'
//! posters and fonts, offered to Controllers so the web remote draws the
//! live slide itself. Gathered on a thread of its own once edits settle;
//! the pieces are read only when a device asks for them.

use crate::controller::{Controller, with_controller};
use database::Database;
use model::{ImageId, MediaHasher, MediaId, Presentation};
use network::{LiveSlide, Playlist, PlaylistItem, PlaylistSource};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

/// How long after the playlist changes remotes are offered it: edits come
/// in quick runs.
const PLAYLIST_SETTLE: Duration = Duration::from_millis(1000);

/// Sizes of pictures already measured, by piece name. Pictures are named
/// by their bytes, so a size never changes.
static MEASURED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

impl Controller {
    /// The playlist changed: Controllers are offered it once edits settle.
    pub(crate) fn playlist_changed_for_remotes(&mut self) {
        if !self.network.controls_ready || self.network.server.is_none() {
            return;
        }
        self.network
            .playlist_settling
            .start(slint::TimerMode::SingleShot, PLAYLIST_SETTLE, || {
                with_controller(Controller::gather_playlist_for_remotes);
            });
    }

    /// Gathers the playlist's pieces on a thread of its own.
    fn gather_playlist_for_remotes(&mut self) {
        self.network.playlist_generation += 1;
        let generation = self.network.playlist_generation;
        let presentation = self.presentation.clone();
        let ccli_license = self.ccli_license();
        let gathering = std::thread::Builder::new()
            .name("remote-playlist".into())
            .spawn(move || {
                let playlist = gather(&presentation, ccli_license, open_database());
                let _ = slint::invoke_from_event_loop(move || {
                    with_controller(|controller| {
                        controller.playlist_gathered(generation, playlist)
                    });
                });
            });
        if let Err(error) = gathering {
            tracing::warn!(%error, "couldn't gather the playlist for remotes");
        }
    }

    /// Offers the gathered playlist, unless another was asked for since.
    fn playlist_gathered(&mut self, generation: u64, playlist: Option<Playlist>) {
        if generation != self.network.playlist_generation {
            return;
        }
        let Some(server) = &self.network.server else {
            return;
        };
        self.network.playlist_id = playlist.as_ref().map(|playlist| playlist.id.clone());
        server.set_playlist(playlist);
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

/// `presentation` as remotes are offered it, its pieces read from
/// `database`; `None` when it has no slides.
pub(crate) fn gather(
    presentation: &Presentation,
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
