use crate::controller::editor::text_style::{alignment_index, common, vertical_alignment_index};
use model::{TextAlignment, VerticalAlignment};

#[test]
fn alignment_indexes_match_the_toolbar() {
    assert_eq!(alignment_index(TextAlignment::Left), 0);
    assert_eq!(alignment_index(TextAlignment::Center), 1);
    assert_eq!(alignment_index(TextAlignment::Right), 2);
    assert_eq!(alignment_index(TextAlignment::Justify), 3);
    for (index, alignment) in [
        VerticalAlignment::Top,
        VerticalAlignment::Middle,
        VerticalAlignment::Bottom,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(vertical_alignment_index(alignment), index as i32);
    }
}

#[test]
fn common_values_or_mixed() {
    assert_eq!(common([1, 1, 1].into_iter()), Some(1));
    assert_eq!(common([1, 2].into_iter()), None);
    assert_eq!(common(std::iter::empty::<u8>()), None);
}
