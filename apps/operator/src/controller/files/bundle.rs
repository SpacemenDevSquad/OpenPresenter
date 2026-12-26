//! OpenPresenter Bundles: opening and exporting them.

use crate::controller::Controller;
use crate::controller::media::sounds;
use crate::controller::window::show_error;
use crate::messages::{Answer, Level, Message, three, two};
use std::path::Path;

impl Controller {
    /// Opens a playlist bundle (ADR-0004) as a new playlist: it has no
    /// file (bundles are only read), so it is unsaved and Save asks where,
    /// suggesting the bundle's name. Its videos are copied into the video
    /// folder in the background. Not listed in Open Recent.
    pub(crate) fn open_bundle(&mut self, path: &Path) {
        let mut bundle = match presentation_file::load_bundle(path) {
            Ok(bundle) => bundle,
            Err(error) => {
                show_error("Couldn't open the bundle", &error.to_string());
                return;
            }
        };
        tracing::info!(file = %path.display(), videos = bundle.videos.len(), "opened a bundle");
        self.store_images(&bundle.attachments.images);
        self.store_sounds(std::mem::take(&mut bundle.attachments.sounds));
        self.store_fonts(&std::mem::take(&mut bundle.attachments.fonts));
        let presentation = std::mem::take(&mut bundle.data);
        self.file = None;
        self.replace_presentation(presentation);
        self.unsaved = true;
        self.import_name = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned());
        self.send_presentation(false);
        self.presentation_changed();
        self.unpack_videos(bundle);
    }

    /// File → Import Playlist → OpenPresenter Bundle (.opb)… (ADR-0004):
    /// opens a bundle as a new playlist.
    pub fn file_import_bundle(&mut self) {
        self.confirm_discard(|controller, go_on| {
            if go_on {
                controller.choose_bundle();
            }
        });
    }

    fn choose_bundle(&mut self) {
        let Some(path) = dialogs::FileDialog::new()
            .set_title("Import a playlist bundle")
            .add_filter(
                "OpenPresenter bundle",
                &[presentation_file::BUNDLE_EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        self.open_bundle(&path);
    }

    /// File → Export → OpenPresenter Bundle (.opb)… (ADR-0004): the
    /// playlist with its pictures and videos, in one file to take to
    /// another computer. Videos that are missing are named first, and left
    /// out only if the user agrees.
    pub fn file_export_bundle(&mut self) {
        // No videos: a bundle adds nothing to a playlist file (.opp).
        // Sounds don't count: they travel in .opp files (ADR-0012).
        if model::videos_used(self.presentation.slides()).is_empty() {
            let message = Message::new(
                Level::Information,
                "This playlist has no videos",
                "A bundle is for taking a playlist's videos along. Without videos, a playlist \
                 file (.opp) holds the same and can be saved to.",
            )
            .with_buttons(three("Save As .opp…", "Export Anyway", "Cancel"));
            self.ask(message, |controller, answer| match answer {
                Answer::First => {
                    controller.file_save_as();
                }
                Answer::Second => controller.export_bundle_unless_missing(),
                Answer::Third => {}
            });
            return;
        }
        self.export_bundle_unless_missing();
    }

    /// Names the videos that can't go in the bundle, and exports only if
    /// the user agrees.
    fn export_bundle_unless_missing(&mut self) {
        let missing = self.missing_videos(self.presentation.slides());
        if missing.is_empty() {
            return self.export_bundle();
        }
        let message = Message::new(
            Level::Warning,
            "Some videos are missing",
            format!(
                "These videos aren't in OpenPresenter's videos folder, so they can't go in the \
                 bundle:\n\n{}\n\nExport without them? Their slides will show \"Video File \
                 Missing\".",
                missing.join("\n")
            ),
        )
        .with_buttons(two("Export", "Cancel"));
        self.ask(message, |controller, answer| {
            if answer == Answer::First {
                controller.export_bundle();
            }
        });
    }

    /// Asks where to save the bundle, and writes it.
    fn export_bundle(&mut self) {
        let name = self
            .file
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.import_name.clone())
            .unwrap_or_else(|| "Playlist".into());
        let Some(mut path) = dialogs::FileDialog::new()
            .set_title("Export playlist bundle")
            .add_filter(
                "OpenPresenter bundle",
                &[presentation_file::BUNDLE_EXTENSION],
            )
            .set_file_name(format!("{name}.{}", presentation_file::BUNDLE_EXTENSION))
            .save_file()
        else {
            return;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::BUNDLE_EXTENSION)
        {
            path.set_extension(presentation_file::BUNDLE_EXTENSION);
        }
        let presentation = self.presentation.clone();
        let images = self.images_of(presentation.slides());
        let videos = self.library_videos(presentation.slides());
        // Its sounds travel inside, as in a playlist file (ADR-0012).
        let sound_files = self.sound_files(presentation.slides());
        // And its fonts (ADR-0002), found on the thread.
        let families = model::font_families_used(presentation.slides());
        // Copying the videos in can take a while: in the background.
        let spawned = std::thread::Builder::new()
            .name("export-bundle".into())
            .spawn(move || {
                let sounds = sounds::read_sounds(sound_files);
                let (fonts, left_out) = crate::controller::media::fonts::fonts_to_carry(&families);
                let attachments = presentation_file::Attachments {
                    images,
                    sounds,
                    fonts,
                };
                let result =
                    presentation_file::save_bundle(&path, &presentation, &attachments, &videos);
                let _ = slint::invoke_from_event_loop(move || match result {
                    Ok(()) => {
                        tracing::info!(
                            file = %path.display(),
                            videos = videos.len(),
                            "exported a bundle"
                        );
                        crate::controller::with_controller(|controller| {
                            controller.say_fonts_left_out(left_out);
                        });
                    }
                    Err(error) => show_error("Couldn't export the bundle", &error.to_string()),
                });
            });
        if let Err(error) = spawned {
            show_error("Couldn't export the bundle", &error.to_string());
        }
    }
}
