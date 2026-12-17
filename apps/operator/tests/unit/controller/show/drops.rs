use crate::controller::show::drops::fitting;
use model::SlideSize;

#[test]
fn media_fills_the_slide_without_changing_shape() {
    let size = SlideSize::default();
    // Wider than the slide: full width, centered top to bottom.
    let wide = fitting(size, 1920, 786);
    assert_eq!((wide.x, wide.width, wide.height), (0, 1920, 786));
    assert_eq!(wide.y, (1080 - 786) / 2);
    // Taller: full height, centered left to right.
    let tall = fitting(size, 1080, 1920);
    assert_eq!((tall.y, tall.height), (0, 1080));
    assert_eq!(tall.width, 608);
    assert_eq!(tall.x, (1920 - 608) / 2);
    // Small: enlarged to fit.
    let small = fitting(size, 640, 360);
    assert_eq!(
        (small.x, small.y, small.width, small.height),
        (0, 0, 1920, 1080)
    );
}
