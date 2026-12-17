use super::picture_job;
use model::{Element, ImageId};

#[test]
fn small_pictures_keep_their_shape_and_fill_their_slide() {
    for ((width, height), drawn) in [
        ((4032, 3024), (180, 135)),
        ((1920, 1080), (240, 135)),
        ((100, 1000), (14, 135)),
        ((3000, 100), (240, 8)),
    ] {
        let job = picture_job(1, 0, ImageId::of(b"picture"), width, height);
        assert_eq!((job.width, job.height), drawn, "{width}x{height}");
        let [Element::Image(picture)] = job.slide.elements.as_slice() else {
            panic!("one picture");
        };
        assert_eq!((picture.frame.x, picture.frame.y), (0, 0));
        assert_eq!((picture.frame.width, picture.frame.height), (width, height));
    }
}
