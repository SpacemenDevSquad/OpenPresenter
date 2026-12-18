//! Add Element → Image, Video or Audio: a dialog lists what is already in
//! OpenPresenter (pictures as small pictures, videos and sounds by name),
//! with Import from Files… for a new one.

use crate::controller::Controller;
use crate::controller::output::playback::clock;
use crate::controller::show::grid::to_slint_image;
use crate::previews::{Job, Purpose};
use crate::ui::{self, StoredEntry};
use database::PictureInfo;
use model::{Element, ImageBox, ImageId, MediaKind, Slide, SlideSize, StoredMedia};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The size the small pictures are drawn at, at most.
const PICTURE_SIZE: (u32, u32) = (240, 135);

/// What the dialog lists.
#[derive(Default)]
pub(crate) struct StoredChoices {
    /// Add Element's number: 2 a picture, 4 a video, 5 a sound.
    kind: i32,
    pictures: Vec<PictureInfo>,
    media: Vec<StoredMedia>,
    /// Changes with every list, so late small pictures are dropped.
    version: u64,
    model: Rc<VecModel<StoredEntry>>,
}

impl Controller {
    /// Lists what is stored of `kind`; with nothing stored, goes straight
    /// to the computer's files.
    pub(crate) fn choose_stored_media(&mut self, kind: i32) {
        let Some(database) = self.database() else {
            self.import_media_file(kind);
            return;
        };
        let (pictures, media) = match kind {
            2 => (database.pictures(), Ok(Vec::new())),
            4 => (Ok(Vec::new()), database.all_media(MediaKind::Video)),
            _ => (Ok(Vec::new()), database.all_media(MediaKind::Audio)),
        };
        let (pictures, media) = match (pictures, media) {
            (Ok(pictures), Ok(media)) => (pictures, media),
            (Err(error), _) | (_, Err(error)) => {
                tracing::warn!(%error, "couldn't list what is stored");
                (Vec::new(), Vec::new())
            }
        };
        if pictures.is_empty() && media.is_empty() {
            self.import_media_file(kind);
            return;
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let choices = &mut self.stored_choices;
        choices.kind = kind;
        choices.version += 1;
        let entries: Vec<StoredEntry> = if kind == 2 {
            pictures
                .iter()
                .map(|picture| StoredEntry {
                    name: picture.name.as_str().into(),
                    ..StoredEntry::default()
                })
                .collect()
        } else {
            media
                .iter()
                .map(|media| StoredEntry {
                    name: media.name.as_str().into(),
                    detail: clock(media.duration_ms).into(),
                    ..StoredEntry::default()
                })
                .collect()
        };
        choices.model.set_vec(entries);
        for (index, picture) in pictures.iter().enumerate() {
            self.previews.request(picture_job(
                choices.version,
                index,
                picture.id.clone(),
                picture.width,
                picture.height,
            ));
        }
        choices.pictures = pictures;
        choices.media = media;
        let dialog = ui.global::<ui::MediaDialog>();
        dialog.set_title(
            match kind {
                2 => "Add Image",
                4 => "Add Video",
                _ => "Add Audio",
            }
            .into(),
        );
        dialog.set_pictures(kind == 2);
        dialog.set_entries(ModelRc::from(self.stored_choices.model.clone()));
        dialog.set_open(true);
    }

    /// A stored picture's small picture was drawn.
    pub(crate) fn stored_picture_drawn(
        &self,
        version: u64,
        index: usize,
        image: &slide_render::RenderedSlide,
    ) {
        let choices = &self.stored_choices;
        if version == choices.version
            && let Some(entry) = choices.model.row_data(index)
        {
            choices.model.set_row_data(
                index,
                StoredEntry {
                    picture: to_slint_image(image),
                    has_picture: true,
                    ..entry
                },
            );
        }
    }

    /// One of the list was chosen: it goes on the slide being edited.
    pub fn stored_media_chosen(&mut self, index: usize) {
        self.close_media_dialog();
        let choices = &self.stored_choices;
        if choices.kind == 2 {
            if let Some(picture) = choices.pictures.get(index).cloned() {
                self.end_typing();
                self.editor_put_picture(picture.id, picture.width, picture.height);
            }
            return;
        }
        let Some(media) = choices.media.get(index).cloned() else {
            return;
        };
        self.end_typing();
        if let Some(place) = self.editor_place() {
            self.editor_put_video(&place, &media);
        }
    }

    /// Import from Files…: the computer's file dialog, as before.
    pub fn stored_media_import(&mut self) {
        self.close_media_dialog();
        self.import_media_file(self.stored_choices.kind);
    }

    /// Cancel.
    pub fn close_media_dialog(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::MediaDialog>().set_open(false);
        }
        self.stored_choices.model.set_vec(Vec::new());
    }

    fn import_media_file(&mut self, kind: i32) {
        match kind {
            2 => self.editor_add_image(),
            4 => self.editor_add_video(),
            _ => self.editor_add_sound(),
        }
    }
}

/// Draws the picture alone, filling a slide of its own shape, at most
/// [`PICTURE_SIZE`].
fn picture_job(version: u64, index: usize, image: ImageId, width: u32, height: u32) -> Job {
    let slide_size = SlideSize {
        width: width.max(1),
        height: height.max(1),
    };
    let mut picture = ImageBox::new_on(slide_size, image, width, height);
    picture.frame = model::Frame::centered(slide_size, slide_size.width, slide_size.height);
    let scale = (f64::from(PICTURE_SIZE.0) / f64::from(slide_size.width))
        .min(f64::from(PICTURE_SIZE.1) / f64::from(slide_size.height));
    Job {
        purpose: Purpose::StoredPicture { version, index },
        slide: Slide {
            elements: vec![Element::Image(picture)],
            label: None,
            disabled: false,
        },
        slide_size,
        caret_box: None,
        width: ((f64::from(slide_size.width) * scale).round() as u32).max(1),
        height: ((f64::from(slide_size.height) * scale).round() as u32).max(1),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/stored_media.rs"]
mod tests;
