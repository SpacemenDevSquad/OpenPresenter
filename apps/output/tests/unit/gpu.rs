use crate::gpu::badge::{Corner, badge_pixels};
use crate::gpu::composer::to_clip;

#[test]
fn badges_sit_in_their_corners() {
    assert_eq!(
        badge_pixels(Corner::TopRight, 40, 30, (1000, 500)),
        [948.0, 12.0, 988.0, 42.0]
    );
    let [left, top, right, bottom] = to_clip(
        badge_pixels(Corner::TopLeft, 100, 20, (1000, 500)),
        (1000, 500),
    );
    assert!(left > -1.0 && left < -0.95);
    assert!(top < 1.0 && top > 0.9);
    assert!(
        (right - left - 0.2).abs() < 1e-6,
        "100 of 1000 px = 0.2 clip units"
    );
    assert!(
        (top - bottom - 0.08).abs() < 1e-6,
        "20 of 500 px = 0.08 clip units"
    );
}
