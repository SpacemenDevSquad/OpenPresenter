use crate::video::preview::poster::{POSTER_SIZE, fit};

#[test]
fn posters_keep_the_shape_and_never_grow() {
    assert_eq!(fit(3840, 2160, POSTER_SIZE), (640, 360));
    assert_eq!(fit(1080, 1920, POSTER_SIZE), (202, 360));
    assert_eq!(fit(320, 240, POSTER_SIZE), (320, 240));
    assert_eq!(fit(0, 0, POSTER_SIZE), POSTER_SIZE);
}
