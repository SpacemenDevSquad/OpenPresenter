use super::{output_name, outputs_of_display, split_from_setting, split_to_setting};
use model::DisplaySplit;
use protocol::DisplayInfo;

#[test]
fn a_split_is_saved_and_read_back() {
    let mut split = DisplaySplit::default();
    assert_eq!(split_to_setting(&split), "");
    assert_eq!(split_from_setting(""), None);
    split.add_column();
    split.add_row();
    split.set_on((1, 1), false);
    split.set_on((0, 1), false);
    let saved = split_to_setting(&split);
    assert_eq!(saved, "2x2 off 0,1 1,1");
    assert_eq!(split_from_setting(&saved), Some(split));
    assert_eq!(
        split_from_setting("3x1"),
        Some(DisplaySplit {
            columns: 3,
            rows: 1,
            off: Vec::new()
        })
    );
}

#[test]
fn a_damaged_split_setting_is_not_a_split() {
    for text in [
        "5x1",
        "0x2",
        "2x",
        "2by2",
        "2x2 on 1,1",
        "2x2 off 1",
        "2x2 off a,b",
    ] {
        assert_eq!(split_from_setting(text), None, "{text}");
    }
}

#[test]
fn a_split_display_becomes_its_outputs_that_are_on() {
    let display = DisplayInfo {
        label: "SPLITTER".into(),
        width: 3840,
        height: 2160,
        refresh_hz: Some(60),
        primary: true,
        connected: true,
        added: true,
        on_trial: false,
        has_output: true,
        capture: None,
    };
    assert_eq!(
        outputs_of_display(&display, &DisplaySplit::default()),
        vec![display.clone()]
    );
    let mut split = DisplaySplit::default();
    split.add_column();
    split.add_row();
    split.set_on((0, 1), false);
    let outputs = outputs_of_display(&display, &split);
    let labels: Vec<&str> = outputs.iter().map(|output| output.label.as_str()).collect();
    assert_eq!(
        labels,
        ["SPLITTER (1,1)", "SPLITTER (2,1)", "SPLITTER (2,2)"]
    );
    assert!(outputs.iter().all(|output| output.width == 1920
        && output.height == 1080
        && output.has_output
        && !output.primary));
}

#[test]
fn an_unnamed_output_is_its_display_and_number() {
    assert_eq!(output_name("Splitter", 3), "Splitter [Output 3]");
}
