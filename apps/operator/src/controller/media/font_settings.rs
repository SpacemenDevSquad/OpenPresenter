//! Settings → Fonts (ADR-0002): the folder of fonts that came inside files.

use crate::controller::Controller;
use crate::controller::media::folders::{ask_to_purge, folder_size, format_size, open_folder};
use crate::controller::window::show_error;
use crate::ui;
use database::DesignKind;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};

impl Controller {
    /// Shows how much the fonts folder holds.
    pub fn show_font_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let bytes = database::fonts_folder()
                .map(|folder| folder_size(&folder))
                .unwrap_or(0);
            ui.global::<ui::FontSettings>()
                .set_folder_size(format_size(bytes).into());
        }
    }

    /// Settings → Fonts → Open Fonts Folder.
    pub fn open_font_folder(&mut self) {
        open_folder(database::fonts_folder(), "fonts");
    }

    /// Settings → Fonts → Purge Fonts…: after asking, deletes the fonts no
    /// library deck, prop, theme or screen uses and that the operator
    /// doesn't have open. Reading every deck and font takes a moment, so
    /// it happens off the window thread.
    pub fn purge_fonts(&mut self) {
        if !ask_to_purge(
            "Purge unused fonts?",
            "Fonts that no library deck and not the open playlist use are deleted. Saved \
             playlists that use one show Noto Sans instead.",
        ) {
            return;
        }
        let Ok(folder) = database::fonts_folder() else {
            return;
        };
        let open_families = self.with_slides_in_use(|slides| model::font_families_used(slides));
        let spawned = std::thread::Builder::new()
            .name("purge-fonts".into())
            .spawn(move || {
                let result = families_in_library().map(|mut families| {
                    families.extend(open_families);
                    delete_unused_fonts(&folder, &families)
                });
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.fonts_purged(result);
                    });
                });
            });
        if let Err(error) = spawned {
            show_error("Couldn't purge the fonts", &error.to_string());
        }
    }

    /// A purge finished: the font list forgets the deleted fonts.
    fn fonts_purged(&mut self, result: Result<usize, String>) {
        match result {
            Ok(deleted) => {
                tracing::info!(fonts = deleted, "purged unused fonts");
                if deleted > 0 {
                    slide_render::forget_removed_fonts();
                    if !self.editor.loading_fonts {
                        self.editor.font_families = None;
                    }
                }
            }
            Err(error) => show_error("Couldn't purge the fonts", &error),
        }
        self.show_font_settings();
    }
}

/// Every font family the library's decks, props, themes and screens use.
/// Opens the library on its own, since this runs off the window thread.
fn families_in_library() -> Result<Vec<String>, String> {
    let library = database::library_path()
        .and_then(|path| database::Database::open(&path))
        .map_err(|error| error.to_string())?;
    let decks = library
        .export_library()
        .map_err(|error| error.to_string())?;
    let mut designs = Vec::new();
    for kind in [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen] {
        designs.extend(library.designs(kind).map_err(|error| error.to_string())?);
    }
    let slides = decks
        .decks
        .iter()
        .flat_map(|deck| &deck.slides)
        .chain(designs.iter().map(|(_, design)| &design.slide));
    Ok(model::font_families_used(slides))
}

/// Deletes the font files in `folder` with no family in `used` (ignoring
/// capitals). Files that aren't fonts are left alone. Returns how many
/// were deleted.
fn delete_unused_fonts(folder: &Path, used: &[String]) -> usize {
    let unused: Vec<PathBuf> = slide_render::font_files_in(folder)
        .into_iter()
        .filter(|file| {
            let Ok(bytes) = std::fs::read(file) else {
                return false;
            };
            let families = slide_render::font_file_families(&bytes);
            !families.is_empty()
                && !families
                    .iter()
                    .any(|family| used.iter().any(|name| name.eq_ignore_ascii_case(family)))
        })
        .collect();
    let mut deleted = 0;
    for file in unused {
        match std::fs::remove_file(&file) {
            Ok(()) => deleted += 1,
            Err(error) => {
                tracing::warn!(file = %file.display(), %error, "couldn't delete a font")
            }
        }
    }
    deleted
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/media/font_settings.rs"]
mod tests;
