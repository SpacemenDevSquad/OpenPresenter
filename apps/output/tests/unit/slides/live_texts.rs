use crate::slides::live_texts::{LiveTexts, clock_text, shows_clock};
use model::{Clock, Color, Element, Slide, SlideSize, TextBox, TextSource};

fn with_source(source: TextSource) -> Slide {
    let mut slide = Slide::default();
    let mut text_box = TextBox::filling(SlideSize::default(), "0:00");
    text_box.text_source = Some(source);
    slide.elements.push(Element::Text(text_box));
    slide
}

fn texts(slide: &Slide) -> Vec<String> {
    slide
        .text_boxes()
        .map(|text_box| text_box.text.clone())
        .collect()
}

#[test]
fn the_time_shows_in_the_chosen_zone_and_format() {
    // 14:05:09 in London, in summer (an hour ahead of UTC).
    let now: jiff::Timestamp = "2026-07-01T13:05:09Z".parse().expect("a time");
    let london = |twenty_four_hours, seconds| Clock {
        zone: Some("Europe/London".into()),
        twenty_four_hours,
        seconds,
    };
    assert_eq!(clock_text(&london(false, false), now), "2:05 PM");
    assert_eq!(clock_text(&london(false, true), now), "2:05:09 PM");
    assert_eq!(clock_text(&london(true, false), now), "14:05");
    assert_eq!(clock_text(&london(true, true), now), "14:05:09");
    let tokyo = Clock {
        zone: Some("Asia/Tokyo".into()),
        twenty_four_hours: true,
        seconds: false,
    };
    assert_eq!(clock_text(&tokyo, now), "22:05");
    // An unknown zone: this computer's time, not nothing.
    let unknown = Clock {
        zone: Some("Nowhere/Atlantis".into()),
        ..Clock::default()
    };
    assert!(!clock_text(&unknown, now).is_empty());
}

#[test]
fn a_timer_shows_what_was_sent_and_its_overtime_color_past_zero() {
    let red = Color::from_hex("#FF0000").expect("a color");
    let slide = with_source(TextSource::Timer {
        timer: Some(4),
        overtime_color: Some(red),
    });
    let now = jiff::Timestamp::now();
    let mut live = LiveTexts::default();
    assert_eq!(texts(&live.apply_to(&slide, now).expect("a timer")), [""]);
    assert!(live.set_timers(vec![protocol::TimerText {
        timer: 4,
        text: "0:05".into(),
        overtime: false,
    }]));
    let shown = live.apply_to(&slide, now).expect("a timer");
    assert_eq!(texts(&shown), ["0:05"]);
    let color = |slide: &Slide| {
        slide
            .text_boxes()
            .next()
            .map(|text_box| text_box.style.color)
    };
    assert_eq!(color(&shown), color(&slide), "not past zero yet");
    live.set_timers(vec![protocol::TimerText {
        timer: 4,
        text: "-0:03".into(),
        overtime: true,
    }]);
    let shown = live.apply_to(&slide, now).expect("a timer");
    assert_eq!(color(&shown), Some(red));
    assert!(
        shown
            .text_boxes()
            .all(|text_box| text_box.text_source.is_none())
    );
    assert!(
        !live.set_timers(vec![protocol::TimerText {
            timer: 4,
            text: "-0:03".into(),
            overtime: true,
        }]),
        "the same again"
    );
}

#[test]
fn slides_without_timers_or_clocks_are_left_alone() {
    let live = LiveTexts::default();
    let plain = Slide::from_text("Words", SlideSize::default());
    assert_eq!(live.apply_to(&plain, jiff::Timestamp::now()), None);
    assert!(!shows_clock(&plain));
    assert!(shows_clock(&with_source(TextSource::CurrentTime(
        Clock::default()
    ))));
}
