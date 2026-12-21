use crate::frame::SlideSize;
use crate::presentation::Item;
use crate::transitions::TransitionKind;

#[test]
fn a_new_deck_has_no_transition() {
    let item = Item::deck("Deck", SlideSize::default(), Vec::new());
    assert_eq!(item.transition.kind, TransitionKind::None);
}
