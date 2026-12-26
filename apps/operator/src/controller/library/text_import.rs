//! Importing lyrics, from text files or pasted.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use model::LibraryDeck;
use slint::ComponentHandle;
use std::path::PathBuf;

/// Where lyrics come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lyrics {
    /// A text file.
    File(PathBuf),
    /// Pasted after + → Paste Lyrics….
    Pasted {
        /// What was typed as the title, if anything.
        title: String,
        text: String,
    },
}

impl Controller {
    /// File → Import to Library → Text File…: each text file becomes a
    /// library deck, after choosing a category. Song lyrics (a CCLI
    /// SongSelect download, say) get sections, song details and a Title
    /// slide (ADR-0007).
    pub fn file_import_text(&mut self) {
        let Some(paths) = dialogs::FileDialog::new()
            .set_title("Import text files to the library")
            .add_filter("Text", &["txt"])
            .pick_files()
        else {
            return;
        };
        self.import_text_files(paths);
    }

    /// Imports text files as library decks.
    pub(crate) fn import_text_files(&mut self, paths: Vec<PathBuf>) {
        self.import_lyrics(paths.into_iter().map(Lyrics::File).collect());
    }

    /// Paste Lyrics → Add: a library deck like a text file's, after
    /// choosing a theme and a category.
    pub fn add_pasted_lyrics(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let song = ui.global::<ui::AddSong>();
        self.import_lyrics(vec![Lyrics::Pasted {
            title: song.get_title().into(),
            text: song.get_lyrics().into(),
        }]);
    }

    /// The pasted lyrics are in the library: the window is empty again the
    /// next time.
    pub(crate) fn clear_pasted_lyrics(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let song = ui.global::<ui::AddSong>();
            song.set_title("".into());
            song.set_lyrics("".into());
        }
    }

    /// Imports lyrics, with `theme`'s look if one was chosen.
    pub(crate) fn import_lyrics_with(&mut self, songs: Vec<Lyrics>, theme: Option<model::Theme>) {
        let mut decks = Vec::new();
        for song in songs {
            match self.text_deck(&song, theme.as_ref()) {
                Ok(deck) if deck.slides.is_empty() => show_error(
                    "Nothing to import",
                    &match &song {
                        Lyrics::File(path) => {
                            format!("{} has no slides (it is empty).", path.display())
                        }
                        Lyrics::Pasted { .. } => "There are no lyrics in the text.".into(),
                    },
                ),
                Ok(deck) => decks.push(deck),
                Err(error) => show_error("Couldn't import the file", &error),
            }
        }
        self.ask_category_and_add(decks);
    }

    /// Lyrics as a new deck. With a theme, each slide is a copy of the
    /// theme with the slide's text in its import box, at most that box's
    /// number of lines, at the theme's size (ADR-0010). Without one,
    /// slides get two lines (ADR-0010). Other settings come from Settings
    /// → Deck.
    pub(crate) fn text_deck(
        &self,
        song: &Lyrics,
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
        let item = match song {
            Lyrics::File(path) => {
                import_text::read_text_file(path, &options).map_err(|error| error.to_string())?
            }
            Lyrics::Pasted { title, text } => import_text::read_pasted_text(text, title, &options),
        };
        Ok(LibraryDeck {
            title: item.title,
            category: None,
            slide_size: size,
            slides: match theme {
                Some(theme) => themed(theme, item.slides),
                None => item.slides,
            },
            transition: defaults.transition,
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
