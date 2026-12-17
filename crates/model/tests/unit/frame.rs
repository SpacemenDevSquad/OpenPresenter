use crate::defaults::{DEFAULT_FADE_MS, MAX_FADE_MS};
use crate::frame::SlideSize;
use crate::presentation::Item;

#[test]
fn fades_default_and_are_limited() {
    let mut item = Item::deck("Deck", SlideSize::default(), Vec::new());
    assert_eq!(item.fade(), DEFAULT_FADE_MS);
    item.fade_ms = Some(99_999);
    assert_eq!(item.fade(), MAX_FADE_MS);
}
