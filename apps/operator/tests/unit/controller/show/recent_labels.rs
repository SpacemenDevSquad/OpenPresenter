use crate::controller::show::recent_labels::{DOT_SIZE, MAX_RECENT, dot, join, parse, with_first};
use model::{Color, SlideLabel};

fn label(name: &str, color: Color) -> SlideLabel {
    SlideLabel {
        name: name.into(),
        color,
    }
}

const VIOLET: Color = SlideLabel::DEFAULT_COLOR;
const BLUE: Color = Color::rgb(0x3B, 0x82, 0xF6);

#[test]
fn ten_names_are_kept_with_their_latest_color() {
    let mut list = Vec::new();
    for number in 1..=12 {
        list = with_first(list, &label(&format!("Verse {number}"), VIOLET));
    }
    assert_eq!(list.len(), MAX_RECENT);
    assert_eq!(list[0].name, "Verse 12");
    assert_eq!(list[9].name, "Verse 3");
    let list = with_first(list, &label("verse 5", BLUE));
    assert_eq!(list.len(), MAX_RECENT, "the same name takes its old place");
    assert_eq!(list[0], label("verse 5", BLUE));
    assert_eq!(
        list.iter()
            .filter(|known| known.name.ends_with(" 5"))
            .count(),
        1
    );
}

#[test]
fn they_come_back_from_the_settings() {
    let list = vec![
        label("Chorus 2 (slow)", BLUE),
        label("Bridge", Color::rgba(1, 2, 3, 128)),
    ];
    assert_eq!(parse(&join(&list)), list);
    assert!(parse("").is_empty());
    assert_eq!(parse("nonsense\n#8B5CF6 Tag"), [label("Tag", VIOLET)]);
}

#[test]
fn the_dot_is_round_and_in_the_color() {
    let pixels = dot(BLUE).to_rgba8().expect("has pixels");
    let at = |x: u32, y: u32| pixels.as_slice()[(y * DOT_SIZE + x) as usize];
    let middle = at(DOT_SIZE / 2, DOT_SIZE / 2);
    assert_eq!(
        (middle.r, middle.g, middle.b, middle.a),
        (0x3B, 0x82, 0xF6, 255)
    );
    assert_eq!(at(0, 0).a, 0);
}
