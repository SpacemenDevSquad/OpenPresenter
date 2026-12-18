use super::*;

#[test]
fn one_line_per_interval_and_a_count_of_the_rest() {
    let start = Instant::now();
    let mut throttle = LogThrottle::new(Duration::from_secs(60));
    assert_eq!(throttle.allow(start), Some(0));
    for second in 1..=3 {
        assert_eq!(throttle.allow(start + Duration::from_secs(second)), None);
    }
    assert_eq!(throttle.allow(start + Duration::from_secs(60)), Some(3));
    assert_eq!(throttle.allow(start + Duration::from_secs(61)), None);
}
