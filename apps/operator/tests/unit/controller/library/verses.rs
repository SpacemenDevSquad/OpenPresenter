use crate::controller::library::verses::VerseSlide;
use crate::controller::library::verses::filling::{PassageVerse, fill};
use model::{Element, SlideSize};
use slide_render::SlideRenderer;

#[test]
fn verses_fill_slides_without_passing_the_line_count_or_losing_words() {
    let layout = VerseSlide::new(None, SlideSize::default()).expect("a lyrics slide");
    let verses: Vec<PassageVerse> = (1..=6)
        .map(|number| PassageVerse {
            number: number.to_string(),
            text: "The river ran by the hill, and the hill was green all year long.".into(),
        })
        .collect();
    let mut renderer = SlideRenderer::new();
    let pieces = fill(&verses, |text, spans| {
        layout
            .text_box_with(text, spans)
            .is_some_and(|text_box| renderer.text_geometry(&text_box).lines.len() <= layout.lines)
    });
    assert!(pieces.len() > 1, "six long verses need more than one slide");
    for piece in &pieces {
        let slide = layout.with(piece);
        let Some(Element::Text(text_box)) = slide.elements.get(layout.text_box) else {
            panic!("the slide has its box");
        };
        assert!(renderer.text_geometry(text_box).lines.len() <= layout.lines);
    }
    let words = |text: &str| text.split_whitespace().count();
    let kept: usize = pieces.iter().map(|piece| words(&piece.text)).sum();
    let given: usize = verses.iter().map(|verse| words(&verse.text)).sum();
    assert_eq!(kept, given, "each number joins its verse's first word");
}
