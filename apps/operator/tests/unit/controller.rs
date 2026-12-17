use crate::controller::output::displays::describe;
use protocol::DisplayInfo;

fn display(label: &str) -> DisplayInfo {
    DisplayInfo {
        label: label.into(),
        width: 1920,
        height: 1080,
        refresh_hz: Some(60),
        primary: false,
        connected: true,
        added: false,
        on_trial: false,
        has_output: false,
        capture: None,
    }
}

#[test]
fn display_details() {
    assert_eq!(describe(&display("TV")), "1920×1080, 60 Hz");
    let main = DisplayInfo {
        primary: true,
        refresh_hz: None,
        ..display("Built-in")
    };
    assert_eq!(describe(&main), "1920×1080, main display");
    let gone = DisplayInfo {
        connected: false,
        ..display("Hall TV")
    };
    assert_eq!(
        describe(&gone),
        "The output returns when it's plugged back in"
    );
}
