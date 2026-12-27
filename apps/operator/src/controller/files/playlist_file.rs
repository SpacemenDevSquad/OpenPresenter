//! New, Open, Save and Save As, and the window's title.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::messages::{Answer, Level, Message, three};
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
        self.forget_remote_copy();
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
        if self.is_mirror() {
            return;
        }
        self.confirm_discard(|controller, go_on| {
            if go_on {
                controller.new_presentation();
            }
        });
    }

    fn new_presentation(&mut self) {
        self.file = None;
        self.replace_presentation(Presentation::default());
        self.send_presentation(false);
        self.presentation_changed();
    }

    /// File → Open….
    pub fn file_open(&mut self) {
        if self.is_mirror() {
            return;
        }
        self.confirm_discard(|controller, go_on| {
            if go_on {
                controller.choose_and_open();
            }
        });
    }

    fn choose_and_open(&mut self) {
        let Some(path) = dialogs::FileDialog::new()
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
        if self.is_mirror() {
            return;
        }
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
            }
            Err(error) => show_error("Couldn't open the presentation", &error.to_string()),
        }
    }

    /// File → Save. Returns false if nothing was saved.
    pub fn file_save(&mut self) -> bool {
        // A mirror's playlist is its master's (ADR-0024).
        if self.is_mirror() {
            self.save_on_master();
            return true;
        }
        match self.file.clone() {
            Some(path) => self.save_to(&path),
            None => self.file_save_as(),
        }
    }

    /// File → Save As…. Returns false if nothing was saved.
    pub fn file_save_as(&mut self) -> bool {
        if self.is_mirror() {
            return false;
        }
        let default_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                let name = self.import_name.as_deref().unwrap_or("Presentation");
                format!("{name}.{}", presentation_file::EXTENSION)
            });
        let Some(mut path) = dialogs::FileDialog::new()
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
                let saved = self.presentation.clone();
                self.playlist_saved_for_remotes(path, &saved);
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

    /// Quit (menu, Cmd+Q, window close): asks about unsaved work, backs
    /// up if "When Quitting" is chosen, then ends the event loop.
    pub fn quit(&mut self) {
        if self.library_work.running.is_some() {
            return; // Its pop-up is open: that comes first.
        }
        self.ready_to_quit(|controller, ready| {
            // After a backup it quits by itself.
            if ready && !controller.back_up_then_quit() {
                controller.finish_quitting();
                let _ = slint::quit_event_loop();
            }
        });
    }

    /// Quits to open again (an update, or a change to the library), with
    /// no backup. `then` learns whether it quit or the user kept working.
    pub(crate) fn quit_now(&mut self, then: impl FnOnce(&mut Controller, bool) + 'static) {
        self.ready_to_quit(move |controller, ready| {
            if ready {
                controller.finish_quitting();
            }
            then(controller, ready);
        });
    }

    /// Asks about unsaved work. `then` gets false if the user keeps working.
    fn ready_to_quit(&mut self, then: impl FnOnce(&mut Controller, bool) + 'static) {
        self.divider_color_done();
        self.confirm_discard(then);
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
    }

    /// Asks what to do with unsaved changes. `then` gets true if it's fine
    /// to go on (saved, or the user chose to discard them).
    pub(crate) fn confirm_discard(&mut self, then: impl FnOnce(&mut Controller, bool) + 'static) {
        if !self.unsaved {
            return then(self, true);
        }
        let message = Message::new(
            Level::Warning,
            "Unsaved changes",
            "Save the changes to this presentation first?",
        )
        .with_buttons(three("Save", "Don't Save", "Cancel"));
        self.ask(message, move |controller, answer| {
            let go_on = match answer {
                Answer::First => controller.file_save(),
                Answer::Second => true,
                Answer::Third => false,
            };
            then(controller, go_on);
        });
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
        self.mirroring_title_changed(&name);
        let marker = if self.unsaved { " •" } else { "" };
        ui.set_window_title(format!("{name}{marker} — OpenPresenter").into());
        // The top bar and the playlist's heading leave out the extension.
        let short_name = self
            .file
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or(name);
        let playlist = ui.global::<ui::Playlist>();
        playlist.set_name(format!("{short_name}{marker}").into());
        // A mirror's top bar says which master it follows (ADR-0024).
        let bar_name = self.master_address().unwrap_or(short_name);
        playlist.set_bar_name(format!("{bar_name}{marker}").into());
    }
}
