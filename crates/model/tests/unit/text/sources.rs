use crate::elements::element::Element;
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::text::text_box::{TextBox, TextSource};

fn sourced(source: TextSource) -> Element {
    let mut text_box = TextBox::filling(SlideSize::default(), "Next slide");
    text_box.text_source = Some(source);
    Element::Text(text_box)
}

#[test]
fn a_slides_own_box_shows_the_next_slides_words() {
    let size = SlideSize::default();
    let mut slides: Vec<Slide> = ["One", "Two", "Three"]
        .iter()
        .map(|text| Slide::from_text(*text, size))
        .collect();
    slides[0].elements.push(sourced(TextSource::NextSlide));
    assert!(slides[0].has_text_sources());
    assert!(!slides[1].has_text_sources());
    assert_eq!(
        slides[1].with_text_sources(&slides, 1, ""),
        None,
        "as it is"
    );
    let shown = slides[0]
        .with_text_sources(&slides, 0, "")
        .expect("has a source");
    let texts: Vec<&str> = shown
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["One", "Two"]);
    assert!(!shown.has_text_sources());
}

#[test]
fn a_box_showing_other_text_is_left_out_of_its_slides_words() {
    let size = SlideSize::default();
    let mut slides = vec![Slide::from_text("Words", size)];
    // Its placeholder isn't the slide's words.
    slides[0].elements.push(sourced(TextSource::CurrentSlide));
    let shown = slides[0]
        .with_text_sources(&slides, 0, "")
        .expect("has a source");
    let texts: Vec<&str> = shown
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["Words", "Words"]);
}

#[test]
fn timers_and_clocks_are_not_a_slides_words() {
    use crate::text::text_box::Clock;
    let size = SlideSize::default();
    let mut slides = vec![Slide::from_text("Words", size)];
    slides[0]
        .elements
        .push(sourced(TextSource::CurrentTime(Clock::default())));
    // Filled in by the output engine, not from slides.
    assert!(!slides[0].has_text_sources());
    assert_eq!(slides[0].with_text_sources(&slides, 0, ""), None);
    let clock = |twenty_four_hours, seconds| {
        TextSource::CurrentTime(Clock {
            zone: None,
            twenty_four_hours,
            seconds,
        })
        .placeholder()
    };
    assert_eq!(clock(false, false), "12:00 PM");
    assert_eq!(clock(true, true), "12:00:00");
}

#[test]
fn a_song_info_box_shows_the_song_details_it_is_given() {
    let size = SlideSize::default();
    let mut slides = vec![Slide::from_text("Words", size)];
    slides[0].elements.push(sourced(TextSource::SongInfo));
    assert!(slides[0].has_text_sources(), "it follows the live slide");
    let shown = slides[0]
        .with_text_sources(&slides, 0, "John Newton\n© Public Domain")
        .expect("has a source");
    let texts: Vec<&str> = shown
        .text_boxes()
        .map(|text_box| text_box.text.as_str())
        .collect();
    assert_eq!(texts, ["Words", "John Newton\n© Public Domain"]);
}
