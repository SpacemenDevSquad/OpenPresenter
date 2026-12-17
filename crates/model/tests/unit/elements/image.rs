use crate::elements::element::Element;
use crate::elements::image::ImageBox;
use crate::elements::media::images_used;
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::stored_media::ImageId;

#[test]
fn new_pictures_fit_the_slide_and_keep_their_shape() {
    let size = SlideSize::WIDESCREEN;
    let image = ImageBox::new_on(size, ImageId::of(b"x"), 580, 580);
    assert_eq!(image.frame.width, image.frame.height, "square stays square");
    assert_eq!(image.frame.height, 648, "60% of the slide's height");
    let wide = ImageBox::new_on(size, ImageId::of(b"x"), 4000, 1000);
    assert_eq!(wide.frame.width, 1152, "60% of the slide's width");
    assert_eq!(wide.frame.height, 288);
}

#[test]
fn the_pictures_used_are_listed_once() {
    let picture = |name: &[u8]| {
        Element::Image(ImageBox::new_on(
            SlideSize::default(),
            ImageId::of(name),
            10,
            10,
        ))
    };
    let slides = [
        Slide {
            elements: vec![picture(b"a"), picture(b"b")],
            ..Slide::default()
        },
        Slide {
            elements: vec![picture(b"a")],
            ..Slide::default()
        },
    ];
    assert_eq!(images_used(&slides), [ImageId::of(b"a"), ImageId::of(b"b")]);
}
