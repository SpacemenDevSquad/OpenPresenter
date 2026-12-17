use crate::app::pointer::hits;

#[test]
fn the_close_button_hit_test() {
    let rect = [900.0, 12.0, 988.0, 60.0];
    assert!(hits(rect, (950.0, 30.0)));
    assert!(hits(rect, (900.0, 12.0)), "edges count");
    assert!(!hits(rect, (899.0, 30.0)));
    assert!(!hits(rect, (950.0, 61.0)));
}
