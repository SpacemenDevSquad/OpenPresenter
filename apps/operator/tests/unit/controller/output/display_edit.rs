use super::{Click, choose_outputs};
use model::DisplaySplit;

/// A 2×2 split: (0,0) (1,0) / (0,1) (1,1).
fn two_by_two() -> DisplaySplit {
    DisplaySplit {
        columns: 2,
        rows: 2,
        off: Vec::new(),
    }
}

#[test]
fn a_plain_click_chooses_one_output() {
    let (chosen, anchor) = choose_outputs(
        &two_by_two(),
        &[(0, 0), (1, 0)],
        (0, 0),
        (1, 1),
        Click::default(),
    );
    assert_eq!(chosen, [(1, 1)]);
    assert_eq!(anchor, (1, 1));
}

#[test]
fn a_shift_click_chooses_from_the_anchor_in_reading_order() {
    let range = Click {
        range: true,
        toggle: false,
    };
    let (chosen, anchor) = choose_outputs(&two_by_two(), &[(1, 0)], (1, 0), (0, 1), range);
    assert_eq!(chosen, [(1, 0), (0, 1)]);
    assert_eq!(anchor, (1, 0), "the next Shift-click counts from it too");
    let (chosen, _) = choose_outputs(&two_by_two(), &chosen, anchor, (0, 0), range);
    assert_eq!(chosen, [(0, 0), (1, 0)]);
}

#[test]
fn a_command_click_adds_or_takes_out_but_keeps_one() {
    let toggle = Click {
        range: false,
        toggle: true,
    };
    let (chosen, _) = choose_outputs(&two_by_two(), &[(0, 0)], (0, 0), (1, 1), toggle);
    assert_eq!(chosen, [(0, 0), (1, 1)]);
    let (chosen, anchor) = choose_outputs(&two_by_two(), &chosen, (1, 1), (0, 0), toggle);
    assert_eq!(chosen, [(1, 1)]);
    assert_eq!(anchor, (0, 0));
    let (chosen, _) = choose_outputs(&two_by_two(), &chosen, anchor, (1, 1), toggle);
    assert_eq!(chosen, [(1, 1)], "the last one stays chosen");
}
