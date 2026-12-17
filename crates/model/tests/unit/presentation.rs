use crate::color::Color;
use crate::frame::SlideSize;
use crate::presentation::{Item, Presentation};
use crate::slides::slide::{Slide, slides_from_text};

#[test]
fn presentation_counts_slides_across_items_in_order() {
    let size = SlideSize::default();
    let presentation = Presentation {
        items: vec![
            Item::deck("Welcome", size, vec![Slide::from_text("Hello", size)]),
            Item::divider("Sermon", Color::rgb(0x3B, 0x6B, 0xFF)),
            Item::deck(
                "Amazing Grace",
                SlideSize::STANDARD,
                slides_from_text("Verse 1\n\nVerse 2", SlideSize::STANDARD),
            ),
        ],
    };
    assert_eq!(presentation.slide_count(), 3);
    let texts: Vec<String> = presentation.slides().map(Slide::text).collect();
    assert_eq!(texts, ["Hello", "Verse 1", "Verse 2"]);
    let sizes: Vec<SlideSize> = presentation
        .slides_with_decks()
        .map(|(_, deck)| deck.slide_size)
        .collect();
    assert_eq!(sizes, [size, SlideSize::STANDARD, SlideSize::STANDARD]);
    assert_eq!(Presentation::default().slide_count(), 0);
}
