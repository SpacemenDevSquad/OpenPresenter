use crate::elements::element::Element;
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::text::style::TextSpan;
use crate::text::text_box::TextBox;

fn spanned(text: &str, spans: &[(usize, usize)]) -> TextBox {
    let mut text_box = TextBox::filling(SlideSize::default(), text);
    text_box.spans = spans
        .iter()
        .map(|(start, end)| TextSpan {
            start: *start,
            end: *end,
            font_size: Some(20),
            ..Default::default()
        })
        .collect();
    text_box
}

fn ranges(text_box: &TextBox) -> Vec<(usize, usize, bool)> {
    text_box
        .pieces()
        .into_iter()
        .map(|(range, span)| (range.start, range.end, span.is_some()))
        .collect()
}

#[test]
fn pieces_cover_the_text_and_skip_broken_spans() {
    // "Title\nby Author": the author line is a span.
    let text_box = spanned("Title\nby Author", &[(6, 15)]);
    assert_eq!(ranges(&text_box), [(0, 6, false), (6, 15, true)]);
    // "é" is two bytes (3..5). Overlapping, empty, out-of-order and
    // past-the-end spans are skipped, and so is one that starts inside
    // a character.
    let text_box = spanned("Café au lait", &[(0, 5), (2, 6), (7, 7), (4, 5), (8, 99)]);
    assert_eq!(ranges(&text_box), [(0, 5, true), (5, 13, false)]);
    let text_box = spanned("Café au lait", &[(4, 9)]);
    assert_eq!(ranges(&text_box), [(0, 13, false)]);
    assert_eq!(ranges(&spanned("", &[])), [(0, 0, false)]);
}

#[test]
fn spans_move_with_typed_text() {
    let mut text_box = spanned("Title\nby Author", &[(6, 15)]);
    // Typed before the span: it shifts.
    text_box.set_text("The Title\nby Author".into());
    assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 19));
    // Typed inside it: it grows.
    text_box.set_text("The Title\nby The Author".into());
    assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 23));
    // Typed right at its end: it grows too, as in a word processor.
    text_box.set_text("The Title\nby The Author!".into());
    assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 24));
    // All its text deleted (the "!" joined it above): it goes.
    text_box.set_text("The Title\n".into());
    assert!(text_box.spans.is_empty());
}

#[test]
fn restyling_the_box_clears_that_setting_from_its_spans() {
    let mut text_box = spanned("Title\nby Author", &[(6, 15)]);
    text_box.spans[0].italic = Some(true);
    text_box.clear_spans(|span| span.font_size = None);
    assert_eq!(text_box.spans.len(), 1, "still italic");
    text_box.clear_spans(|span| span.italic = None);
    assert!(text_box.spans.is_empty());
}

#[test]
fn span_sizes_scale_with_the_slide() {
    let slide = Slide {
        elements: vec![Element::Text(spanned("Title\nby Author", &[(6, 15)]))],
        ..Slide::default()
    };
    let scaled = slide.scaled(
        SlideSize::WIDESCREEN,
        SlideSize {
            width: SlideSize::WIDESCREEN.width / 2,
            height: SlideSize::WIDESCREEN.height / 2,
        },
    );
    let Element::Text(text_box) = &scaled.elements[0] else {
        panic!("a text box");
    };
    assert_eq!(text_box.spans[0].font_size, Some(10));
}

#[test]
fn a_range_can_be_styled_on_its_own() {
    let mut text_box = TextBox::filling(SlideSize::default(), "Make this bold please");
    text_box.style_range(5..9, |span, _| span.weight = Some(700));
    assert_eq!(text_box.spans.len(), 1);
    assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (5, 9));
    assert_eq!(text_box.style_at(6).weight, 700);
    assert_eq!(text_box.style_at(2).weight, 400);
    // Overlapping a styled part splits it; joining looks the same again.
    text_box.style_range(7..14, |span, _| span.italic = Some(true));
    assert_eq!(
        text_box
            .spans
            .iter()
            .map(|span| (span.start, span.end))
            .collect::<Vec<_>>(),
        [(5, 7), (7, 9), (9, 14)]
    );
    // Back to the box's style: the parts are tidied away.
    text_box.style_range(0..21, |span, style| {
        span.weight = Some(style.weight);
        span.italic = Some(style.italic);
    });
    assert!(text_box.spans.is_empty());
}

#[test]
fn neighbors_that_look_the_same_are_joined() {
    let mut text_box = TextBox::filling(SlideSize::default(), "one two three");
    text_box.style_range(0..3, |span, _| span.font_size = Some(30));
    text_box.style_range(3..7, |span, _| span.font_size = Some(30));
    assert_eq!(text_box.spans.len(), 1);
    assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (0, 7));
    // "é" is bytes 3..5: a start inside it moves to its start.
    let mut accented = TextBox::filling(SlideSize::default(), "Café");
    accented.style_range(4..5, |span, _| span.italic = Some(true));
    assert_eq!((accented.spans[0].start, accented.spans[0].end), (3, 5));
    assert!(
        accented.style_at(5).italic,
        "the end has the last letter's style"
    );
}

#[test]
fn the_styles_in_a_range_tell_where_settings_differ() {
    let mut text_box = TextBox::filling(SlideSize::default(), "Title\nby Author");
    text_box.style_range(6..15, |span, _| span.font_size = Some(30));
    let sizes = |range| {
        text_box
            .styles_in(range)
            .iter()
            .map(|style| style.font_size)
            .collect::<Vec<_>>()
    };
    let base = text_box.style.font_size;
    assert_eq!(sizes(0..15), [base, 30], "the whole box has two sizes");
    assert_eq!(sizes(0..3), [base]);
    assert_eq!(sizes(7..9), [30]);
    assert_eq!(sizes(8..8), [30], "an empty range: the style there");
}

#[test]
fn raised_text_is_a_span_and_goes_when_put_back_on_the_line() {
    // "16 For God": the verse number raised.
    let mut text_box = crate::TextBox::filling(crate::SlideSize::WIDESCREEN, "16 For God");
    text_box.style_range(0..2, |span, _| span.raise = Some(crate::TextRaise::Raised));
    assert_eq!(text_box.style_at(0).raise, crate::TextRaise::Raised);
    assert_eq!(text_box.style_at(5).raise, crate::TextRaise::Normal);
    let raised: Vec<_> = text_box
        .styles_in(0..10)
        .iter()
        .map(|style| style.raise)
        .collect();
    assert!(
        raised.contains(&crate::TextRaise::Raised) && raised.contains(&crate::TextRaise::Normal)
    );
    text_box.style_range(0..2, |span, _| span.raise = Some(crate::TextRaise::Normal));
    assert!(text_box.spans.is_empty(), "nothing left to change");
}
