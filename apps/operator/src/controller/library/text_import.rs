//! Importing lyrics from text files.

use crate::controller::Controller;
use crate::controller::window::show_error;
use model::LibraryDeck;

impl Controller {
    /// File → Import to Library → Text File…: each text file becomes a
    /// library deck, after choosing a category. Song lyrics (a CCLI
    /// SongSelect download, say) get sections, song details and a Title
    /// slide (ADR-0007).
    pub fn file_import_text(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Import text files to the library")
            .add_filter("Text", &["txt"])
            .pick_files()
        else {
            return;
        };
        self.import_text_files(paths);
    }

    /// Imports text files, with `theme`'s look if one was chosen.
    pub(crate) fn import_text_files_with(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        theme: Option<model::Theme>,
    ) {
        let mut decks = Vec::new();
        for path in paths {
            match self.text_deck(&path, theme.as_ref()) {
                Ok(deck) if deck.slides.is_empty() => show_error(
                    "Nothing to import",
                    &format!("{} has no slides (it is empty).", path.display()),
                ),
                Ok(deck) => decks.push(deck),
                Err(error) => show_error("Couldn't import the file", &error),
            }
        }
        self.ask_category_and_add(decks);
    }

    /// A text file as a new deck. With a theme, each slide is a copy of the
    /// theme with the slide's text in its import box, at most that box's
    /// number of lines, at the theme's size (ADR-0010). Without one,
    /// slides get two lines (ADR-0010). Other settings come from Settings
    /// → Deck.
    pub(crate) fn text_deck(
        &self,
        path: &std::path::Path,
        theme: Option<&model::Theme>,
    ) -> Result<LibraryDeck, String> {
        let defaults = self.deck_defaults();
        let size = theme.map_or(defaults.slide_size, |theme| theme.slide_size);
        let options = import_text::Options {
            size,
            lines_per_slide: theme.and_then(model::Design::import_box).map_or(
                crate::controller::settings::deck_defaults::DEFAULT_LINES_PER_SLIDE,
                |(_, lines)| lines as usize,
            ),
            title_slide: defaults.title_slide,
        };
        let item =
            import_text::read_text_file(path, &options).map_err(|error| error.to_string())?;
        Ok(LibraryDeck {
            title: item.title,
            category: None,
            slide_size: size,
            slides: match theme {
                Some(theme) => themed(theme, item.slides),
                None => item.slides,
            },
            fade_ms: Some(defaults.fade_ms),
            info: item.info,
        })
    }
}

/// `slides` in `theme`'s look: each a copy of the theme with the slide's
/// text in its import box, keeping the slide's label and whether it is
/// disabled (ADR-0010).
pub(crate) fn themed(theme: &model::Theme, slides: Vec<model::Slide>) -> Vec<model::Slide> {
    slides
        .into_iter()
        .map(|slide| theme.applied_to(&slide, theme.slide_size).unwrap_or(slide))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/library/text_import.rs"]
mod tests;
