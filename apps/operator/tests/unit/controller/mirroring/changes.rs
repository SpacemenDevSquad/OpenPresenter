use super::*;
use model::{Rectangle, SlideSize, TextBox};

/// A playlist of one song with two slides, the first with a text box and
/// a rectangle.
fn playlist() -> Presentation {
    let size = SlideSize::default();
    let mut first = Slide::from_text("Amazing grace", size);
    first
        .elements
        .push(Element::Rectangle(Rectangle::new_on(size)));
    let second = Slide::from_text("How sweet the sound", size);
    Presentation {
        items: vec![Item::deck("Amazing Grace", size, vec![first, second])],
    }
}

fn text(slide: &Slide) -> &str {
    match &slide.elements[0] {
        Element::Text(TextBox { text, .. }) => text,
        other => panic!("not text: {other:?}"),
    }
}

fn set_text(slide: &mut Slide, new: &str) {
    if let Element::Text(text_box) = &mut slide.elements[0] {
        text_box.text = new.into();
    }
}

/// Sends what changed on `edited` since `before` to `other`.
fn send(before: &Presentation, edited: &Presentation, other: &mut Presentation) {
    let change = difference(before, edited).expect("something changed");
    let sent: Change =
        postcard::from_bytes(&postcard::to_stdvec(&change).expect("encodes")).expect("decodes");
    apply(other, &sent);
}

#[test]
fn nothing_changed_sends_nothing() {
    let master = playlist();
    assert_eq!(difference(&master, &master.clone()), None);
}

#[test]
fn an_edit_reaches_the_other_copy_with_its_tags() {
    let master = playlist();
    let mut mirror = master.clone();
    set_text(&mut mirror.items[0].slides[1], "That saved a wretch");
    let mut copy = master.clone();
    send(&master, &mirror, &mut copy);
    assert_eq!(copy, mirror);
    assert!(
        copy.items[0].slides[1]
            .tag
            .same(mirror.items[0].slides[1].tag)
    );
    assert!(
        copy.items[0].slides[1].elements[0]
            .tag()
            .same(mirror.items[0].slides[1].elements[0].tag())
    );
}

#[test]
fn two_people_changing_different_elements_of_one_slide_both_keep_their_change() {
    let start = playlist();
    let mut first_person = start.clone();
    set_text(&mut first_person.items[0].slides[0], "I once was lost");
    let mut second_person = start.clone();
    second_person.items[0].slides[0].elements[1].frame_mut().x = 300;
    let mut master = start.clone();
    send(&start, &first_person, &mut master);
    send(&start, &second_person, &mut master);
    let slide = &master.items[0].slides[0];
    assert_eq!(text(slide), "I once was lost");
    assert_eq!(slide.elements[1].frame().x, 300);
}

#[test]
fn a_slide_added_here_survives_a_reorder_sent_from_there() {
    let start = playlist();
    let mut master = start.clone();
    let size = SlideSize::default();
    master.items[0]
        .slides
        .insert(1, Slide::from_text("Through many dangers", size));
    let mut mirror = start.clone();
    mirror.items[0].slides.swap(0, 1);
    send(&start, &mirror, &mut master);
    let words: Vec<&str> = master.items[0].slides.iter().map(text).collect();
    assert_eq!(
        words,
        [
            "How sweet the sound",
            "Amazing grace",
            "Through many dangers"
        ]
    );
}

#[test]
fn removing_and_adding_slides_and_items_reach_the_other_copy() {
    let start = playlist();
    let mut mirror = start.clone();
    mirror.items[0].slides.remove(0);
    mirror
        .items
        .push(Item::divider("Sermon", model::Color::rgb(0, 0, 255)));
    let mut master = start.clone();
    send(&start, &mirror, &mut master);
    assert_eq!(master, mirror);
}
