use crate::controller::settings::saving::{MAX_SECONDS, MIN_SECONDS, clamp_seconds};

#[test]
fn seconds_stay_sensible() {
    assert_eq!(clamp_seconds(15), 15);
    assert_eq!(clamp_seconds(0), MIN_SECONDS);
    assert_eq!(clamp_seconds(1_000_000), MAX_SECONDS);
}
