use super::BarPress;
use std::time::{Duration, Instant};

#[test]
fn a_click_never_moves_the_window() {
    let mut bar = BarPress::default();
    assert!(!bar.pointer_moved(400.0, 20.0));
    assert!(!bar.pressed(Instant::now()));
    assert!(!bar.pointer_moved(402.0, 21.0), "a shaky click");
    assert!(bar.released(), "the bar's own release");
    assert!(!bar.pointer_moved(500.0, 20.0), "after letting go");
}

#[test]
fn a_drag_moves_the_window_once() {
    let mut bar = BarPress::default();
    let now = Instant::now();
    bar.pointer_moved(400.0, 20.0);
    bar.pressed(now);
    assert!(bar.pointer_moved(405.0, 20.0));
    assert!(!bar.pointer_moved(450.0, 20.0), "the system has it now");
    let soon = now + Duration::from_millis(200);
    assert!(!bar.pressed(soon), "a drag isn't half a double-click");
}

#[test]
fn two_quick_presses_are_a_double_click() {
    let mut bar = BarPress::default();
    let now = Instant::now();
    assert!(!bar.pressed(now));
    bar.released();
    assert!(bar.pressed(now + Duration::from_millis(200)));
    assert!(!bar.pointer_moved(50.0, 0.0), "it doesn't move the window");
    assert!(bar.released());
    assert!(!bar.pressed(now + Duration::from_millis(400)), "a third");
    bar.released();
    assert!(!bar.pressed(now + Duration::from_secs(2)), "too late");
}

#[test]
fn a_press_elsewhere_is_not_the_bars() {
    assert!(!BarPress::default().released());
}
