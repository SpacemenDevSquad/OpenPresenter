use crate::controller::playlist::items::LiveAfterRemoval;
use crate::controller::show::slides::changes::{
    live_after_deleting, live_after_inserting, locate_slide, plan_slide_move,
};
use model::{Item, Slide, SlideSize};

#[test]
fn slides_are_found_across_items_and_dividers() {
    let size = SlideSize::default();
    let items = vec![
        Item::deck("A", size, vec![Slide::blank(size); 2]),
        Item::divider("Break", model::Color::WHITE),
        Item::deck("B", size, vec![Slide::blank(size); 3]),
    ];
    assert_eq!(locate_slide(&items, 0), Some((0, 0)));
    assert_eq!(locate_slide(&items, 1), Some((0, 1)));
    assert_eq!(locate_slide(&items, 2), Some((2, 0)));
    assert_eq!(locate_slide(&items, 4), Some((2, 2)));
    assert_eq!(locate_slide(&items, 5), None);
}

#[test]
fn the_live_slide_follows_deleted_and_inserted_slides() {
    assert_eq!(live_after_deleting(None, &[1]), LiveAfterRemoval::Unchanged);
    assert_eq!(
        live_after_deleting(Some(5), &[1, 3]),
        LiveAfterRemoval::Moved(3)
    );
    assert_eq!(
        live_after_deleting(Some(3), &[1, 3]),
        LiveAfterRemoval::Gone
    );
    assert_eq!(
        live_after_deleting(Some(0), &[1, 3]),
        LiveAfterRemoval::Unchanged
    );
    assert_eq!(
        live_after_inserting(Some(4), 2, 3),
        LiveAfterRemoval::Moved(7)
    );
    assert_eq!(
        live_after_inserting(Some(1), 2, 3),
        LiveAfterRemoval::Unchanged
    );
}

#[test]
fn dragged_slides_move_within_a_deck() {
    // One deck of five: move slide 1 to the end, and slide 3 to the start.
    assert_eq!(
        plan_slide_move(&[5], &[1], 0, 5),
        Some(vec![vec![0, 2, 3, 4, 1]])
    );
    assert_eq!(
        plan_slide_move(&[5], &[3], 0, 0),
        Some(vec![vec![3, 0, 1, 2, 4]])
    );
    // Several selected slides keep their order and land together.
    assert_eq!(
        plan_slide_move(&[5], &[4, 0], 0, 2),
        Some(vec![vec![1, 0, 4, 2, 3]])
    );
}

#[test]
fn dragged_slides_move_across_decks_and_past_dividers() {
    // Decks of 2 and 3 with a divider (no slides) between them.
    assert_eq!(
        plan_slide_move(&[2, 0, 3], &[0], 2, 1),
        Some(vec![vec![1], vec![], vec![2, 0, 3, 4]])
    );
    assert_eq!(
        plan_slide_move(&[2, 0, 3], &[3, 4], 0, 0),
        Some(vec![vec![3, 4, 0, 1], vec![], vec![2]])
    );
    // The last slide of a deck to the start of the next: the order
    // across the playlist is the same, but the decks changed.
    assert_eq!(
        plan_slide_move(&[2, 3], &[1], 1, 0),
        Some(vec![vec![0], vec![1, 2, 3, 4]])
    );
}

#[test]
fn a_drop_that_changes_nothing_or_misses_is_ignored() {
    // Dropped just before or after itself.
    assert_eq!(plan_slide_move(&[5], &[2], 0, 2), None);
    assert_eq!(plan_slide_move(&[5], &[2], 0, 3), None);
    // Outside the decks, or slides that don't exist.
    assert_eq!(plan_slide_move(&[5], &[2], 1, 0), None);
    assert_eq!(plan_slide_move(&[5], &[2], 0, 6), None);
    assert_eq!(plan_slide_move(&[5], &[9], 0, 0), None);
    assert_eq!(plan_slide_move(&[5], &[], 0, 0), None);
}
