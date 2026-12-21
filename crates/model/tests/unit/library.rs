use crate::color::Color;
use crate::frame::SlideSize;
use crate::library::{DeckInfo, LibraryDeck, duplicate_title, title_key};
use crate::presentation::Item;
use crate::slides::slide::Slide;
use crate::transitions::{Direction, Transition, TransitionKind};

#[test]
fn duplicates_are_numbered() {
    let taken = ["Grace", "Grace [1]", "Grace [2]"];
    let is_taken = |title: &str| taken.contains(&title);
    assert_eq!(duplicate_title("Hymn", is_taken), "Hymn [1]");
    assert_eq!(duplicate_title("Grace", is_taken), "Grace [3]");
    assert_eq!(duplicate_title("Grace [1]", is_taken), "Grace [3]");
    assert_eq!(duplicate_title("Grace [x]", is_taken), "Grace [x] [1]");
    assert_eq!(duplicate_title("  Psalm 23  ", |_| false), "Psalm 23 [1]");
}

#[test]
fn title_keys_ignore_case_and_extra_spaces() {
    assert_eq!(title_key("Amazing Grace"), "amazing grace");
    assert_eq!(title_key("  amazing\t  GRACE "), "amazing grace");
    assert_ne!(title_key("Amazing Grace"), title_key("Amazing Grace (2)"));
}

#[test]
fn a_library_deck_becomes_an_item_with_its_size_and_transition() {
    let size = SlideSize::STANDARD;
    let deck = LibraryDeck {
        title: "Deck".into(),
        category: Some("Hymns".into()),
        slide_size: size,
        slides: vec![Slide::from_text("Line", size)],
        transition: Transition {
            kind: TransitionKind::Wipe,
            duration_ms: 1200,
            direction: Direction::Down,
        },
        info: DeckInfo {
            author: "Author".into(),
            copyright: String::new(),
            ccli_number: Some(1),
        },
    };
    let item = deck.to_item();
    assert_eq!(item.slide_size, size);
    assert_eq!(item.transition, deck.transition);
    assert_eq!(item.title, "Deck");
    let back = LibraryDeck::from_item(&item).expect("a deck");
    assert_eq!(back.category, None);
    assert_eq!(back.slides, deck.slides);
    assert_eq!(back.transition, deck.transition);
    assert_eq!(back.info, deck.info);
    assert!(LibraryDeck::from_item(&Item::divider("x", Color::WHITE)).is_none());
}
