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
