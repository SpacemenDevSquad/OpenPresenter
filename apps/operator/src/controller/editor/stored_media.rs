//! Add Element → Image, Video or Audio: a dialog lists what is already in
//! OpenPresenter (pictures and videos as tiles with their names, sounds by
//! name), with a search box and Import from Files… for a new one.

use crate::controller::Controller;
use crate::controller::output::playback::clock;
use crate::controller::show::grid::to_slint_image;
use crate::previews::{Job, Purpose};
use crate::ui::{self, StoredEntry};
use database::PictureInfo;
use model::{Element, ImageBox, ImageId, MediaKind, Slide, SlideSize, StoredMedia};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The size tiles' pictures are drawn at, at most: twice the tile, for
/// sharp pictures on high-resolution screens.
const PICTURE_SIZE: (u32, u32) = (400, 225);

/// What the dialog lists.
#[derive(Default)]
pub(crate) struct StoredChoices {
    /// Add Element's number: 2 a picture, 4 a video, 5 a sound.
    kind: i32,
    pictures: Vec<PictureInfo>,
    media: Vec<StoredMedia>,
    /// Every entry, pictures filled in as they are drawn.
    entries: Vec<StoredEntry>,
    /// Which entries match the search, in order.
    shown: Vec<usize>,
    /// Changes with every list, so late pictures are dropped.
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
        // What each tile shows: a picture itself, or a video's poster.
        let tile_pictures: Vec<Option<PictureInfo>> = if kind == 2 {
            pictures.iter().cloned().map(Some).collect()
        } else if kind == 4 {
            media
                .iter()
                .map(|video| database.media_poster_info(&video.id).ok().flatten())
                .collect()
        } else {
            Vec::new()
        };
        let choices = &mut self.stored_choices;
        choices.kind = kind;
        choices.version += 1;
        choices.entries = if kind == 2 {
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
        choices.shown = (0..choices.entries.len()).collect();
        choices.model.set_vec(choices.entries.clone());
        for (index, picture) in tile_pictures.iter().enumerate() {
            if let Some(picture) = picture {
                self.previews.request(picture_job(
                    choices.version,
                    index,
                    picture.id.clone(),
                    picture.width,
                    picture.height,
                ));
            }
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
        dialog.set_tiles(kind != 5);
        dialog.set_search_text("".into());
        dialog.set_entries(ModelRc::from(self.stored_choices.model.clone()));
        dialog.set_open(true);
    }

    /// The search box changed: only names with every word typed show.
    pub fn stored_media_searched(&mut self, search: &str) {
        let choices = &mut self.stored_choices;
        choices.shown = choices
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches_search(&entry.name, search))
            .map(|(index, _)| index)
            .collect();
        choices.model.set_vec(
            choices
                .shown
                .iter()
                .map(|&index| choices.entries[index].clone())
                .collect::<Vec<_>>(),
        );
    }

    /// A tile's picture was drawn.
    pub(crate) fn stored_picture_drawn(
        &mut self,
        version: u64,
        index: usize,
        image: &slide_render::RenderedSlide,
    ) {
        let choices = &mut self.stored_choices;
        if version != choices.version {
            return;
        }
        let Some(entry) = choices.entries.get_mut(index) else {
            return;
        };
        entry.picture = to_slint_image(image);
        entry.has_picture = true;
        if let Some(row) = choices.shown.iter().position(|&shown| shown == index) {
            choices.model.set_row_data(row, entry.clone());
        }
    }

    /// One of the list (`row` of what shows) was chosen: it goes on the
    /// slide being edited.
    pub fn stored_media_chosen(&mut self, row: usize) {
        let chosen = self.stored_choices.shown.get(row).copied();
        self.close_media_dialog();
        let Some(index) = chosen else {
            return;
        };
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
        let choices = &mut self.stored_choices;
        choices.model.set_vec(Vec::new());
        choices.entries.clear();
        choices.shown.clear();
    }

    fn import_media_file(&mut self, kind: i32) {
        match kind {
            2 => self.editor_add_image(),
            4 => self.editor_add_video(),
            _ => self.editor_add_sound(),
        }
    }
}

/// Whether `name` has every word of `search` in it, ignoring case. An
/// empty search matches everything.
fn matches_search(name: &str, search: &str) -> bool {
    let name = name.to_lowercase();
    search
        .to_lowercase()
        .split_whitespace()
        .all(|word| name.contains(word))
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
            tag: model::Tag::new(),
            elements: vec![Element::Image(picture)],
            label: None,
            disabled: false,
            transition: None,
            actions: Vec::new(),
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
