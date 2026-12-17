use crate::events::LiveState;

#[test]
fn visible_slide_respects_clear_and_black() {
    let live = LiveState {
        slide: Some(1),
        clear: false,
        black: false,
    };
    assert_eq!(live.visible_slide(), Some(1));
    assert_eq!(
        LiveState {
            clear: true,
            ..live
        }
        .visible_slide(),
        None
    );
    assert_eq!(
        LiveState {
            black: true,
            ..live
        }
        .visible_slide(),
        None
    );
    assert_eq!(LiveState::default().visible_slide(), None);
}
