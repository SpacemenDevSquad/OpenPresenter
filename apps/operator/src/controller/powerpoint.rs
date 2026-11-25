//! PowerPoint import (ADR-0030): each slide becomes a picture, and the
//! file becomes a library deck of full-slide pictures. PowerPoint or
//! LibreOffice draws the slides (`import-pptx`), off the UI thread.

use super::{Controller, show_error};
use model::{Element, ImageBox, LibraryDeck, Slide, SlideSize, StoredImage};
use std::path::PathBuf;

/// Where to get the apps that can draw PowerPoint slides.
const POWERPOINT_URL: &str = "https://www.microsoft.com/microsoft-365/powerpoint";
const LIBREOFFICE_URL: &str = "https://www.libreoffice.org/download/download-libreoffice/";

impl Controller {
    /// File → Import to Library → PowerPoint….
    pub fn file_import_powerpoint(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Import PowerPoint files to the library")
            .add_filter("PowerPoint", import_pptx::EXTENSIONS)
            .pick_files()
        else {
            return;
        };
        self.import_powerpoint_files(paths);
    }

    /// Converts PowerPoint files on another thread (PowerPoint or
    /// LibreOffice may open for a moment), then asks for a category and
    /// adds them to the library.
    pub(super) fn import_powerpoint_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let defaults = self.deck_defaults();
        let engine = defaults.powerpoint_engine;
        if import_pptx::Converter::find_preferring(engine).is_none() {
            offer_converters();
            return;
        }
        let fade = defaults.fade_ms;
        let ui = self.ui.clone();
        let spawned = std::thread::Builder::new()
            .name("powerpoint-import".into())
            .spawn(move || {
                let mut decks = Vec::new();
                let mut images = Vec::new();
                let mut problems = Vec::new();
                for path in paths {
                    match powerpoint_deck(&path, engine, fade) {
                        Ok((deck, deck_images)) => {
                            decks.push(deck);
                            images.extend(deck_images);
                        }
                        Err(error) => {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            problems.push(format!("{name}: {error}"));
                        }
                    }
                }
                let _ = ui.upgrade_in_event_loop(move |_| {
                    crate::with_controller(|controller| {
                        controller.powerpoint_read(decks, images, problems);
                    });
                });
            });
        if let Err(error) = spawned {
            show_error("Couldn't import the PowerPoint files", &error.to_string());
        }
    }

    /// The files were converted: stores their pictures, then asks for a
    /// category and adds the decks.
    fn powerpoint_read(
        &mut self,
        decks: Vec<LibraryDeck>,
        images: Vec<StoredImage>,
        problems: Vec<String>,
    ) {
        if !problems.is_empty() {
            show_error(
                "Some PowerPoint files weren't imported",
                &problems.join("\n"),
            );
        }
        self.store_images(&images);
        self.ask_category_and_add(decks);
    }
}

/// A PowerPoint file as a deck: each slide one full-slide picture, the
/// deck shaped like the slides. Returns the deck and its pictures.
fn powerpoint_deck(
    path: &std::path::Path,
    engine: import_pptx::Engine,
    fade_ms: u32,
) -> Result<(LibraryDeck, Vec<StoredImage>), String> {
    let drawn = import_pptx::import_file(path, engine).map_err(|error| error.to_string())?;
    let first = &drawn.slides[0];
    let size = deck_size(first.width, first.height);
    let mut slides = Vec::new();
    let mut images = Vec::new();
    for picture in drawn.slides {
        let stored = media::import_rgba(picture.width, picture.height, picture.rgba)
            .map_err(|error| error.to_string())?;
        let mut slide = Slide::default();
        slide
            .elements
            .push(Element::Image(ImageBox::filling(size, stored.id.clone())));
        slides.push(slide);
        images.push(stored);
    }
    Ok((
        LibraryDeck {
            title: drawn.title,
            category: None,
            slide_size: size,
            slides,
            fade_ms: Some(fade_ms),
            info: model::DeckInfo::default(),
        },
        images,
    ))
}

/// The slide size whose shape is closest to a `width` x `height` slide
/// picture (16:9, 16:10 or 4:3).
fn deck_size(width: u32, height: u32) -> SlideSize {
    let shape = f64::from(width) / f64::from(height.max(1));
    SlideSize::PRESETS
        .iter()
        .map(|(_, size)| *size)
        .min_by(|a, b| {
            let distance =
                |size: &SlideSize| (f64::from(size.width) / f64::from(size.height) - shape).abs();
            distance(a).total_cmp(&distance(b))
        })
        .unwrap_or_default()
}

/// Neither PowerPoint nor LibreOffice is installed: says so, with buttons
/// to get either.
fn offer_converters() {
    let get_powerpoint = "Get PowerPoint".to_string();
    let get_libreoffice = "Get LibreOffice".to_string();
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("PowerPoint or LibreOffice is needed")
        .set_description(
            "OpenPresenter turns each PowerPoint slide into a picture using Microsoft PowerPoint \
             or the free LibreOffice. Please install one of them, then import again.",
        )
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            get_powerpoint.clone(),
            get_libreoffice.clone(),
            "Cancel".into(),
        ))
        .show();
    let url = match answer {
        rfd::MessageDialogResult::Custom(choice) if choice == get_powerpoint => POWERPOINT_URL,
        rfd::MessageDialogResult::Custom(choice) if choice == get_libreoffice => LIBREOFFICE_URL,
        _ => return,
    };
    if let Err(error) = open_link(url) {
        show_error("Couldn't open the web page", &format!("{url}\n\n{error}"));
    }
}

/// Opens `url` in the default web browser (only when the user clicks a
/// link button: OpenPresenter itself makes no network calls).
fn open_link(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("explorer");
        command.arg(url);
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    #[cfg(not(target_os = "windows"))]
    command.arg(url);
    command.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decks_take_the_slides_shape() {
        assert_eq!(deck_size(1920, 1080), SlideSize::WIDESCREEN);
        assert_eq!(deck_size(1920, 1440), SlideSize::STANDARD);
        assert_eq!(
            deck_size(1920, 1200).width * 10,
            deck_size(1920, 1200).height * 16
        );
    }
}
