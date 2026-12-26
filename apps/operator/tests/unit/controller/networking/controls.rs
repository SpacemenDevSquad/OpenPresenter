use super::*;
use crate::controller::quick_timers::ListedTimer;
use model::{Item, Slide, SlideSize, Timer, TimerCount};

fn buttons(presentation: &Presentation, live: Option<usize>) -> (bool, bool) {
    let shown = slide_buttons(presentation, live);
    (shown.previous, shown.next)
}

#[test]
fn slide_buttons_go_only_where_there_is_a_slide() {
    let size = SlideSize::default();
    let deck = |slides: usize| Item::deck("Deck", size, vec![Slide::blank(size); slides]);
    let mut second = deck(2);
    second.slides[1].disabled = true;
    // Slides 0-1, a divider, then 2 and 3 (turned off).
    let presentation = Presentation {
        items: vec![
            deck(2),
            Item::divider("Sermon", model::Color::WHITE),
            second,
        ],
    };
    // Nothing live: Next starts at the first slide.
    assert_eq!(buttons(&presentation, None), (false, true));
    assert_eq!(buttons(&presentation, Some(0)), (false, true));
    assert_eq!(buttons(&presentation, Some(1)), (true, true));
    // The slide after 2 is turned off, so there is nowhere to go.
    assert_eq!(buttons(&presentation, Some(2)), (true, false));
    // No playlist, or only turned-off slides: neither goes anywhere.
    assert_eq!(buttons(&Presentation::default(), None), (false, false));
    let mut off = deck(1);
    off.slides[0].disabled = true;
    let only_off = Presentation { items: vec![off] };
    assert_eq!(buttons(&only_off, None), (false, false));
}

#[test]
fn a_remote_goes_to_a_slide_only_in_the_playlist_it_has() {
    let size = SlideSize::default();
    let open = Presentation {
        items: vec![Item::deck("Song", size, vec![Slide::blank(size); 3])],
    };
    let copy = open.clone();
    let asked = |offered, copy: Option<&Presentation>, slide| {
        remote_slide(offered, copy, &open, "ab", slide)
    };
    assert_eq!(asked(Some("ab"), Some(&copy), 2), Some(2));
    // Past the end, another playlist, or none saved: nothing.
    assert_eq!(asked(Some("ab"), Some(&copy), 3), None);
    assert_eq!(asked(Some("cd"), Some(&copy), 1), None);
    assert_eq!(asked(None, None, 1), None);
    // Edited since it was offered: its numbers may be another slide's.
    let mut edited = copy.clone();
    edited.items[0].slides.remove(0);
    assert_eq!(asked(Some("ab"), Some(&edited), 1), None);
}

#[test]
fn timers_are_sent_as_where_they_are_not_each_second() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let timer = |counts| Timer {
        name: "Doors".into(),
        counts,
        keep_counting: false,
    };
    let mut length = ListedTimer::new(1, timer(TimerCount::Length { seconds: 90 }));
    assert_eq!(timer_time(&length, now), TimerTime::Held(90_000));
    let zero = now + Duration::from_secs(30);
    length.state = State::Running(zero);
    assert_eq!(timer_time(&length, now), TimerTime::Running(zero));
    assert_eq!(
        timer_time(&length, now + Duration::from_secs(10)),
        TimerTime::Running(zero),
        "counting on changes nothing to send"
    );
    length.state = State::Held(-2_000);
    assert_eq!(timer_time(&length, now), TimerTime::Held(-2_000));
    let clock = ListedTimer::new(
        2,
        timer(TimerCount::UntilTime {
            hour: 22,
            minute: 30,
        }),
    );
    assert_eq!(timer_time(&clock, now), TimerTime::Until("10:30 PM".into()));
}

#[test]
fn every_symbol_has_its_own_name_for_the_web_remote() {
    let names: std::collections::HashSet<String> = MacroSymbol::ALL
        .iter()
        .map(|symbol| symbol_name(*symbol))
        .collect();
    assert_eq!(names.len(), MacroSymbol::ALL.len());
    assert!(
        names
            .iter()
            .all(|name| name.chars().all(|letter| letter.is_ascii_lowercase()))
    );
}
