use crate::app::display_setup::{
    DisplaySummary, OutputChanges, display_infos, plan_output_changes,
};
use crate::displays::connected::Geometry;
use database::DisplaySetup;

fn geometry(x: i32, width: u32) -> Geometry {
    Geometry {
        x,
        y: 0,
        width,
        height: 768,
    }
}

fn labels(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| label.to_string()).collect()
}

#[test]
fn nothing_wanted_means_no_outputs() {
    let connected = vec![("PJ".to_string(), geometry(0, 1024))];
    assert_eq!(
        plan_output_changes(&[], &connected, &[]),
        OutputChanges::default()
    );
}

#[test]
fn opens_only_wanted_connected_displays() {
    let connected = vec![
        ("Built-in".to_string(), geometry(0, 3456)),
        ("PJ".to_string(), geometry(-1024, 1024)),
    ];
    assert_eq!(
        plan_output_changes(&labels(&["PJ", "Hall TV"]), &connected, &[]),
        OutputChanges {
            close: vec![],
            open: labels(&["PJ"]),
        }
    );
}

#[test]
fn closes_outputs_of_unplugged_or_unassigned_displays() {
    let connected = vec![("PJ".to_string(), geometry(0, 1024))];
    let open = vec![
        ("PJ".to_string(), geometry(0, 1024)),
        ("TV".to_string(), geometry(1024, 1920)),
    ];
    assert_eq!(
        plan_output_changes(&labels(&["PJ", "TV"]), &connected, &open),
        OutputChanges {
            close: labels(&["TV"]),
            open: vec![],
        }
    );
    assert_eq!(
        plan_output_changes(&[], &connected, &open[..1]),
        OutputChanges {
            close: labels(&["PJ"]),
            open: vec![],
        }
    );
}

#[test]
fn reopens_an_output_whose_display_moved_or_resized() {
    let open = vec![("PJ".to_string(), geometry(0, 1024))];
    let connected = vec![("PJ".to_string(), geometry(0, 1920))];
    assert_eq!(
        plan_output_changes(&labels(&["PJ"]), &connected, &open),
        OutputChanges {
            close: labels(&["PJ"]),
            open: labels(&["PJ"]),
        }
    );
}

#[test]
fn unchanged_outputs_are_left_alone() {
    let both = vec![("PJ".to_string(), geometry(0, 1024))];
    assert_eq!(
        plan_output_changes(&labels(&["PJ"]), &both, &both),
        OutputChanges::default()
    );
}

#[test]
fn display_list_marks_added_trial_outputs_and_missing_displays() {
    let assignments = DisplaySetup {
        displays: vec![
            ("PJ".to_string(), "Audience".to_string()),
            ("Hall TV".to_string(), "Audience".to_string()),
        ],
    };
    let connected = vec![
        DisplaySummary {
            label: "Built-in".into(),
            width: 3456,
            height: 2234,
            refresh_hz: Some(120),
            primary: true,
            capture: None,
        },
        DisplaySummary {
            label: "PJ".into(),
            width: 1024,
            height: 768,
            refresh_hz: Some(75),
            primary: false,
            capture: None,
        },
    ];
    let infos = display_infos(&connected, &assignments, &["Built-in"], &["PJ"]);
    assert_eq!(infos.len(), 3);
    assert_eq!(infos[0].label, "Built-in");
    assert!(
        infos[0].added && infos[0].on_trial,
        "on trial counts as added"
    );
    assert!(!infos[0].has_output);
    assert!(infos[1].added && !infos[1].on_trial);
    assert!(infos[1].has_output && infos[1].connected);
    assert_eq!(infos[2].label, "Hall TV");
    assert!(!infos[2].connected);
    assert!(infos[2].added);
}
