use crate::slides::show::Show;
use protocol::{Command, LiveState};

fn display_black(display: &str, on: bool) -> Command {
    Command::SetDisplayBlack {
        display: display.into(),
        on,
    }
}

#[test]
fn one_display_can_be_blacked_out_and_back() {
    let mut show = loaded(3);
    show.apply(&Command::GoToSlide { index: 0 });
    assert!(show.apply(&display_black("Front", true)));
    assert!(show.display_black("Front"));
    assert!(
        !show.display_black("Back"),
        "the others still show the slide"
    );
    assert!(!show.apply(&display_black("Front", true)), "already black");
    assert!(show.apply(&display_black("Front", false)));
    assert!(!show.display_black("Front"));
    // Black everywhere, then one display brought back.
    show.apply(&Command::SetBlack { on: true });
    show.apply(&display_black("Front", false));
    assert!(!show.display_black("Front"));
    assert!(show.display_black("Back"));
    // Moving to a slide turns all black off, as before.
    show.apply(&display_black("Back", true));
    show.apply(&Command::Next);
    assert!(!show.display_black("Back"));
}

fn loaded(count: usize) -> Show {
    let mut show = Show::default();
    show.load(vec![true; count]);
    show
}

/// Slides 1 and 3 of 5 are disabled.
fn with_disabled() -> Show {
    let mut show = Show::default();
    show.load(vec![true, false, true, false, true]);
    show
}

#[test]
fn next_and_previous_skip_disabled_slides() {
    let mut show = with_disabled();
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(0));
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(2));
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(4));
    assert!(
        !show.apply(&Command::Next),
        "the last slide that can go live"
    );
    show.apply(&Command::Previous);
    assert_eq!(show.live().slide, Some(2));
}

#[test]
fn disabled_slides_cant_be_gone_to() {
    let mut show = with_disabled();
    assert!(!show.apply(&Command::GoToSlide { index: 1 }));
    assert_eq!(show.live().slide, None);
    // Nothing before the first slide that can go live.
    let mut show = Show::default();
    show.load(vec![false, true]);
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(1));
    assert!(!show.apply(&Command::Previous));
}

#[test]
fn a_live_slide_that_gets_disabled_stays_on_screen() {
    let mut show = loaded(3);
    show.apply(&Command::GoToSlide { index: 1 });
    show.update(vec![true, false, true]);
    assert_eq!(show.live().slide, Some(1));
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(2));
    assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [2, 0]);
}

#[test]
fn nothing_is_live_after_loading() {
    let show = loaded(3);
    assert_eq!(show.live(), LiveState::default());
    assert_eq!(show.live().visible_slide(), None);
}

#[test]
fn next_starts_at_the_first_slide_and_stops_at_the_last() {
    let mut show = loaded(2);
    assert!(show.apply(&Command::Next));
    assert_eq!(show.live().slide, Some(0));
    show.apply(&Command::Next);
    assert_eq!(show.live().slide, Some(1));
    assert!(!show.apply(&Command::Next), "already on the last slide");
    assert_eq!(show.live().slide, Some(1));
}

#[test]
fn previous_stops_at_the_first_slide_and_needs_a_live_slide() {
    let mut show = loaded(3);
    assert!(!show.apply(&Command::Previous));
    show.apply(&Command::GoToSlide { index: 1 });
    show.apply(&Command::Previous);
    assert_eq!(show.live().slide, Some(0));
    assert!(!show.apply(&Command::Previous));
}

#[test]
fn go_to_ignores_slides_that_dont_exist() {
    let mut show = loaded(2);
    assert!(!show.apply(&Command::GoToSlide { index: 5 }));
    assert!(show.apply(&Command::GoToSlide { index: 1 }));
    assert_eq!(show.live().visible_slide(), Some(1));
}

#[test]
fn choosing_a_slide_turns_clear_and_black_off() {
    let mut show = loaded(3);
    show.apply(&Command::GoToSlide { index: 0 });
    show.apply(&Command::SetBlack { on: true });
    show.apply(&Command::SetClear { on: true });
    assert_eq!(show.live().visible_slide(), None);
    show.apply(&Command::Next);
    assert_eq!(
        show.live(),
        LiveState {
            slide: Some(1),
            clear: false,
            black: false
        }
    );
}

#[test]
fn set_commands_are_safe_to_repeat() {
    let mut show = loaded(1);
    assert!(show.apply(&Command::SetBlack { on: true }));
    assert!(!show.apply(&Command::SetBlack { on: true }));
    assert!(show.apply(&Command::SetBlack { on: false }));
}

#[test]
fn black_survives_loading_a_new_presentation() {
    let mut show = loaded(3);
    show.apply(&Command::GoToSlide { index: 2 });
    show.apply(&Command::SetBlack { on: true });
    show.load(vec![true; 5]);
    assert_eq!(
        show.live(),
        LiveState {
            slide: None,
            clear: false,
            black: true
        }
    );
}

#[test]
fn updating_keeps_the_live_slide_if_it_still_exists() {
    let mut show = loaded(3);
    show.apply(&Command::GoToSlide { index: 2 });
    show.apply(&Command::SetClear { on: true });
    show.update(vec![true; 5]);
    assert_eq!(
        show.live(),
        LiveState {
            slide: Some(2),
            clear: true,
            black: false
        }
    );
    show.update(vec![true; 2]);
    assert_eq!(show.live().slide, None, "slide 2 no longer exists");
}

#[test]
fn an_empty_presentation_ignores_navigation() {
    let mut show = loaded(0);
    assert!(!show.apply(&Command::Next));
    assert!(!show.apply(&Command::GoToSlide { index: 0 }));
    assert_eq!(show.slides_to_prepare().count(), 0);
}

#[test]
fn prepares_the_first_slides_before_anything_is_live() {
    let mut show = loaded(3);
    assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [0, 1]);
    show.apply(&Command::GoToSlide { index: 1 });
    assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [1, 2, 0]);
    show.apply(&Command::Next);
    assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [2, 1]);
}
