use crate::images::ImageSource;
use crate::renderer::SlideRenderer;
use crate::test_support::{HEIGHT, SIZE, WIDTH, pixel, render_slide, video_slide, webp_picture};
use model::Element;

#[test]
fn a_video_is_a_placeholder_where_it_cant_play() {
    let image = render_slide(&video_slide());
    // The dark box covers the red behind it; the play sign is white-ish.
    let middle_of_video = pixel(&image, WIDTH / 4, HEIGHT / 2);
    assert!(
        middle_of_video[0] > 150 && middle_of_video[1] > 150,
        "{middle_of_video:?}"
    );
    let corner_of_video = pixel(&image, WIDTH / 2 - 20, HEIGHT - 20);
    assert_eq!(corner_of_video, [0x3A, 0x3A, 0x45, 255], "the dark box");
    assert_eq!(pixel(&image, WIDTH * 3 / 4, HEIGHT / 2), [255, 0, 0, 255]);
}

/// Pictures from nowhere, and every video's poster in `poster`.
struct Posters(model::StoredImage);

impl ImageSource for Posters {
    fn load(&self, _id: &model::ImageId) -> Option<model::StoredImage> {
        None
    }

    fn poster(&self, _media: &model::MediaId) -> Option<model::StoredImage> {
        Some(self.0.clone())
    }
}

#[test]
fn a_video_with_a_poster_shows_it() {
    let mut renderer = SlideRenderer::new();
    renderer.set_image_source(Box::new(Posters(webp_picture(4, 4, [0, 0, 255, 255]))));
    let image = renderer
        .render(&video_slide(), SIZE, WIDTH, HEIGHT)
        .expect("draws");
    // The blue poster fills the video's box, no gray…
    assert_eq!(pixel(&image, WIDTH / 2 - 20, HEIGHT - 20), [0, 0, 255, 255]);
    // …with the play sign in the middle, so it isn't taken for a picture.
    let middle = pixel(&image, WIDTH / 4, HEIGHT / 2);
    assert!(middle[0] > 150 && middle[1] > 150, "{middle:?}");
    assert_eq!(pixel(&image, WIDTH * 3 / 4, HEIGHT / 2), [255, 0, 0, 255]);
}

#[test]
fn a_poster_given_decoded_shows_without_a_source() {
    let slide = video_slide();
    let Some(Element::Video(video)) = slide
        .elements
        .iter()
        .find(|e| matches!(e, Element::Video(_)))
    else {
        panic!("the slide has a video");
    };
    let mut renderer = SlideRenderer::new();
    let green = [0, 255, 0, 255].repeat(4);
    assert!(renderer.give_poster(video.media.clone(), 2, 2, green));
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(pixel(&image, WIDTH / 2 - 20, HEIGHT - 20), [0, 255, 0, 255]);
}
