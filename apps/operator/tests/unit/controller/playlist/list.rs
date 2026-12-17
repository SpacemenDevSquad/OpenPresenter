use crate::controller::playlist::list::{SlideAction, moved_index};

#[test]
fn moving_an_entry_shifts_the_ones_between() {
    // 0 1 2 3 4, moving 1 to 3: 0 2 3 1 4.
    let order: Vec<usize> = (0..5).map(|index| moved_index(index, 1, 3)).collect();
    assert_eq!(order, [0, 3, 1, 2, 4]);
    // Moving 3 to 0: 3 0 1 2 4.
    let order: Vec<usize> = (0..5).map(|index| moved_index(index, 3, 0)).collect();
    assert_eq!(order, [1, 2, 3, 0, 4]);
}

#[test]
fn slide_actions_match_the_menu() {
    assert_eq!(SlideAction::from_index(0), Some(SlideAction::AddAfter));
    assert_eq!(SlideAction::from_index(4), Some(SlideAction::Delete));
    assert_eq!(SlideAction::from_index(5), Some(SlideAction::NewLabel));
    assert_eq!(SlideAction::from_index(6), Some(SlideAction::RemoveLabel));
    assert_eq!(
        SlideAction::from_index(7),
        Some(SlideAction::ToggleDisabled)
    );
    assert_eq!(SlideAction::from_index(8), Some(SlideAction::ApplyTheme));
    assert_eq!(SlideAction::from_index(9), None);
    assert_eq!(
        SlideAction::from_index(12),
        Some(SlideAction::RecentLabel(2))
    );
    assert_eq!(SlideAction::from_index(-1), None);
}
