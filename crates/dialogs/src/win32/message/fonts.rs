//! The message's text: the app's font, the text styles, measuring and
//! drawing.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

use std::path::Path;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteFactory5, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::core::{HSTRING, Interface, Result, w};

/// The text styles, as in the app's dialogs.
pub(super) struct Fonts {
    dwrite: IDWriteFactory,
    /// The title: 16 pixels, semibold.
    pub(super) title: IDWriteTextFormat,
    /// The text under it: 13 pixels.
    pub(super) body: IDWriteTextFormat,
    /// A button's words, centered on one line.
    pub(super) button: IDWriteTextFormat,
    /// The main button's words, semibold.
    pub(super) main_button: IDWriteTextFormat,
}

impl Fonts {
    /// The styles in the font file `font`, or in Segoe UI without one or if
    /// it can't be read.
    pub(super) fn new(font: Option<&Path>) -> Result<Fonts> {
        // SAFETY: creating the factory and text formats has no requirement
        // beyond valid arguments; the strings live through each call.
        unsafe {
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let collection = font.and_then(|path| font_collection(&dwrite, path));
            let family = if collection.is_some() {
                w!("Inter")
            } else {
                w!("Segoe UI")
            };
            let format = |weight: DWRITE_FONT_WEIGHT, size: f32| {
                dwrite.CreateTextFormat(
                    family,
                    collection.as_ref(),
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!(""),
                )
            };
            let title = format(DWRITE_FONT_WEIGHT_SEMI_BOLD, 16.0)?;
            let body = format(DWRITE_FONT_WEIGHT_NORMAL, 13.0)?;
            let button = format(DWRITE_FONT_WEIGHT_NORMAL, 13.0)?;
            let main_button = format(DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.0)?;
            for format in [&button, &main_button] {
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            Ok(Fonts {
                dwrite,
                title,
                body,
                button,
                main_button,
            })
        }
    }

    /// How wide and tall `text` is, wrapped at `max_width`.
    pub(super) fn measure(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        max_width: f32,
    ) -> Result<(f32, f32)> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: the string and format live through the calls; `metrics`
        // is written by `GetMetrics`.
        unsafe {
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, format, max_width, f32::MAX)?;
            layout.GetMetrics(&mut metrics)?;
        }
        Ok((metrics.widthIncludingTrailingWhitespace, metrics.height))
    }
}

/// Draws `text` in `area`, cut off at its edges.
///
/// # Safety
///
/// Call between BeginDraw and EndDraw on `target`.
pub(super) unsafe fn draw_text(
    target: &ID2D1RenderTarget,
    text: &str,
    format: &IDWriteTextFormat,
    area: &D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the caller is drawing; the string, format, area and brush
    // live through the call.
    unsafe {
        target.DrawText(
            &wide,
            format,
            area,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

/// The app's font file as a collection of its own; `None` if it can't be
/// read. Needs Windows 10 version 1709 or newer.
fn font_collection(dwrite: &IDWriteFactory, path: &Path) -> Option<IDWriteFontCollection> {
    // SAFETY: the path string lives through the calls; every object made
    // here is reference counted and released when dropped.
    unsafe {
        let factory: IDWriteFactory5 = dwrite.cast().ok()?;
        let file = factory
            .CreateFontFileReference(&HSTRING::from(path.as_os_str()), None)
            .ok()?;
        let builder = factory.CreateFontSetBuilder().ok()?;
        builder.AddFontFile(&file).ok()?;
        let set = builder.CreateFontSet().ok()?;
        let collection = factory.CreateFontCollectionFromFontSet(&set).ok()?;
        collection.cast().ok()
    }
}
