use crate::controller::editor::text_effects::TextNumber;
use model::{SlideSize, TextStyle};

#[test]
fn every_number_is_kept_within_what_makes_sense() {
    let mut style = TextStyle::default_for(SlideSize::default());
    for (index, low, high) in [
        (0, 30, 500),
        (1, 0, 200),
        (2, 0, 400),
        (3, 0, 1000),
        // Angles turn round.
        (4, 359, 271),
    ] {
        let number = TextNumber::from_index(index).expect("a number");
        number.set(&mut style, if index == 4 { -1 } else { -5 });
        assert_eq!(number.of(&style), low, "{number:?}");
        number.set(&mut style, 9991);
        assert_eq!(number.of(&style), high, "{number:?}");
        number.set(&mut style, 40);
        assert_eq!(number.of(&style), 40, "{number:?}");
    }
    assert_eq!(TextNumber::from_index(5), None);
}
