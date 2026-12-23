use crate::frame::SlideSize;
use crate::library::DeckInfo;
use crate::presentation::{Item, Presentation};
use crate::slides::slide::Slide;

fn amazing_grace() -> DeckInfo {
    DeckInfo {
        author: "John Newton".into(),
        copyright: "Public Domain".into(),
        ccli_number: Some(22025),
    }
}

#[test]
fn song_details_are_one_to_a_line_in_ccli_wording() {
    assert_eq!(
        amazing_grace().shown_lines(Some(123456)),
        "John Newton\n© Public Domain\nCCLI Song # 22025\nCCLI License # 123456"
    );
    assert_eq!(
        amazing_grace().shown_lines(None),
        "John Newton\n© Public Domain\nCCLI Song # 22025"
    );
}

#[test]
fn missing_details_are_left_out_and_a_deck_without_any_shows_nothing() {
    let only_number = DeckInfo {
        ccli_number: Some(22025),
        ..DeckInfo::default()
    };
    assert_eq!(
        only_number.shown_lines(Some(1)),
        "CCLI Song # 22025\nCCLI License # 1"
    );
    assert_eq!(DeckInfo::default().shown_lines(Some(1)), "");
}

#[test]
fn the_live_slides_own_deck_gives_the_details() {
    let size = SlideSize::default();
    let mut song = Item::deck("Amazing Grace", size, vec![Slide::default(); 2]);
    song.info = amazing_grace();
    let sermon = Item::deck("Sermon", size, vec![Slide::default()]);
    let presentation = Presentation {
        items: vec![sermon, song],
    };
    assert_eq!(presentation.song_info_at(0, None), "");
    assert!(
        presentation
            .song_info_at(2, None)
            .starts_with("John Newton")
    );
    assert_eq!(presentation.song_info_at(3, None), "", "no such slide");
}
