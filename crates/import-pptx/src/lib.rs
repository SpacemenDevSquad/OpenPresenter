//! # PowerPoint import
//!
//! Turns a PowerPoint file (`.pptx`, also `.ppt`) into one picture per
//! slide (ADR-0008). The slides aren't converted into editable text: they
//! look exactly as they were drawn.
//!
//! OpenPresenter can't draw PowerPoint slides itself. An app the user has
//! installed does:
//! 1. **Microsoft PowerPoint** if it is installed (macOS and Windows), else
//!    **LibreOffice** (any OS), saves the file as a PDF.
//! 2. Each PDF page is drawn with `hayro` at [`SLIDE_WIDTH`] pixels across.
//!
//! With neither app installed, [`PptxError::NoConverter`] says so; the
//! operator offers links to both.
//!
//! Each conversion works in one temporary folder (the copied file, the PDF,
//! LibreOffice's settings), deleted as soon as the PDF is read, whether it
//! worked, failed or was cancelled. Folders left by an import that never
//! finished are removed by the next one.
//!
//! ## Boundaries
//!
//! - Runs another app and reads files: call it off the UI thread (it can
//!   take a minute for a large file).
//! - Produces plain pixels; storing them as pictures (WebP) is the `media`
//!   crate's job, and making a deck is the operator's.

mod convert;

pub use convert::{Converter, Engine};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Width of the slide pictures, in pixels (Full HD across; the height
/// follows the slide's shape).
pub const SLIDE_WIDTH: u32 = 1920;

/// File extensions the import accepts.
pub const EXTENSIONS: &[&str] = &["pptx", "ppt"];

/// One slide, drawn: straight (not premultiplied) RGBA, opaque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlidePicture {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes, row by row.
    pub rgba: Vec<u8>,
}

/// A PowerPoint file, drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slides {
    /// The deck title: the file name without its extension.
    pub title: String,
    /// Every slide, in order.
    pub slides: Vec<SlidePicture>,
}

/// What can go wrong.
#[derive(Debug, thiserror::Error)]
pub enum PptxError {
    /// Neither PowerPoint nor LibreOffice is installed.
    #[error("PowerPoint files need Microsoft PowerPoint or LibreOffice to be installed")]
    NoConverter,
    /// The app couldn't turn the file into a PDF.
    #[error("{app} couldn't open or convert the file: {reason}")]
    Convert {
        /// "PowerPoint" or "LibreOffice".
        app: &'static str,
        /// Why, as far as is known.
        reason: String,
    },
    /// A file couldn't be read or written.
    #[error("couldn't read or write {path}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The PDF couldn't be read (damaged, or password-protected).
    #[error("the converted slides couldn't be read ({0})")]
    Pdf(String),
    /// The file has no slides.
    #[error("the file has no slides")]
    Empty,
    /// The import was cancelled.
    #[error("cancelled")]
    Cancelled,
}

/// Draws every slide of the PowerPoint file at `path`, with the
/// `preferred` app if it is installed, else the other one
/// ([`Converter::find_preferring`]).
///
/// Setting `cancel` (from another thread) stops the app and the drawing,
/// and returns [`PptxError::Cancelled`].
pub fn import_file(
    path: &Path,
    preferred: Engine,
    cancel: &AtomicBool,
) -> Result<Slides, PptxError> {
    let converter = Converter::find_preferring(preferred).ok_or(PptxError::NoConverter)?;
    tracing::info!(app = converter.name(), file = %path.display(), "converting a PowerPoint file");
    let started = std::time::Instant::now();
    let pdf = converter.to_pdf(path, cancel)?;
    let slides = draw_pdf(pdf, cancel)?;
    tracing::info!(
        slides = slides.len(),
        elapsed_ms = started.elapsed().as_millis() as u64,
        "converted a PowerPoint file"
    );
    Ok(Slides {
        title: title_of(path),
        slides,
    })
}

/// The deck title for `path`: its file name without the extension.
fn title_of(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().trim().to_string())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "PowerPoint".into())
}

/// Draws every page of a PDF at [`SLIDE_WIDTH`] pixels across, on white.
/// Setting `cancel` stops between pages.
pub fn draw_pdf(pdf: Vec<u8>, cancel: &AtomicBool) -> Result<Vec<SlidePicture>, PptxError> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    let pdf =
        Pdf::new(std::sync::Arc::new(pdf)).map_err(|error| PptxError::Pdf(format!("{error:?}")))?;
    let cache = hayro::RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let render = hayro::RenderSettings::default();
    let mut slides = Vec::new();
    for page in pdf.pages().iter() {
        if cancel.load(Ordering::Relaxed) {
            return Err(PptxError::Cancelled);
        }
        let (page_width, _) = page.render_dimensions();
        if page_width <= 0.0 {
            continue;
        }
        let scale = SLIDE_WIDTH as f32 / page_width;
        let pixmap = hayro::render(
            page,
            &cache,
            &interpreter,
            &render,
            &hayro::PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            },
        );
        // On white, every pixel is opaque, so premultiplied and straight
        // are the same.
        slides.push(SlidePicture {
            width: u32::from(pixmap.width()),
            height: u32::from(pixmap.height()),
            rgba: pixmap.data_as_u8_slice().to_vec(),
        });
    }
    if slides.is_empty() {
        return Err(PptxError::Empty);
    }
    Ok(slides)
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
