use crate::display_split::{DisplaySplit, MAX_SPLIT};

#[test]
fn splitting_adds_columns_then_rows_up_to_four_each() {
    let mut split = DisplaySplit::default();
    assert!(!split.is_split());
    assert!(split.add_column(), "split horizontally: 2 × 1");
    assert!(split.add_row(), "then vertically: 2 × 2");
    assert_eq!((split.columns, split.rows), (2, 2));
    assert_eq!(split.parts().count(), 4);
    while split.add_column() {}
    while split.add_row() {}
    assert_eq!((split.columns, split.rows), (MAX_SPLIT, MAX_SPLIT));
    assert_eq!(split.parts().count(), 16);
}

#[test]
fn removing_a_column_forgets_its_outputs_being_off() {
    let mut split = DisplaySplit {
        columns: 3,
        rows: 1,
        off: Vec::new(),
    };
    split.set_on((2, 0), false);
    split.set_on((0, 0), false);
    assert!(!split.is_on((2, 0)));
    assert!(split.remove_column());
    assert_eq!(split.off, vec![(0, 0)]);
    assert!(split.remove_column());
    assert!(!split.remove_column(), "one column is the least");
    split.set_on((0, 0), true);
    assert!(split.off.is_empty());
}

#[test]
fn parts_come_in_reading_order_and_meet_exactly() {
    let split = DisplaySplit {
        columns: 3,
        rows: 2,
        off: Vec::new(),
    };
    let parts: Vec<_> = split.parts().collect();
    assert_eq!(parts[..4], [(0, 0), (1, 0), (2, 0), (0, 1)]);
    // 1920 doesn't divide by 3 into whole pixels evenly everywhere; the
    // parts still cover it with no gap.
    let size = (1921, 1080);
    let mut right = 0;
    for column in 0..3 {
        let [left, top, width, height] = split.part_rect((column, 0), size);
        assert_eq!(left, right);
        assert_eq!((top, height), (0, 540));
        right = left + width;
    }
    assert_eq!(right, 1921);
}

#[test]
fn only_split_outputs_get_labels_of_their_own() {
    let mut split = DisplaySplit::default();
    assert_eq!(split.part_label("DELL U2720Q", (0, 0)), "DELL U2720Q");
    split.add_column();
    assert_eq!(split.part_label("DELL U2720Q", (1, 0)), "DELL U2720Q (2,1)");
}
