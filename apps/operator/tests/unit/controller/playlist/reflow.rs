use crate::controller::playlist::reflow::rows_for;
use model::{Color, Item, Slide, SlideLabel, SlideSize};

#[test]
fn dividers_are_listed_and_every_deck_counts_from_one() {
    let deck = |title: &str| {
        Item::deck(
            title,
            SlideSize::default(),
            vec![Slide::default(), Slide::default()],
        )
    };
    let red = Color::rgba(200, 0, 0, 0xFF);
    let items = [deck("One"), Item::divider("Message", red), deck("Two")];
    let rows = rows_for(&items);
    let shown: Vec<&str> = rows
        .iter()
        .map(|row| match row.slide {
            -1 => row.heading.as_str(),
            _ => row.number.as_str(),
        })
        .collect();
    assert_eq!(
        shown,
        [
            "One", "Slide 1", "Slide 2", "Message", "Two", "Slide 1", "Slide 2"
        ]
    );
    let dividers: Vec<bool> = rows.iter().map(|row| row.divider).collect();
    assert_eq!(dividers.iter().filter(|divider| **divider).count(), 1);
    assert_eq!(rows[3].divider_color, slint::Color::from_rgb_u8(200, 0, 0));
    // Each row still knows its slide across the playlist.
    assert_eq!(rows[6].slide, 3);
}

#[test]
fn only_slides_with_a_label_have_its_color() {
    let verse = Slide {
        label: Some(SlideLabel {
            name: "Verse 1".into(),
            color: Color::rgb(200, 0, 0),
        }),
        ..Slide::default()
    };
    let slides = vec![Slide::default(), verse.clone(), verse, Slide::default()];
    let rows = rows_for(&[Item::deck("Song", SlideSize::default(), slides)]);
    let colored: Vec<bool> = rows[1..].iter().map(|row| row.has_section).collect();
    assert_eq!(colored, [false, true, true, false]);
}
