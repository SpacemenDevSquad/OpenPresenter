use crate::displays::ring::{Edge, edge_rect};

#[test]
fn strips_hug_each_edge() {
    let position = (-1024, 0);
    let size = (1024, 768);
    assert_eq!(
        edge_rect(Edge::Top, position, size, 10),
        (-1024, 0, 1024, 10)
    );
    assert_eq!(
        edge_rect(Edge::Bottom, position, size, 10),
        (-1024, 758, 1024, 10)
    );
    assert_eq!(
        edge_rect(Edge::Left, position, size, 10),
        (-1024, 0, 10, 768)
    );
    assert_eq!(
        edge_rect(Edge::Right, position, size, 10),
        (-10, 0, 10, 768)
    );
}

#[test]
fn a_tiny_display_is_not_overrun() {
    assert_eq!(edge_rect(Edge::Right, (0, 0), (4, 4), 10), (0, 0, 4, 4));
}

#[test]
fn a_part_of_a_display_is_measured_in_its_pixels() {
    use crate::displays::ring::{WHOLE, area_rect};
    assert_eq!(
        area_rect((-1920, 0), (1920, 1080), WHOLE),
        ((-1920, 0), (1920, 1080))
    );
    // The bottom-right of a 2×2 split.
    assert_eq!(
        area_rect((100, 50), (3840, 2160), [0.5, 0.5, 0.5, 0.5]),
        ((2020, 1130), (1920, 1080))
    );
    // A third: the parts meet without a gap.
    let (first, size) = area_rect((0, 0), (1000, 300), [0.0, 0.0, 1.0 / 3.0, 1.0]);
    let (second, _) = area_rect((0, 0), (1000, 300), [1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0]);
    assert_eq!(first.0 + size.0 as i32, second.0);
}
