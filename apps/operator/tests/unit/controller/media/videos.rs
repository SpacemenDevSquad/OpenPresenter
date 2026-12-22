use crate::controller::media::videos::converting::conversion_details;

#[test]
fn the_details_say_how_far_it_is() {
    assert_eq!(
        conversion_details("Intro.mov", 0.2, 1, 2),
        "Converting Intro.mov  \nProgress: 20%  \nConverted: 1 of 2 videos"
    );
    assert_eq!(
        conversion_details("Intro.mov", 0.0, 0, 1),
        "Converting Intro.mov  \nProgress: 0%  \nConverted: 0 of 1 video"
    );
}
