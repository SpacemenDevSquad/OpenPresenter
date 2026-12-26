//! Where the library, its media and its settings are kept.

use crate::error::DbError;
use crate::place::location::Place;
use std::path::PathBuf;

/// File name of the database inside the library's folder.
pub const FILE_NAME: &str = "openpresenter.db";

/// The folder beside it, with its pictures, videos, sounds, fonts and
/// Bible translations.
pub(crate) const MEDIA_FOLDER: &str = "media";

/// The folder inside the media folder with the pictures (ADR-0009).
pub(crate) const IMAGES_FOLDER: &str = "images";

/// The folder inside the media folder with fonts that came inside files
/// (ADR-0002).
pub(crate) const FONTS_FOLDER: &str = "fonts";

/// The library database of this user: in the settings folder, or in the
/// folder chosen in Settings → Library (`place/location.rs`).
pub fn library_path() -> Result<PathBuf, DbError> {
    Ok(Place::here()?.folder().join(FILE_NAME))
}

/// The media folder, next to the database: a folder each for pictures,
/// videos, sounds, fonts and Bible translations. A video's or sound's recorded file is relative
/// to it. Both apps read it; the operator writes it.
pub fn media_folder() -> Result<PathBuf, DbError> {
    Ok(Place::here()?.folder().join(MEDIA_FOLDER))
}

/// The pictures' folder (ADR-0009): each picture once, named by its
/// fingerprint, in the media folder. Both apps read it; the operator
/// writes it.
pub fn images_folder() -> Result<PathBuf, DbError> {
    Ok(media_folder()?.join(IMAGES_FOLDER))
}

/// The videos' folder (ADR-0011): each video once, named by its
/// fingerprint, in the media folder.
pub fn videos_folder() -> Result<PathBuf, DbError> {
    Ok(media_folder()?.join(model::MediaKind::Video.folder()))
}

/// The sounds' folder (ADR-0012): each sound once, named by its
/// fingerprint, in the media folder.
pub fn sounds_folder() -> Result<PathBuf, DbError> {
    Ok(media_folder()?.join(model::MediaKind::Audio.folder()))
}

/// The folder beside the media folder with the files OpenPresenter serves
/// on the local network, such as the remote's pages (ADR-0023).
pub(crate) const WEB_FILES_FOLDER: &str = "web-files";

/// The web files' folder (ADR-0023): the pages, scripts and styles the
/// network server hands to browsers, next to the media folder. Only the
/// operator uses it.
pub fn web_files_folder() -> Result<PathBuf, DbError> {
    Ok(Place::here()?.folder().join(WEB_FILES_FOLDER))
}

/// The folder inside the media folder with downloaded Bible translations,
/// one folder each (ADR-0022).
const SCRIPTURE_FOLDER: &str = "scripture";

/// The Bible translations' folder (ADR-0022): a `<id>.bin` file per
/// translation. Only the operator uses it.
pub fn scripture_folder() -> Result<PathBuf, DbError> {
    Ok(media_folder()?.join(SCRIPTURE_FOLDER))
}

/// The fonts' folder (ADR-0002): fonts that came inside playlists, decks
/// and libraries and that this computer didn't have, under their own file
/// names. Both apps read it; the operator writes it.
pub fn fonts_folder() -> Result<PathBuf, DbError> {
    Ok(media_folder()?.join(FONTS_FOLDER))
}

#[cfg(target_os = "macos")]
pub(crate) fn settings_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Application Support/OpenPresenter"))
}

#[cfg(target_os = "windows")]
pub(crate) fn settings_folder() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join("OpenPresenter"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn settings_folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_CONFIG_HOME if set and absolute, else
    // ~/.config.
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("openpresenter"))
}
