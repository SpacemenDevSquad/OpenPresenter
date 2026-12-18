use super::{matches_search, picture_job};
use model::{Element, ImageId};

#[test]
fn small_pictures_keep_their_shape_and_fill_their_slide() {
    for ((width, height), drawn) in [
        ((4032, 3024), (300, 225)),
        ((1920, 1080), (400, 225)),
        ((100, 1000), (23, 225)),
        ((3000, 100), (400, 13)),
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

#[test]
fn a_search_finds_names_with_every_word_in_any_case() {
    assert!(matches_search("Sunset Beach.jpg", ""));
    assert!(matches_search("Sunset Beach.jpg", "beach"));
    assert!(matches_search("Sunset Beach.jpg", "  BEACH sun "));
    assert!(!matches_search("Sunset Beach.jpg", "beach rain"));
    assert!(!matches_search("", "beach"));
}
