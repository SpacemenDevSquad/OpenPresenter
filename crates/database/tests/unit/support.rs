//! What the tests beside it share.

use crate::Database;
use crate::library::decks::DeckSummary;
use model::{DeckInfo, ImageId, ImageKind, LibraryDeck, Slide, SlideSize, StoredImage};

pub(crate) fn deck(title: &str, category: Option<&str>, lyrics: &[&str]) -> LibraryDeck {
    LibraryDeck {
        title: title.into(),
        category: category.map(str::to_string),
        slide_size: SlideSize::default(),
        slides: lyrics
            .iter()
            .map(|text| Slide::from_text(*text, SlideSize::default()))
            .collect(),
        transition: model::Transition::default(),
        info: DeckInfo::default(),
    }
}

pub(crate) fn titles(results: &[DeckSummary]) -> Vec<&str> {
    results.iter().map(|deck| deck.title.as_str()).collect()
}

pub(crate) fn database() -> Database {
    Database::open_in_memory().expect("opens")
}

pub(crate) fn picture(name: &[u8]) -> StoredImage {
    StoredImage {
        id: ImageId::of(name),
        kind: ImageKind::WebP,
        width: 10,
        height: 10,
        bytes: name.to_vec(),
    }
}

pub(crate) fn deck_with_picture(title: &str, image: &StoredImage) -> LibraryDeck {
    let mut deck = deck(title, None, &["Words"]);
    deck.slides[0]
        .elements
        .push(model::Element::Image(model::ImageBox::new_on(
            SlideSize::default(),
            image.id.clone(),
            10,
            10,
        )));
    deck
}
