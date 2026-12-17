use crate::controller::editor::layers::{Reorder, first_words, reorder_elements};
use model::{Element, Rectangle, SlideSize};

#[test]
fn the_element_list_names_text_by_its_first_words() {
    assert_eq!(
        first_words("\n  Amazing grace  \nhow sweet"),
        Some("Amazing grace".into())
    );
    assert_eq!(first_words("   \n"), None);
    let long = "a".repeat(50);
    assert_eq!(first_words(&long), Some(format!("{}…", "a".repeat(40))));
}

fn rectangles(count: usize) -> Vec<Element> {
    (0..count)
        .map(|index| {
            let mut rectangle = Rectangle::new_on(SlideSize::default());
            rectangle.corner_radius = index as u32;
            Element::Rectangle(rectangle)
        })
        .collect()
}

fn order(elements: &[Element]) -> Vec<u32> {
    elements
        .iter()
        .map(|element| element.outline().corner_radius)
        .collect()
}

#[test]
fn several_elements_move_through_the_layers_together() {
    let mut elements = rectangles(5);
    assert_eq!(
        reorder_elements(&mut elements, &[1, 2], Reorder::ToFront),
        [3, 4]
    );
    assert_eq!(order(&elements), [0, 3, 4, 1, 2]);

    let mut elements = rectangles(5);
    assert_eq!(
        reorder_elements(&mut elements, &[1, 2], Reorder::Forward),
        [2, 3]
    );
    assert_eq!(order(&elements), [0, 3, 1, 2, 4]);

    let mut elements = rectangles(5);
    assert_eq!(
        reorder_elements(&mut elements, &[2, 3], Reorder::Backward),
        [1, 2]
    );
    assert_eq!(order(&elements), [0, 2, 3, 1, 4]);

    let mut elements = rectangles(5);
    assert_eq!(reorder_elements(&mut elements, &[3], Reorder::ToBack), [0]);
    assert_eq!(order(&elements), [3, 0, 1, 2, 4]);
}
