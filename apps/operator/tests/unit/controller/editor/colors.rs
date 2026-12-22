use crate::controller::editor::colors::{ColorTarget, to_slint_color};
use model::Color;

#[test]
fn colors_keep_their_opacity_for_the_ui() {
    let color = to_slint_color(Color::rgba(1, 2, 3, 4));
    assert_eq!(
        (color.red(), color.green(), color.blue(), color.alpha()),
        (1, 2, 3, 4)
    );
    assert_eq!(ColorTarget::from_index(2), Some(ColorTarget::Stroke));
    assert_eq!(ColorTarget::from_index(4), Some(ColorTarget::Shadow));
    assert_eq!(ColorTarget::from_index(5), Some(ColorTarget::Overtime));
    assert_eq!(ColorTarget::from_index(6), None);
}
