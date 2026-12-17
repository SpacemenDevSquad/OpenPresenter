use crate::controller::editor::live::inputs::{choice, choices};
use crate::controller::editor::live::wave::wave_path;
use model::InputDevice;

fn device(id: &str) -> InputDevice {
    InputDevice {
        id: id.into(),
        name: format!("Camera {id}"),
    }
}

#[test]
fn menus_offer_none_then_the_sources() {
    let sources = [device("a"), device("b")];
    let (names, entries, index) = choices(&sources, Some(&device("b")), "None");
    assert_eq!(names, ["None", "Camera a", "Camera b"]);
    assert_eq!(index, 2);
    assert_eq!(entries[2], Some(device("b")));
    let (_, _, index) = choices(&sources, None, "None");
    assert_eq!(index, 0, "nothing chosen: None");
}

#[test]
fn the_wave_is_flat_when_silent_and_taller_and_tighter_when_loud() {
    let heights = |path: &str| -> Vec<f32> {
        path.split(['M', 'L'])
            .filter_map(|point| point.split_whitespace().nth(1)?.parse().ok())
            .collect()
    };
    let silent = heights(&wave_path(0.0, 1.0, 260.0));
    assert!(silent.iter().all(|y| (*y - 20.0).abs() < 0.01), "flat");
    let loud = wave_path(1.0, 0.0, 260.0);
    let tallest = heights(&loud).into_iter().fold(20.0, f32::min);
    assert!(tallest < 3.0, "nearly the top: {tallest}");
    // It reaches both sides of the box.
    assert!(loud.starts_with("M 0.0 "));
    assert!(loud.contains(" L 260.0 "));
    // Louder: more waves across the same box.
    let crossings = |path: &str| {
        heights(path)
            .windows(2)
            .filter(|pair| (pair[0] - 20.0).signum() != (pair[1] - 20.0).signum())
            .count()
    };
    assert!(crossings(&loud) > crossings(&wave_path(0.2, 0.0, 260.0)));
}

#[test]
fn a_source_not_plugged_in_stays_in_its_menu() {
    let (names, entries, index) = choices(&[device("a")], Some(&device("gone")), "None");
    assert_eq!(names, ["None", "Camera a", "Camera gone (Not Connected)"]);
    assert_eq!(index, 2);
    assert_eq!(entries[index], Some(device("gone")));
    assert_eq!(choice(&entries, 0), Some(None));
    assert_eq!(choice(&entries, 7), None);
    assert_eq!(choice(&entries, -1), None);
}
