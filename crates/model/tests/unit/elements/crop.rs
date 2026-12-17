use crate::elements::crop::Crop;
use crate::elements::element::Element;
use crate::elements::image::ImageBox;
use crate::frame::{Frame, SlideSize};
use crate::stored_media::ImageId;
use crate::text::text_box::TextBox;

#[test]
fn cropping_shrinks_the_box_and_the_picture_stays() {
    let frame = Frame {
        x: 100,
        y: 50,
        width: 1000,
        height: 500,
        rotation: 0,
    };
    // A tenth off the left and a fifth off the bottom.
    let crop = Crop {
        left: 1000,
        bottom: 2000,
        ..Crop::NONE
    };
    let cropped = Crop::NONE.reframe(frame, crop);
    assert_eq!(
        cropped,
        Frame {
            x: 200,
            y: 50,
            width: 900,
            height: 400,
            rotation: 0
        }
    );
    // The whole picture is where it was.
    assert_eq!(
        crop.whole(cropped).map(f64::round),
        [100.0, 50.0, 1000.0, 500.0]
    );
    // Taking the crop off gives the box back.
    assert_eq!(crop.reframe(cropped, Crop::NONE), frame);
}

#[test]
fn a_turned_picture_stays_put_while_cropped() {
    let frame = Frame {
        x: 0,
        y: 0,
        width: 1000,
        height: 1000,
        rotation: 90,
    };
    // Cutting the left half of a picture turned a quarter clockwise:
    // its left is now at the top, so the box's center moves down.
    let cropped = Crop::NONE.reframe(
        frame,
        Crop {
            left: 5000,
            ..Crop::NONE
        },
    );
    assert_eq!((cropped.width, cropped.height), (500, 1000));
    let center = (
        cropped.x + cropped.width as i32 / 2,
        cropped.y + cropped.height as i32 / 2,
    );
    assert_eq!(center, (500, 750));
}

#[test]
fn at_least_a_little_is_left_after_cropping() {
    let crop = Crop {
        left: 8000,
        right: 8000,
        top: 20_000,
        bottom: 0,
    }
    .clamped();
    assert_eq!(crop.left + crop.right, Crop::WHOLE - Crop::LEAST_LEFT);
    assert_eq!(crop.top, Crop::WHOLE - Crop::LEAST_LEFT);
    let mut element = Element::Image(ImageBox::new_on(
        SlideSize::STANDARD,
        ImageId(String::new()),
        16,
        9,
    ));
    element.set_crop(Crop {
        top: 5000,
        ..Crop::NONE
    });
    assert_eq!(element.crop().map(|crop| crop.top), Some(5000));
    assert!(
        Element::Text(TextBox::filling(SlideSize::STANDARD, ""))
            .crop()
            .is_none()
    );
}
