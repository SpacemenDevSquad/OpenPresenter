use crate::renderer::SlideRenderer;
use crate::test_support::SIZE;
use crate::text::carets::TextGeometry;
use model::{TextBox, VerticalAlignment};

fn geometry(text: &str, change: impl FnOnce(&mut TextBox)) -> (TextBox, TextGeometry) {
    let mut text_box = TextBox::filling(SIZE, text);
    text_box.style.font_size = 100;
    change(&mut text_box);
    let geometry = SlideRenderer::new().text_geometry(&text_box);
    (text_box, geometry)
}

#[test]
fn carets_cover_every_character_on_each_line() {
    let (text_box, geometry) = geometry("Hello\nWorld", |_| {});
    assert_eq!(geometry.lines.len(), 2);
    let first = &geometry.lines[0];
    assert_eq!(first.carets.first().map(|caret| caret.offset), Some(0));
    assert_eq!(first.carets.last().map(|caret| caret.offset), Some(5));
    let second = &geometry.lines[1];
    assert_eq!(second.carets.first().map(|caret| caret.offset), Some(6));
    assert_eq!(
        second.carets.last().map(|caret| caret.offset),
        Some(text_box.text.len())
    );
    assert!(second.top >= first.top + first.height - 1.0);
    // Carets run left to right, inside the box.
    for line in &geometry.lines {
        assert!(line.carets.windows(2).all(|pair| pair[0].x <= pair[1].x));
        let frame = text_box.frame;
        assert!(line.carets.iter().all(|caret| {
            caret.x >= frame.x as f32 - 1.0
                && caret.x <= (frame.x + frame.width as i32) as f32 + 1.0
        }));
    }
}

#[test]
fn up_down_clicks_and_selections_follow_the_drawn_lines() {
    let (_, geometry) = geometry("Hello\nWorld", |_| {});
    // Down from "He|llo" lands near the same spot in "World".
    let below = geometry.vertical(2, 1).expect("a line below");
    assert!((7..=9).contains(&below), "{below}");
    assert_eq!(
        geometry.vertical(2, -1),
        None,
        "nothing above the first line"
    );
    // A click on the second line's left part.
    let line = &geometry.lines[1];
    let hit = geometry
        .hit(line.carets[1].x, line.top + line.height / 2.0)
        .expect("hits");
    assert_eq!(hit, 7);
    // Anywhere on a letter is that letter, its right half too; beside
    // the line, its first or last letter.
    let middle = line.top + line.height / 2.0;
    let (left, right) = (line.carets[1].x, line.carets[2].x);
    for along in [0.05, 0.5, 0.95] {
        let x = left + (right - left) * along;
        assert_eq!(geometry.character_at(x, middle), Some(7), "{along}");
    }
    assert_eq!(geometry.character_at(0.0, middle), Some(6));
    assert_eq!(geometry.character_at(1.0e6, middle), Some(10));
    assert_eq!(geometry.line_ends(8), Some((6, 11)));
    // A selection across the line break covers both lines.
    assert_eq!(geometry.selection(3, 8).len(), 2);
    assert!(geometry.selection(4, 4).is_empty());
}

#[test]
fn capitals_map_back_to_the_typed_text() {
    // "ß" (2 bytes) is drawn as "SS".
    let (text_box, geometry) = geometry("aß", |text_box| text_box.style.all_caps = true);
    let offsets: Vec<usize> = geometry.lines[0]
        .carets
        .iter()
        .map(|caret| caret.offset)
        .collect();
    assert_eq!(offsets.first(), Some(&0));
    assert_eq!(offsets.last(), Some(&text_box.text.len()));
    assert!(
        offsets
            .iter()
            .all(|offset| text_box.text.is_char_boundary(*offset))
    );
}

#[test]
fn the_caret_follows_vertical_alignment() {
    let (top_box, top) = geometry("Hi", |text_box| {
        text_box.style.vertical_alignment = VerticalAlignment::Top;
    });
    let (_, middle) = geometry("Hi", |_| {});
    let top_line = top.caret(0).expect("a caret").1;
    assert!((top_line - top_box.frame.y as f32).abs() < 1.0);
    assert!(middle.caret(0).expect("a caret").1 > top_line);
}
