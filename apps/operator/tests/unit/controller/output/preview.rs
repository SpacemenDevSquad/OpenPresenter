use super::backdrop_of;
use crate::ui::{AppWindow, Theme};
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
