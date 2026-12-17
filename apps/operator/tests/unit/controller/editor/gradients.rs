use crate::controller::editor::gradients::{ShownGradient, parse_angle};
use model::{Color, Gradient};

#[test]
fn typed_angles_turn_round() {
    assert_eq!(parse_angle("45"), Some(45));
    assert_eq!(parse_angle(" 90° "), Some(90));
    assert_eq!(parse_angle("-90"), Some(270));
    assert_eq!(parse_angle("360"), Some(0));
    assert_eq!(parse_angle(""), None);
    assert_eq!(parse_angle("down"), None);
}

#[test]
fn the_popout_shows_what_the_gradients_share() {
    let gradient = |angle| {
        Some(Gradient {
            end: Color::BLACK,
            angle,
        })
    };
    let same = ShownGradient::of(&[gradient(90), gradient(90)]);
    assert_eq!(
        same,
        ShownGradient {
            on: true,
            end: Some(Color::BLACK),
            angle: "90".into(),
            mixed: false,
        }
    );
    let turned = ShownGradient::of(&[gradient(90), gradient(0)]);
    assert!(turned.on && turned.mixed);
    assert_eq!(
        (turned.end, turned.angle.as_str()),
        (Some(Color::BLACK), "")
    );
    let some = ShownGradient::of(&[gradient(90), None]);
    assert!(!some.on && some.mixed);
    let none = ShownGradient::of(&[None]);
    assert!(!none.on && !none.mixed);
}
