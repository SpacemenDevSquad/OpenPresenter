use crate::renderer::SlideRenderer;
use crate::shapes::line::line_commands;
use crate::test_support::{HEIGHT, SIZE, encode_png, ink, lit, pixel, render_slide};
use model::{Color, Element, Line, LinePoint, Slide, StrokeStyle};

/// A line through `points`.
fn line(points: &[(i32, i32)], change: impl FnOnce(&mut Line)) -> Line {
    let mut line = Line::new_on(SIZE);
    let points: Vec<LinePoint> = points.iter().map(|&(x, y)| LinePoint { x, y }).collect();
    line.set_points(&points);
    change(&mut line);
    line
}

fn slide(lines: Vec<Line>) -> Slide {
    Slide {
        elements: lines.into_iter().map(Element::Line).collect(),
        ..Slide::default()
    }
}

#[test]
fn a_line_goes_from_its_start_to_its_end() {
    let image = render_slide(&slide(vec![line(&[(400, 200), (1200, 200)], |line| {
        line.stroke_width = 16;
    })]));
    // A quarter of the slide's size.
    assert!(lit(&image).all(|(x, y)| (100..=300).contains(&x) && (48..52).contains(&y)));
    assert_eq!(pixel(&image, 200, 50), [255; 4]);
}

#[test]
fn a_dragged_point_is_on_the_curve() {
    let image = render_slide(&slide(vec![line(
        &[(400, 200), (800, 800), (1200, 200)],
        |_| {},
    )]));
    assert!(pixel(&image, 200, 199)[0] > 200);
    assert!(
        lit(&image).all(|(_, y)| y <= 202),
        "nothing past the lowest point"
    );
}

#[test]
fn an_arrowhead_is_solid_and_ends_in_a_point() {
    let arrow = |start, end| {
        render_slide(&slide(vec![line(&[(400, 400), (1200, 400)], |line| {
            line.stroke_width = 24;
            line.start_arrow = start;
            line.end_arrow = end;
        })]))
    };
    let (none, end, both) = (arrow(false, false), arrow(false, true), arrow(true, true));
    assert!(ink(&none) < ink(&end) && ink(&end) < ink(&both));
    // 108 slide pixels long: from x 273 to 300 in the image.
    for x in 100..297 {
        assert_eq!(pixel(&end, x, 100), [255; 4], "no hole at {x}");
    }
    let tall = |x| (0..HEIGHT).filter(|&y| pixel(&end, x, y)[0] > 128).count();
    assert!(tall(275) > 18, "wide at the base: {}", tall(275));
    assert!(tall(298) <= 3, "narrow at the tip: {}", tall(298));
}

#[test]
fn every_turn_keeps_the_arrowhead_whole() {
    for (x, y) in [
        (300, 0),
        (200, 200),
        (0, 300),
        (-200, 200),
        (-300, 0),
        (0, -300),
    ] {
        let image = render_slide(&slide(vec![line(
            &[(960, 540), (960 + x, 540 + y)],
            |line| {
                line.stroke_width = 24;
                line.end_arrow = true;
            },
        )]));
        for part in 1..18 {
            let (x, y) = (240 + x * part / 80, 135 + y * part / 80);
            assert_eq!(pixel(&image, x as u32, y as u32), [255; 4], "{part}");
        }
    }
}

#[test]
fn a_line_without_length_or_color_is_no_trouble() {
    let mut dot = line(&[(500, 500), (500, 500)], |line| line.end_arrow = true);
    render_slide(&slide(vec![dot.clone()]));
    dot.stroke_color = Color::transparent();
    assert_eq!(line_commands(&dot), "");
}

/// The editor moves a picture of the line alone: nothing may be cut off.
#[test]
fn the_picture_of_a_line_alone_holds_all_of_it() {
    let line = line(
        &[(400, 200), (500, 900), (1500, 250), (1400, 600)],
        |line| {
            line.stroke_width = 20;
            line.end_arrow = true;
            line.start_arrow = true;
        },
    );
    let whole = ink(&render_slide(&slide(vec![line.clone()])));
    let element = Element::Line(line);
    let around = 2 * element.overhang();
    let (width, height) = (
        (element.frame().width + around) / 4,
        (element.frame().height + around) / 4,
    );
    let alone = SlideRenderer::new()
        .render_whole_element(&element, width, height)
        .expect("draws");
    let edge = |x, y| pixel(&alone, x, y)[3];
    assert!((0..width).all(|x| edge(x, 0) == 0 && edge(x, height - 1) == 0));
    assert!((0..height).all(|y| edge(0, y) == 0 && edge(width - 1, y) == 0));
    let difference = whole.abs_diff(ink(&alone)) as f64 / whole as f64;
    assert!(difference < 0.02, "{difference}");
}

#[test]
fn snapshot_lines() {
    let lines = vec![
        line(&[(100, 100), (900, 100)], |line| line.end_arrow = true),
        line(&[(100, 250), (500, 450), (900, 250)], |line| {
            line.stroke_style = StrokeStyle::Dashed;
            line.stroke_width = 14;
            line.stroke_color = Color::rgb(0x3B, 0x6B, 0xFF);
            line.start_arrow = true;
            line.end_arrow = true;
        }),
        line(
            &[(1100, 100), (1300, 700), (1600, 150), (1800, 800)],
            |line| {
                line.stroke_width = 20;
                line.end_arrow = true;
                line.stroke_color = Color::rgba(0xFF, 0x80, 0x40, 0xB0);
            },
        ),
        line(&[(100, 950), (500, 600), (900, 950)], |line| {
            line.stroke_style = StrokeStyle::Dotted;
            line.stroke_width = 16;
        }),
        line(&[(1100, 1000), (1800, 900)], |line| line.stroke_width = 2),
    ];
    insta::assert_binary_snapshot!(".png", encode_png(&render_slide(&slide(lines))));
}
