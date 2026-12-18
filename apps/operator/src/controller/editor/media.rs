//! Adding and changing pictures, videos and sounds.

use crate::controller::Controller;
use crate::controller::editor::state::EditorPlace;
use model::Element;

impl Controller {
    /// "+ Add Element" → Image…: a picture is chosen, converted on another
    /// thread (a large photo takes a moment), stored, and put in the middle
    /// of the slide (ADR-0009).
    /// Add Element → Video: chooses a video to add to the slide (ADR-0011).
    pub(crate) fn editor_add_video(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a video")
            .add_filter("Videos", media::VIDEO_EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_videos(vec![path]);
    }

    /// Adds video files to the slide being edited (Add Element → Video, or
    /// videos dropped on the window in the Edit tab): each is copied and put
    /// on the slide, then converted in the background (ADR-0011).
    pub(crate) fn editor_add_videos(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let Some(place) = self.editor_place() else {
            return;
        };
        self.add_videos(
            paths,
            crate::controller::show::drops::MediaTarget::Editor(place),
            model::MediaKind::Video,
        );
    }

    /// Add Element → Audio: chooses a sound to add to the slide (ADR-0012).
    pub(crate) fn editor_add_sound(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a sound")
            .add_filter("Sounds", media::AUDIO_EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_sounds(vec![path]);
    }

    /// Adds sound files to the slide being edited (Add Element → Audio, or
    /// sounds dropped on the window in the Edit tab), as videos are added
    /// (ADR-0012): each is copied and put on the slide as an icon, then
    /// converted to AAC in the background.
    pub(crate) fn editor_add_sounds(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let Some(place) = self.editor_place() else {
            return;
        };
        self.add_videos(
            paths,
            crate::controller::show::drops::MediaTarget::Editor(place),
            model::MediaKind::Audio,
        );
    }

    /// Puts a converted video on the slide it was added to (`place`), if
    /// that deck (or design) is still the one being edited, even if another
    /// of its slides is shown now. Returns false if it couldn't be placed.
    pub(crate) fn editor_put_video(
        &mut self,
        place: &EditorPlace,
        video: &model::StoredMedia,
    ) -> bool {
        let Some(here) = self.editor_place() else {
            return false;
        };
        if (here.overlays, here.source, here.design) != (place.overlays, place.source, place.design)
        {
            return false;
        }
        let shown = self.editor.slide;
        // The slide it was added to, briefly, so it is saved like any
        // change to it.
        self.editor.slide = Some(place.slide);
        let size = self.editor_slide_size();
        let element = match video.kind {
            model::MediaKind::Video => Element::Video(model::VideoBox::new_on(
                size,
                video.id.clone(),
                video.width,
                video.height,
            )),
            model::MediaKind::Audio => {
                Element::Audio(model::AudioBox::new_on(size, video.id.clone()))
            }
        };
        let Some(slide) = self.editor_slide_mut() else {
            self.editor.slide = shown;
            return false;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor_slide_changed(true);
        self.editor.slide = shown;
        if shown == Some(place.slide) {
            self.editor.selected = vec![index];
            self.show_editor_selection();
            self.show_editor_toolbar();
        } else {
            self.editor_refresh();
        }
        true
    }

    /// Changes the video or sound `element` of the slide at `place` with
    /// `change` (the Playback window's Done, ADR-0011, ADR-0012),
    /// if that slide is still being edited and the element still plays
    /// `media`. Returns false if it couldn't be found.
    pub(crate) fn editor_change_media(
        &mut self,
        place: &EditorPlace,
        element: usize,
        media: &model::MediaId,
        change: impl FnOnce(&mut Element),
    ) -> bool {
        let Some(here) = self.editor_place() else {
            return false;
        };
        if (here.overlays, here.source, here.design) != (place.overlays, place.source, place.design)
        {
            return false;
        }
        let shown = self.editor.slide;
        // The slide it is on, briefly, so it is saved like any change to
        // it.
        self.editor.slide = Some(place.slide);
        let mut found = false;
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut()
            && let Some(found_element) = slide.elements.get_mut(element)
            && found_element.media() == Some(media)
        {
            found = true;
            let before = found_element.clone();
            change(found_element);
            changed = *found_element != before;
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.editor.slide = shown;
        found
    }

    pub(crate) fn editor_add_image(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a picture")
            .add_filter("Pictures", media::EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_pictures(vec![path]);
    }

    /// Adds picture files to the slide being edited (Add Element → Image…,
    /// or pictures dropped on the window in the Edit tab), each converted
    /// on another thread.
    pub(crate) fn editor_add_pictures(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let slide = self.editor.slide;
        for path in paths {
            let spawned = std::thread::Builder::new()
                .name("add-picture".into())
                .spawn(move || {
                    let result = media::import_file(&path);
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::controller::with_controller(|controller| {
                            controller.editor_image_ready(slide, &path, result);
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "couldn't start converting a picture");
            }
        }
    }

    /// A picture chosen with Add Element is converted: stores it and adds
    /// it to the slide it was added to (if that is still being edited).
    fn editor_image_ready(
        &mut self,
        slide: Option<usize>,
        path: &std::path::Path,
        result: Result<model::StoredImage, media::MediaError>,
    ) {
        let image = match result {
            Ok(image) => image,
            Err(error) => {
                crate::controller::window::show_error(
                    "Couldn't add the picture",
                    &error.to_string(),
                );
                return;
            }
        };
        if self.editor.slide != slide {
            return;
        }
        self.store_picture_from(&image, path);
        self.editor_put_picture(image.id, image.width, image.height);
    }

    /// Puts a stored picture on the slide being edited, selected.
    pub(crate) fn editor_put_picture(&mut self, image: model::ImageId, width: u32, height: u32) {
        let size = self.editor_slide_size();
        let element = Element::Image(model::ImageBox::new_on(size, image, width, height));
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The VIDEO section's Brightness slider was let go (ADR-0011): every
    /// selected video plays at `brightness` percent (50 as recorded).
    pub fn editor_set_video_brightness(&mut self, brightness: i32) {
        let brightness = brightness.clamp(0, 100) as u32;
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Video(video)) = slide.elements.get_mut(index)
                    && video.brightness != brightness
                {
                    video.brightness = brightness;
                    changed = true;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }
}
