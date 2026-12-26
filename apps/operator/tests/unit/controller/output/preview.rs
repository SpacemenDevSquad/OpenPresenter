use super::{backdrop_of, shown_on_display};
use crate::ui::{AppWindow, Theme};
use model::{DeckInfo, Element, Item, Presentation, Slide, SlideSize, TextBox, TextSource};
use protocol::BackdropStop;
use slint::ComponentHandle;

/// The window's backdrop in theme `choice` (0 Violet, 1 Dark, 2 Orange).
fn theme_backdrop(choice: i32) -> slint::Brush {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.global::<Theme>().set_choice(choice);
    ui.global::<Theme>().get_backdrop()
}

#[test]
fn the_violet_backdrop_keeps_its_angle_and_colors() {
    let backdrop = backdrop_of(&theme_backdrop(0));
    assert_eq!(backdrop.angle, 135);
    let percents: Vec<u8> = backdrop.stops.iter().map(|stop| stop.percent).collect();
    assert_eq!(percents, [0, 28, 50, 76, 100]);
    assert_eq!(backdrop.stops[0].color, [0x0A, 0x12, 0x30]);
    assert_eq!(backdrop.stops[4].color, [0x34, 0x12, 0x7A]);
}

#[test]
fn the_dark_backdrop_is_one_color() {
    let backdrop = backdrop_of(&theme_backdrop(1));
    assert_eq!(
        backdrop.stops,
        vec![BackdropStop {
            color: [0x13, 0x13, 0x15],
            percent: 0,
        }]
    );
}

/// Two songs; the second's first slide has a box showing the song's
/// details and one showing the next slide's words.
fn two_songs() -> Presentation {
    let size = SlideSize::default();
    let first = Item::deck("First", size, vec![Slide::from_text("One", size)]);
    let mut second = Item::deck(
        "Second",
        size,
        vec![
            Slide::from_text("Two", size),
            Slide::from_text("Three", size),
        ],
    );
    second.info = DeckInfo {
        author: "John Newton".into(),
        ..DeckInfo::default()
    };
    for source in [TextSource::SongInfo, TextSource::NextSlide] {
        let mut text_box = TextBox::filling(size, "stand-in");
        text_box.text_source = Some(source);
        second.slides[0].elements.push(Element::Text(text_box));
    }
    Presentation {
        items: vec![first, second],
    }
}

fn texts(slide: &Slide) -> Vec<String> {
    slide
        .text_boxes()
        .map(|text_box| text_box.text.clone())
        .collect()
}

#[test]
fn the_preview_shows_the_song_details_and_words_as_the_display_does() {
    let (shown, _) = shown_on_display(&two_songs(), 1, None, Some(7)).expect("live slide");
    assert_eq!(
        texts(&shown),
        ["Two", "John Newton\nCCLI License # 7", "Three"]
    );
    assert!(shown_on_display(&two_songs(), 3, None, None).is_none());
}
