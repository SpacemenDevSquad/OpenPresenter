//! New, Open, Save and Save As, and the window's title.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use model::Presentation;
use slint::ComponentHandle;
use std::path::Path;

/// Name sent for a presentation that hasn't been saved yet.
const UNTITLED: &str = "Untitled";

impl Controller {
    /// Makes `presentation` the open one, saved as it is, with a fresh undo
    /// history.
    pub(crate) fn replace_presentation(&mut self, presentation: Presentation) {
        self.slide_selection.clear();
        self.selection_anchor = None;
        self.divider_edit = None;
        self.presentation_history.reset(presentation.clone());
        self.presentation = presentation;
        self.unsaved = false;
        self.playlist_selected = None;
        self.import_name = None;
    }

    /// Takes over a presentation that the output engine already has.
    pub(crate) fn adopt(&mut self, name: &str, presentation: Presentation) {
        let path = Path::new(name);
        self.file = (path.extension().is_some_and(|extension| extension == "opp")
            && path.is_file())
        .then(|| path.to_path_buf());
        self.replace_presentation(presentation);
        self.presentation_changed();
    }

    /// File → New.
    pub fn file_new(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        self.file = None;
        self.replace_presentation(Presentation::default());
        self.send_presentation(false);
        self.presentation_changed();
        self.clean_up_sounds();
    }

    /// File → Open….
    pub fn file_open(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open presentation")
            .add_filter(
                "OpenPresenter presentation",
                &[presentation_file::EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        self.open_path(&path);
    }

    pub(crate) fn open_path(&mut self, path: &Path) {
        if path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case(presentation_file::BUNDLE_EXTENSION)
        }) {
            self.open_bundle(path);
            return;
        }
        match presentation_file::load(path) {
            Ok((presentation, attachments)) => {
                tracing::info!(file = %path.display(), "opened presentation");
                // Its pictures are stored first: the output reads them from
                // the library (ADR-0009). Its sounds (ADR-0012) and the
                // fonts this computer lacks (ADR-0002) too.
                self.store_images(&attachments.images);
                self.store_sounds(attachments.sounds);
                self.store_fonts(&attachments.fonts);
                self.file = Some(path.to_path_buf());
                self.remember_recent(path);
                self.replace_presentation(presentation);
                self.send_presentation(false);
                self.presentation_changed();
                // The previous playlist's pictures go, unless still used.
                self.clean_up_sounds();
            }
            Err(error) => show_error("Couldn't open the presentation", &error.to_string()),
        }
    }

    /// File → Save. Returns false if nothing was saved.
    pub fn file_save(&mut self) -> bool {
        match self.file.clone() {
            Some(path) => self.save_to(&path),
            None => self.file_save_as(),
        }
    }

    /// File → Save As…. Returns false if nothing was saved.
    pub fn file_save_as(&mut self) -> bool {
        let default_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                let name = self.import_name.as_deref().unwrap_or("Presentation");
                format!("{name}.{}", presentation_file::EXTENSION)
            });
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Save presentation")
            .add_filter(
                "OpenPresenter presentation",
                &[presentation_file::EXTENSION],
            )
            .set_file_name(default_name)
            .save_file()
        else {
            return false;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::EXTENSION)
        {
            path.set_extension(presentation_file::EXTENSION);
        }
        self.save_to(&path)
    }

    fn save_to(&mut self, path: &Path) -> bool {
        let images = self.images_of(self.presentation.slides());
        // Its sounds go inside, like its pictures (ADR-0012), and the fonts
        // it uses that aren't bundled (ADR-0002).
        let sounds = self.packed_sounds(self.presentation.slides());
        let fonts = self.fonts_of(&model::font_families_used(self.presentation.slides()));
        let attachments = presentation_file::Attachments {
            images,
            sounds,
            fonts,
        };
        match presentation_file::save(path, &self.presentation, &attachments) {
            Ok(()) => {
                tracing::info!(file = %path.display(), "saved presentation");
                let renamed = self.file.as_deref() != Some(path);
                self.file = Some(path.to_path_buf());
                self.unsaved = false;
                if renamed {
                    // A new file: it joins the recent files (ADR-0004).
                    self.remember_recent(path);
                    self.send_presentation(true);
                }
                self.show_title();
                true
            }
            Err(error) => {
                show_error("Couldn't save the presentation", &error.to_string());
                false
            }
        }
    }

    /// Quit (menu, Cmd+Q, window close). Returns false if the user chose
    /// to keep working.
    pub fn quit(&mut self) -> bool {
        if self.library_work.running.is_some() {
            return false; // Its pop-up is open: that comes first.
        }
        if !self.ready_to_quit() || self.back_up_then_quit() {
            return false; // It quits by itself after the backup.
        }
        self.finish_quitting();
        true
    }

    /// Quits to open again (an update, or a change to the library), with
    /// no backup.
    pub(crate) fn quit_now(&mut self) -> bool {
        let ready = self.ready_to_quit();
        if ready {
            self.finish_quitting();
        }
        ready
    }

    /// Asks about unsaved work. False: the user keeps working.
    fn ready_to_quit(&mut self) -> bool {
        self.divider_color_done();
        self.confirm_discard()
    }

    pub(crate) fn finish_quitting(&mut self) {
        // A normal quit closes the output engine too (ADR-0001), and the
        // open playlist's pictures leave the database (ADR-0009).
        self.link.shutdown();
        self.remember_last_file();
        self.delete_copies_on_quit();
        self.presentation = Presentation::default();
        self.presentation_history.reset(Presentation::default());
        self.viewing = None;
        self.clipboard = None;
        self.clean_up_sounds();
    }

    /// Asks what to do with unsaved changes. Returns true if it's fine to
    /// continue (saved, or the user chose to discard them).
    pub(crate) fn confirm_discard(&mut self) -> bool {
        if !self.unsaved {
            return true;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Unsaved changes")
            .set_description("Save the changes to this presentation first?")
            .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
                "Save".into(),
                "Don't Save".into(),
                "Cancel".into(),
            ))
            .show();
        match answer {
            rfd::MessageDialogResult::Custom(choice) if choice == "Save" => self.file_save(),
            rfd::MessageDialogResult::Custom(choice) if choice == "Don't Save" => true,
            rfd::MessageDialogResult::Yes => self.file_save(),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    pub(crate) fn presentation_name(&self) -> String {
        self.file
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| UNTITLED.to_string())
    }

    /// The presentation's file name, or "Untitled".
    pub(crate) fn file_display_name(&self) -> String {
        self.file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.import_name.clone())
            .unwrap_or_else(|| UNTITLED.to_string())
    }

    pub(crate) fn show_title(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let name = self.file_display_name();
        let marker = if self.unsaved { " •" } else { "" };
        ui.set_window_title(format!("{name}{marker} — OpenPresenter").into());
        // The top bar and the playlist's heading leave out the extension.
        let short_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or(name);
        ui.global::<ui::Playlist>()
            .set_name(format!("{short_name}{marker}").into());
    }
}
