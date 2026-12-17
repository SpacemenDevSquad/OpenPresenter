//! The fonts Slint draws the windows with (ADR-0002): the bundled files,
//! given to its font collection. Must run on the UI thread, which the
//! collection belongs to.

use std::path::PathBuf;

/// The font of the windows themselves (`Theme.font` in `theme.slint`), in
/// the shared fonts folder. `None` if the folder wasn't found.
pub(crate) fn window_font_file() -> Option<PathBuf> {
    slide_render::bundled_fonts_dir().map(|folder| folder.join("source-sans-3/SourceSans3.ttf"))
}

/// Gives Slint the windows' font. Without it (a broken install) the text
/// shows in the system's font.
pub(crate) fn register_window_font() {
    let started = std::time::Instant::now();
    let font = window_font_file().map(std::fs::read);
    match font {
        Some(Ok(bytes)) => {
            register(vec![bytes]);
            tracing::debug!(
                elapsed_us = started.elapsed().as_micros() as u64,
                "window font ready"
            );
        }
        Some(Err(error)) => tracing::warn!(%error, "couldn't read the window's font"),
        None => tracing::warn!("the bundled fonts weren't found; using the system's font"),
    }
}

/// Gives Slint these font files, so text can name their families.
pub(crate) fn register(fonts: Vec<Vec<u8>>) {
    use slint::fontique_012::fontique::Blob;
    let mut collection = slint::fontique_012::shared_collection();
    for bytes in fonts {
        collection.register_fonts(Blob::new(std::sync::Arc::new(bytes)), None);
    }
}
