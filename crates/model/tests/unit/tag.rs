use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::tag::Tag;

#[test]
fn new_tags_name_different_things() {
    let first = Tag::new();
    let second = Tag::new();
    assert!(!first.same(second));
    assert!(first.same(Tag::from_raw(first.raw())));
}

#[test]
fn slides_that_look_the_same_are_equal_whatever_their_tags() {
    let size = SlideSize::default();
    let slide = Slide::from_text("Hello", size);
    let mut copy = slide.clone();
    copy.tag = Tag::new();
    assert!(!slide.tag.same(copy.tag));
    assert_eq!(slide, copy);
}

#[test]
fn tags_are_not_saved() {
    let slide = Slide::from_text("Hello", SlideSize::default());
    let saved = serde_json::to_string(&slide).expect("a slide saves");
    assert!(!saved.contains("tag"));
    let loaded: Slide = serde_json::from_str(&saved).expect("a saved slide loads");
    assert_eq!(loaded, slide);
    assert!(!loaded.tag.same(slide.tag));
}

#[test]
fn copies_get_tags_of_their_own_and_the_first_keeps_its() {
    use crate::presentation::{Item, Presentation};
    use crate::tag::retag_copies;
    let size = SlideSize::default();
    let slide = Slide::from_text("Hello", size);
    let original = slide.tag;
    let mut presentation = Presentation {
        items: vec![Item::deck("Song", size, vec![slide.clone(), slide])],
    };
    retag_copies(&mut presentation);
    let slides = &presentation.items[0].slides;
    assert!(slides[0].tag.same(original));
    assert!(!slides[1].tag.same(original));
    assert!(
        !slides[1].elements[0]
            .tag()
            .same(slides[0].elements[0].tag())
    );
}
