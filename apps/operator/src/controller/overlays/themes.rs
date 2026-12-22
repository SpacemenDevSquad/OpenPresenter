//! Using themes: the theme dialog, with a dropdown and a preview, for
//! importing lyrics with a theme (ADR-0010) and for applying
//! a theme to slides in the Show tab (ADR-0010).

use crate::controller::Controller;
use crate::controller::library::dialogs::Pending;
use crate::controller::library::text_import::Lyrics;
use crate::controller::library::verses::VerseSlide;
use crate::controller::window::show_error;
use crate::previews::{Job, Purpose};
use crate::ui;
use model::{Slide, SlideSize, Theme};
use slint::{ComponentHandle, ModelRc, VecModel};

/// Settings key: the theme last chosen in the theme dialog (its name;
/// empty for none), offered first next time.
const LAST_THEME_SETTING: &str = "import.last_theme";

/// Size of the theme dialog's preview (16:9; other shapes get bars).
const PREVIEW_SIZE: (u32, u32) = (480, 270);

impl Controller {
    // ---------------------------------------------------------------------
    // Importing lyrics with a theme
    // ---------------------------------------------------------------------

    /// Imports lyrics as library decks, after choosing a theme (when one
    /// can receive imported text) and a category.
    pub(crate) fn import_lyrics(&mut self, songs: Vec<Lyrics>) {
        if songs.is_empty() {
            return;
        }
        let themes = self.usable_themes();
        if themes.is_empty() {
            self.import_lyrics_with(songs, None);
            return;
        }
        // The dropdown lists "No theme" first, then the themes.
        let mut names = vec!["No theme".to_string()];
        names.extend(themes.iter().map(|theme| theme.name.clone()));
        let choice = self.last_theme(&themes).map_or(0, |index| index + 1);
        self.open_theme_dialog(
            "Import with a theme?",
            "The songs' slides take the chosen theme's look. With no theme they are imported the usual way.",
            "",
            "Import",
            names,
            choice,
        );
        self.dialog = Some(Pending::ThemeForImport(songs, themes));
        self.show_theme_preview(choice);
    }

    // ---------------------------------------------------------------------
    // Applying a theme to slides
    // ---------------------------------------------------------------------

    /// A slide's right-click menu → Apply Theme…: asks which theme to give
    /// slides `targets` of what the grid shows, with a warning.
    pub(crate) fn open_apply_theme_dialog(&mut self, targets: Vec<usize>) {
        if targets.is_empty() {
            return;
        }
        let themes = self.usable_themes();
        if themes.is_empty() {
            show_error(
                "No theme to apply",
                "Make a theme in Overlays, and check \"Receive text input from import\" on one of its text boxes.",
            );
            return;
        }
        let names = themes.iter().map(|theme| theme.name.clone()).collect();
        let choice = self.last_theme(&themes).unwrap_or(0);
        let slides = if targets.len() == 1 {
            "this slide".to_string()
        } else {
            format!("these {} slides", targets.len())
        };
        self.open_theme_dialog(
            "Apply a theme",
            &format!("Give {slides} the chosen theme's look. Their text goes into the theme's import box."),
            "Everything on the slides except their text will be removed.",
            "Apply",
            names,
            choice,
        );
        self.dialog = Some(Pending::ThemeForSlides(targets, themes));
        self.show_theme_preview(choice);
    }

