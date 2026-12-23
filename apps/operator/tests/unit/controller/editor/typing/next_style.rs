use super::{NextStyle, inserted};
use model::{SlideSize, TextBox, TextRaise, TextSpan, TextStyle};

/// A box of `text` in the usual style.
fn text_box(text: &str) -> TextBox {
    TextBox::filling(SlideSize::default(), text)
}

/// Types `typed` at byte `at`, as the editor does, using `next` up.
fn type_at(text_box: &mut TextBox, at: usize, typed: &str, next: Option<&NextStyle>) {
    let old = text_box.text.clone();
    let mut new = old.clone();
    new.insert_str(at, typed);
    text_box.set_text(new);
    if let Some(next) = next
        && let Some(range) = inserted(&old, &text_box.text, next.at)
    {
        text_box.style_range(range, |part, _| next.apply(part));
    }
}

fn italic_at(at: usize) -> NextStyle {
    NextStyle {
        at,
        span: TextSpan {
            italic: Some(true),
            ..TextSpan::default()
        },
    }
}

#[test]
fn only_text_typed_at_the_caret_counts() {
    assert_eq!(inserted("ab", "aXYb", 1), Some(1..3));
    assert_eq!(inserted("ab", "abX", 2), Some(2..3));
    // Typed elsewhere, deleted, or replaced.
    assert_eq!(inserted("ab", "Xab", 1), None);
    assert_eq!(inserted("ab", "a", 1), None);
    assert_eq!(inserted("abc", "aXc", 1), None);
    assert_eq!(inserted("ab", "ab", 1), None);
    // A caret past the end, or inside a character.
    assert_eq!(inserted("ab", "abX", 5), None);
    assert_eq!(inserted("é", "éX", 1), None);
}

#[test]
fn choosing_a_setting_changes_nothing_until_typing() {
    let mut text_box = text_box("Grace");
    let next = italic_at(5);
    assert!(!text_box.style_at(2).italic);
    type_at(&mut text_box, 5, " here", Some(&next));
    assert!(!text_box.style_at(2).italic, "the text before stays");
    assert!(text_box.style_at(6).italic, "the typed text is italic");
    // Typing on keeps going in italic.
    type_at(&mut text_box, 10, "!", None);
    assert!(text_box.style_at(10).italic);
    assert_eq!(text_box.text, "Grace here!");
}

#[test]
fn typing_inside_the_text_styles_only_what_was_typed() {
    let mut text_box = text_box("ab");
    let next = NextStyle {
        at: 1,
        span: TextSpan {
            raise: Some(TextRaise::Raised),
            underline: Some(true),
            ..TextSpan::default()
        },
    };
    type_at(&mut text_box, 1, "1", Some(&next));
    assert_eq!(text_box.style_at(1).raise, TextRaise::Raised);
    assert!(text_box.style_at(1).underline);
    for outside in [0, 2] {
        assert_eq!(text_box.style_at(outside).raise, TextRaise::Normal);
        assert!(!text_box.style_at(outside).underline);
    }
}

#[test]
fn turning_a_setting_off_stops_it_for_the_text_typed_next() {
    let mut text_box = text_box("Grace");
    text_box.style_range(0..5, |part, _| part.italic = Some(true));
    let next = NextStyle {
        at: 5,
        span: TextSpan {
            italic: Some(false),
            ..TextSpan::default()
        },
    };
    type_at(&mut text_box, 5, " and", Some(&next));
    type_at(&mut text_box, 9, " truth", None);
    assert!(text_box.style_at(0).italic);
    assert!(!text_box.style_at(6).italic);
    assert!(!text_box.style_at(12).italic);
}

#[test]
fn the_toolbar_shows_the_chosen_settings_over_the_text_there() {
    let style = TextStyle::default_for(SlideSize::default());
    let shown = italic_at(0).over(style.clone());
    assert!(shown.italic);
    assert_eq!(shown.underline, style.underline);
    assert_eq!(shown.raise, style.raise);
}
