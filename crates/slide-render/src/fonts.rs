//! The fonts that come with the app (ADR-0002): files in one fonts folder
//! that the operator and the output engine share (ADR-0002). See
//! `fonts/README.md` for where they come from and how the Noto files were
//! trimmed.

use std::path::{Path, PathBuf};

/// The font used when none is chosen, and in place of a missing one.
pub const DEFAULT_FAMILY: &str = "Noto Sans";

/// Every bundled family, in the order the editor lists them.
pub const BUNDLED_FAMILIES: &[&str] = &[
    "Noto Sans",
    "Noto Serif",
    "Montserrat",
    "Open Sans",
    "Source Sans 3",
    "Inter",
    "Raleway",
    "Oswald",
    "Bebas Neue",
    "Playfair Display",
    "Lora",
    "Bitter",
];

/// Every bundled font file, relative to the fonts folder (see
/// [`bundled_fonts_dir`]). Most are variable fonts that hold all weights.
const BUNDLED_FONT_FILES: &[&str] = &[
    "noto-sans/NotoSans.ttf",
    "noto-sans/NotoSans-Italic.ttf",
    "noto-serif/NotoSerif.ttf",
    "noto-serif/NotoSerif-Italic.ttf",
    "montserrat/Montserrat.ttf",
    "montserrat/Montserrat-Italic.ttf",
    "open-sans/OpenSans.ttf",
    "open-sans/OpenSans-Italic.ttf",
    "source-sans-3/SourceSans3.ttf",
    "source-sans-3/SourceSans3-Italic.ttf",
    "inter/Inter.ttf",
    "raleway/Raleway.ttf",
    "raleway/Raleway-Italic.ttf",
    "oswald/Oswald.ttf",
    "bebas-neue/BebasNeue-Regular.ttf",
    "playfair-display/PlayfairDisplay.ttf",
    "playfair-display/PlayfairDisplay-Italic.ttf",
    "lora/Lora.ttf",
    "lora/Lora-Italic.ttf",
    "bitter/Bitter.ttf",
    "bitter/Bitter-Italic.ttf",
];

/// The folder holding the bundled fonts, shared by the operator and the
/// output engine (ADR-0002), or `None` if it can't be found. Looked for, in
/// order:
///
/// - `fonts` next to the program (Windows, and a portable copy);
/// - `../Resources/fonts` (inside a macOS app bundle, from
///   `Contents/MacOS`);
/// - `../share/openpresenter/fonts` (a Linux install in `/usr/bin` or
///   `/usr/local/bin`);
/// - this crate's own `fonts` folder (while developing, `cargo run` and
///   tests).
pub fn bundled_fonts_dir() -> Option<PathBuf> {
    let beside_program = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(Path::to_path_buf));
    let mut candidates = Vec::new();
    if let Some(folder) = &beside_program {
        candidates.push(folder.join("fonts"));
        candidates.push(folder.join("../Resources/fonts"));
        candidates.push(folder.join("../share/openpresenter/fonts"));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts"));
    candidates
        .into_iter()
        .find(|folder| folder.join(BUNDLED_FONT_FILES[0]).is_file())
}

/// The bundled font files, from the shared fonts folder (empty if it
/// isn't found). The operator gives them to its own UI toolkit, so the
/// font picker shows each family in itself (ADR-0002).
pub fn bundled_font_files() -> Vec<PathBuf> {
    bundled_fonts_dir()
        .map(|folder| {
            BUNDLED_FONT_FILES
                .iter()
                .map(|file| folder.join(file))
                .collect()
        })
        .unwrap_or_default()
}

/// Adds the bundled fonts to `database`. They are mapped from their files,
/// not copied, so this is quick and both programs share one copy on disk
/// (and in the system's file cache). Returns false if the fonts folder
/// wasn't found.
pub(crate) fn load_bundled(database: &mut cosmic_text::fontdb::Database) -> bool {
    let Some(folder) = bundled_fonts_dir() else {
        tracing::warn!("the bundled fonts weren't found; using the computer's fonts");
        return false;
    };
    for file in BUNDLED_FONT_FILES {
        let path = folder.join(file);
        if let Err(error) = database.load_font_file(&path) {
            tracing::warn!(file = %path.display(), %error, "couldn't load a bundled font");
        }
    }
    true
}

/// True if `family` is one of the bundled families (ignoring capitals).
pub fn is_bundled(family: &str) -> bool {
    BUNDLED_FAMILIES
        .iter()
        .any(|bundled| bundled.eq_ignore_ascii_case(family))
}