    /// Gives slides `indices` of what the grid shows `theme`'s look: each
    /// keeps only its text (in the theme's import box), its label and
    /// whether it is disabled (ADR-0010). Saved like any slide change, so
    /// it can be undone.
    fn apply_theme(&mut self, indices: &[usize], theme: &Theme) {
        let mut changed = 0;
        for &index in indices {
            let size = self.shown_slide_size(index);
            if let Some(slide) = self.shown_slide_mut(index)
                && let Some(themed) = theme.applied_to(slide, size)
                && *slide != themed
            {
                *slide = themed;
                changed += 1;
            }
        }
        if changed == 0 {
            return;
        }
        tracing::info!(count = changed, "applied a theme to slides");
        match &self.viewing {
            Some(_) => {
                self.save_viewed_deck();
                self.show_grid();
            }
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
                self.presentation_changed();
            }
        }
    }

    /// The size of slide `index`'s deck in what the grid shows.
    pub(crate) fn shown_slide_size(&self, index: usize) -> SlideSize {
        match &self.viewing {
            Some((_, deck)) => deck.slide_size,
            None => self.slide_size_at(index),
        }
    }

    // ---------------------------------------------------------------------
    // The dialog
    // ---------------------------------------------------------------------

    /// The theme dropdown changed: shows the preview in that theme.
    pub fn theme_choice_changed(&mut self, choice: usize) {
        self.show_theme_preview(choice);
    }

    /// The theme dialog was answered: imports or applies with the chosen
    /// theme, or does nothing if cancelled.
    pub fn theme_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let theme_dialog = ui.global::<ui::ThemeDialog>();
        theme_dialog.set_open(false);
        let pending = self.dialog.take();
        if !ok {
            return;
        }
        let choice = usize::try_from(theme_dialog.get_choice()).unwrap_or_default();
        match pending {
            Some(Pending::ThemeForImport(songs, themes)) => {
                let theme = choice
                    .checked_sub(1)
                    .and_then(|index| themes.into_iter().nth(index));
                self.remember_theme(theme.as_ref());
                self.import_lyrics_with(songs, theme);
            }
            Some(Pending::ThemeForVerses(passage, themes)) => {
                let theme = choice
                    .checked_sub(1)
                    .and_then(|index| themes.into_iter().nth(index));
                self.remember_theme(theme.as_ref());
                self.import_verses_with(passage, theme);
            }
            Some(Pending::ThemeForSlides(targets, themes)) => {
                if let Some(theme) = themes.get(choice) {
                    self.remember_theme(Some(theme));
                    self.apply_theme(&targets, theme);
                }
            }
            other => self.dialog = other,
        }
    }

    /// The dialog's preview was drawn.
    pub(crate) fn theme_preview_drawn(&mut self, serial: u64, image: &slide_render::RenderedSlide) {
        if serial != self.import_preview {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            let theme_dialog = ui.global::<ui::ThemeDialog>();
            theme_dialog.set_preview(crate::controller::show::grid::to_slint_image(image));
            theme_dialog.set_has_preview(true);
        }
    }

    /// Themes that can be used: those with an import box.
    pub(crate) fn usable_themes(&self) -> Vec<Theme> {
        self.database()
            .and_then(|database| database.designs(database::DesignKind::Theme).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(_, theme)| theme)
            .filter(|theme| theme.import_box().is_some())
            .collect()
    }

    /// Where the theme chosen last time is among `themes`.
    pub(crate) fn last_theme(&self, themes: &[Theme]) -> Option<usize> {
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_THEME_SETTING).ok().flatten())?;
        themes.iter().position(|theme| theme.name == last)
    }

    fn remember_theme(&self, theme: Option<&Theme>) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                LAST_THEME_SETTING,
                theme.map_or("", |theme| theme.name.as_str()),
            )
        {
            tracing::warn!(%error, "could not save the last theme");
        }
    }

    pub(crate) fn open_theme_dialog(
        &self,
        title: &str,
        message: &str,
        warning: &str,
        ok: &str,
        names: Vec<String>,
        choice: usize,
    ) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let theme_dialog = ui.global::<ui::ThemeDialog>();
        theme_dialog.set_title(title.into());
        theme_dialog.set_message(message.into());
        theme_dialog.set_warning(warning.into());
        theme_dialog.set_ok_text(ok.into());
        theme_dialog.set_names(ModelRc::new(VecModel::from(
            names
                .into_iter()
                .map(slint::SharedString::from)
                .collect::<Vec<_>>(),
        )));
        theme_dialog.set_choice(choice as i32);
        theme_dialog.set_has_preview(false);
        theme_dialog.set_open(true);
    }

    /// Draws the preview for dropdown choice `choice`: one of the middle
    /// slides of the first song being imported, or the first slide the
    /// theme is being applied to, as it will look.
    pub(crate) fn show_theme_preview(&mut self, choice: usize) {
        let preview: Result<(Slide, SlideSize, String), String> = match &self.dialog {
            Some(Pending::ThemeForImport(songs, themes)) => {
                let theme = choice.checked_sub(1).and_then(|index| themes.get(index));
                match songs.first().map(|song| self.text_deck(song, theme)) {
                    Some(Ok(deck)) if !deck.slides.is_empty() => {
                        let middle = deck.slides.len() / 2;
                        let caption = format!(
                            "{}: slide {} of {}",
                            deck.title,
                            middle + 1,
                            deck.slides.len()
                        );
                        Ok((deck.slides[middle].clone(), deck.slide_size, caption))
                    }
                    Some(Ok(_)) => Err("There are no slides in it.".into()),
                    Some(Err(error)) => Err(error),
                    None => return,
                }
            }
            Some(Pending::ThemeForVerses(passage, themes)) => {
                let theme = choice.checked_sub(1).and_then(|index| themes.get(index));
                let size = theme.map_or(self.deck_defaults().slide_size, |theme| theme.slide_size);
                match VerseSlide::new(theme, size).and_then(|layout| layout.first_verse(passage)) {
                    Some(slide) => Ok((slide, size, passage.title.clone())),
                    None => Err("This theme has no import box.".into()),
                }
            }
            Some(Pending::ThemeForSlides(targets, themes)) => {
                let Some(&first) = targets.first() else {
                    return;
                };
                let size = self.shown_slide_size(first);
                let slide = self
                    .shown_items
                    .iter()
                    .flat_map(|item| &item.slides)
                    .nth(first);
                match (slide, themes.get(choice)) {
                    (Some(slide), Some(theme)) => match theme.applied_to(slide, size) {
                        Some(themed) => {
                            let caption = if targets.len() == 1 {
                                "The slide, with the theme".to_string()
                            } else {
                                format!("The first of {} slides, with the theme", targets.len())
                            };
                            Ok((themed, size, caption))
                        }
                        None => Err("This theme has no import box.".into()),
                    },
                    _ => return,
                }
            }
            _ => return,
        };
        self.import_preview += 1;
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        match preview {
            Ok((slide, size, caption)) => {
                ui.global::<ui::ThemeDialog>()
                    .set_preview_caption(caption.into());
                self.previews.request(Job {
                    purpose: Purpose::ImportPreview {
                        serial: self.import_preview,
                    },
                    slide,
                    slide_size: size,
                    caret_box: None,
                    width: PREVIEW_SIZE.0,
                    height: PREVIEW_SIZE.1,
                });
            }
            Err(message) => {
                let theme_dialog = ui.global::<ui::ThemeDialog>();
                theme_dialog.set_preview_caption(message.into());
                theme_dialog.set_has_preview(false);
            }
        }
    }
}
