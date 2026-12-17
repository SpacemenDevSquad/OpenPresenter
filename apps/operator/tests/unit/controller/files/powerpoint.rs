use crate::controller::files::powerpoint::deck_size;
use model::SlideSize;

#[test]
fn decks_take_the_slides_shape() {
    assert_eq!(deck_size(1920, 1080), SlideSize::WIDESCREEN);
    assert_eq!(deck_size(1920, 1440), SlideSize::STANDARD);
    assert_eq!(
        deck_size(1920, 1200).width * 10,
        deck_size(1920, 1200).height * 16
    );
}
