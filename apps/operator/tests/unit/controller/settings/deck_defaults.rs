use crate::controller::settings::deck_defaults::{
    engine_choices, engine_named, format_seconds, parse_seconds, parse_size, preset_index,
};
use model::{MAX_FADE_MS, SlideSize};

#[test]
fn sizes_are_read_from_settings_text() {
    assert_eq!(parse_size("1440x1080"), Some(SlideSize::STANDARD));
    assert_eq!(parse_size(" 1920 x 1200 "), Some(SlideSize::WIDE));
    assert_eq!(parse_size("0x1080"), None);
    assert_eq!(parse_size("wide"), None);
    assert_eq!(preset_index(SlideSize::STANDARD), 2);
    assert_eq!(
        preset_index(SlideSize {
            width: 1,
            height: 1
        }),
        -1
    );
}

#[test]
fn typed_fade_times_are_tenths_of_a_second_within_limits() {
    assert_eq!(parse_seconds("0.5"), Some(500));
    assert_eq!(parse_seconds(" 1,5 "), Some(1500));
    assert_eq!(parse_seconds("2 s"), Some(2000));
    assert_eq!(parse_seconds("0.34"), Some(300));
    assert_eq!(parse_seconds("-1"), Some(0));
    assert_eq!(parse_seconds("99"), Some(MAX_FADE_MS));
    assert_eq!(parse_seconds("fast"), None);
    assert_eq!(parse_seconds(""), None);
    assert_eq!(parse_seconds("NaN"), None);
}

#[test]
fn fade_times_are_shown_in_seconds() {
    assert_eq!(format_seconds(500), "0.5");
    assert_eq!(format_seconds(2000), "2");
    assert_eq!(format_seconds(0), "0");
    assert_eq!(format_seconds(1500), "1.5");
}

#[test]
fn only_installed_apps_are_shown_and_no_target_without_any() {
    use import_pptx::Engine::{LibreOffice, PowerPoint};
    // Both: the preferred one.
    assert_eq!(
        engine_choices((true, true), LibreOffice),
        (vec!["PowerPoint", "LibreOffice"], 1)
    );
    assert_eq!(engine_choices((true, true), PowerPoint).1, 0);
    // The preferred one isn't installed: the other is shown.
    assert_eq!(engine_choices((true, false), LibreOffice).1, 0);
    assert_eq!(engine_choices((false, true), PowerPoint).1, 1);
    // Neither: "No target".
    assert_eq!(
        engine_choices((false, false), PowerPoint),
        (vec!["No target", "PowerPoint", "LibreOffice"], 0)
    );
    // By name: the same whichever list showed them.
    for installed in [(true, true), (true, false), (false, true), (false, false)] {
        let (choices, _) = engine_choices(installed, PowerPoint);
        let apps: Vec<_> = choices
            .iter()
            .filter_map(|name| engine_named(name))
            .collect();
        assert_eq!(apps, [PowerPoint, LibreOffice], "{installed:?}");
    }
    assert_eq!(engine_named("No target"), None, "No target isn't an app");
}
