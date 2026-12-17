use crate::{Element, Line, LinePoint, Slide, SlideSize};

fn points(places: &[(i32, i32)]) -> Vec<LinePoint> {
    places.iter().map(|&(x, y)| LinePoint { x, y }).collect()
}

fn line(places: &[(i32, i32)]) -> Line {
    let mut line = Line::new_on(SlideSize::WIDESCREEN);
    line.set_points(&points(places));
    line
}

#[test]
fn the_frame_is_the_box_around_the_points() {
    let mut line = line(&[(500, 300), (100, 100), (300, 700)]);
    let frame = line.frame;
    assert_eq!((frame.x, frame.y), (100, 100));
    assert_eq!((frame.width, frame.height), (400, 600));
    // Moving the frame moves the line.
    line.frame.x += 50;
    assert_eq!(line.points(), points(&[(550, 300), (150, 100), (350, 700)]));
}

#[test]
fn a_new_point_goes_on_the_line_where_it_was_clicked() {
    let mut line = line(&[(0, 100), (800, 100)]);
    assert_eq!(line.add_point(LinePoint { x: 300, y: 104 }), 1);
    assert_eq!(line.points(), points(&[(0, 100), (300, 100), (800, 100)]));
    line.add_point(LinePoint { x: 600, y: 97 });
    assert_eq!(
        line.points(),
        points(&[(0, 100), (300, 100), (600, 100), (800, 100)])
    );
}

#[test]
fn any_points_can_be_removed_while_two_are_left() {
    let mut line = line(&[(0, 0), (300, 500), (500, 100), (800, 0)]);
    // The next point along becomes the start.
    assert!(line.remove_points(&[0, 2]));
    assert_eq!(line.points(), points(&[(300, 500), (800, 0)]));
    assert_eq!((line.frame.x, line.frame.width), (300, 500));
    assert!(!line.remove_points(&[1]), "a line needs two");
    assert_eq!(line.points().len(), 2);
}

#[test]
fn the_curve_goes_through_every_point_without_corners() {
    let places = [(0, 0), (300, 500), (700, 100), (900, 600)];
    let curve = line(&places).curve(50);
    for (index, &(x, y)) in places.iter().enumerate() {
        let on_curve = curve[index * 50];
        assert!((on_curve.0 - x as f32).abs() < 0.1 && (on_curve.1 - y as f32).abs() < 0.1);
    }
    let turns = curve.windows(3).map(|three| {
        let before = (three[1].1 - three[0].1).atan2(three[1].0 - three[0].0);
        let after = (three[2].1 - three[1].1).atan2(three[2].0 - three[1].0);
        (after - before).sin().abs()
    });
    assert!(turns.fold(0.0, f32::max) < 0.3);
    assert_eq!(line(&places[..2]).curve(50).len(), 2, "straight");
}

/// A box dragged in the corner a slanted line doesn't reach selects nothing.
#[test]
fn a_line_is_touched_only_where_it_is() {
    let line = line(&[(0, 0), (1000, 1000)]);
    assert!(!line.touches((700, 100, 900, 300)));
    assert!(line.touches((450, 400, 550, 600)));
    assert!(line.touches((-10, -10, 2000, 2000)));
}

#[test]
fn a_line_follows_the_slides_size() {
    let mut slide = Slide::default();
    slide
        .elements
        .push(Element::Line(line(&[(0, 0), (960, 540), (1920, 1080)])));
    let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
    let Element::Line(line) = &scaled.elements[0] else {
        panic!("still a line");
    };
    assert_eq!(line.points(), points(&[(0, 0), (720, 540), (1440, 1080)]));
    assert_eq!(line.stroke_width, 6);
}
