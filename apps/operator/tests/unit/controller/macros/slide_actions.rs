use super::went_live;
use model::{Item, Slide, SlideAction, SlideSize};

fn runs_macro(key: i64) -> SlideAction {
    SlideAction::Macro {
        key,
        name: format!("Macro {key}"),
    }
}

fn items() -> Vec<Item> {
    let size = SlideSize::default();
    let mut first = Slide::blank(size);
    first.actions = vec![runs_macro(1), runs_macro(2)];
    let second = Slide::blank(size);
    let mut third = Slide::blank(size);
    third.actions = vec![runs_macro(3)];
    vec![
        Item::deck("Welcome", size, vec![first, second]),
        Item::deck("Hymn", size, vec![third]),
    ]
}

#[test]
fn a_slide_runs_its_actions_in_order_only_when_it_becomes_live() {
    let items = items();
    let (tag, actions) = went_live(&items, Some(0), None);
    assert_eq!(actions, vec![runs_macro(1), runs_macro(2)]);
    // The same slide again (clicked again, or edited): nothing.
    let (again, actions) = went_live(&items, Some(0), tag);
    assert_eq!(again, tag);
    assert!(actions.is_empty());
    // Across decks.
    let (_, actions) = went_live(&items, Some(2), tag);
    assert_eq!(actions, vec![runs_macro(3)]);
}

#[test]
fn a_slide_moved_under_the_live_number_runs_but_a_cleared_screen_does_not() {
    let mut items = items();
    let (tag, _) = went_live(&items, Some(1), None);
    // A slide put before the live one: another slide is now at number 1.
    let moved = items[0].slides.remove(0);
    items[0].slides.insert(1, moved);
    let (_, actions) = went_live(&items, Some(1), tag);
    assert_eq!(actions, vec![runs_macro(1), runs_macro(2)]);
    let (none, actions) = went_live(&items, None, tag);
    assert_eq!(none, None);
    assert!(actions.is_empty());
    assert!(went_live(&items, Some(99), tag).1.is_empty());
}

#[test]
fn a_duplicated_slide_is_a_different_slide_once_retagged() {
    let mut presentation = model::Presentation { items: items() };
    let copy = presentation.items[0].slides[0].clone();
    presentation.items[0].slides.insert(1, copy);
    let (tag, _) = went_live(&presentation.items, Some(0), None);
    model::retag_copies(&mut presentation);
    let (_, actions) = went_live(&presentation.items, Some(1), tag);
    assert_eq!(actions, vec![runs_macro(1), runs_macro(2)]);
}
