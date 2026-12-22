use crate::app::split::place_outputs;
use model::DisplaySplit;

#[test]
fn an_unsplit_display_has_one_output_with_its_own_label() {
    let placed = place_outputs("Projector", &DisplaySplit::default(), (1920, 1080));
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].label, "Projector");
    assert_eq!(placed[0].rect, [0, 0, 1920, 1080]);
}

#[test]
fn a_split_display_leaves_out_the_outputs_turned_off() {
    let mut split = DisplaySplit {
        columns: 2,
        rows: 2,
        off: Vec::new(),
    };
    split.set_on((1, 1), false);
    let placed = place_outputs("Splitter", &split, (3840, 2160));
    let labels: Vec<&str> = placed.iter().map(|placed| placed.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Splitter (1,1)", "Splitter (2,1)", "Splitter (1,2)"]
    );
    assert_eq!(placed[1].rect, [1920, 0, 1920, 1080]);
    assert_eq!(placed[2].rect, [0, 1080, 1920, 1080]);
}

#[test]
fn a_window_without_a_size_has_no_outputs_yet() {
    let split = DisplaySplit {
        columns: 4,
        rows: 1,
        off: Vec::new(),
    };
    // Too narrow for four columns: the zero-wide ones are left out.
    assert_eq!(place_outputs("Splitter", &split, (2, 1)).len(), 2);
    assert!(place_outputs("Splitter", &split, (0, 0)).is_empty());
}

#[test]
fn an_outputs_ring_goes_around_its_part_of_the_display() {
    use crate::app::split::place_of;
    use crate::displays::ring::WHOLE;
    let mut split = DisplaySplit {
        columns: 2,
        rows: 2,
        off: Vec::new(),
    };
    split.set_on((0, 1), false);
    let splits = std::collections::HashMap::from([("Splitter".to_string(), split)]);
    assert_eq!(
        place_of(&splits, "Splitter (2,1)"),
        ("Splitter".to_string(), [0.5, 0.0, 0.5, 0.5])
    );
    // A display's own label, split or not, is all of it.
    assert_eq!(
        place_of(&splits, "Splitter"),
        ("Splitter".to_string(), WHOLE)
    );
    assert_eq!(
        place_of(&splits, "Projector"),
        ("Projector".to_string(), WHOLE)
    );
}
