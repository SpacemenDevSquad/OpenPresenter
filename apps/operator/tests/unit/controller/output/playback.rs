use super::clock;

#[test]
fn times_read_like_a_clock() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(5_900), "0:05");
    assert_eq!(clock(750_000), "12:30");
    assert_eq!(clock(3_723_000), "1:02:03");
}
