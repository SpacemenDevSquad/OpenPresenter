use crate::controller::editor::deck_settings::{parse_count, stepped_fade};

#[test]
fn number_fields_step_and_parse() {
    assert_eq!(stepped_fade(500, 1), 600);
    assert_eq!(stepped_fade(500, -1), 400);
    assert_eq!(stepped_fade(540, 1), 600, "from the nearest tenth");
    assert_eq!(stepped_fade(0, -1), 0);
    assert_eq!(stepped_fade(model::MAX_FADE_MS, 1), model::MAX_FADE_MS);
    assert_eq!(parse_count(" 12 "), Some(12));
    assert_eq!(parse_count("-3"), None);
    assert_eq!(parse_count(""), None, "empty: Multiple, nothing typed");
}
