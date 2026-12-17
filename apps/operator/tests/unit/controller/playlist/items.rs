use crate::controller::playlist::items::{LiveAfterRemoval, live_after_removal};

#[test]
fn removing_an_item_renumbers_the_live_slide() {
    // Slides 3, 4 and 5 are removed.
    assert_eq!(live_after_removal(None, 3, 3), LiveAfterRemoval::Unchanged);
    assert_eq!(
        live_after_removal(Some(2), 3, 3),
        LiveAfterRemoval::Unchanged
    );
    assert_eq!(live_after_removal(Some(3), 3, 3), LiveAfterRemoval::Gone);
    assert_eq!(live_after_removal(Some(5), 3, 3), LiveAfterRemoval::Gone);
    assert_eq!(
        live_after_removal(Some(6), 3, 3),
        LiveAfterRemoval::Moved(3)
    );
    // An empty item: nothing to renumber except what comes after.
    assert_eq!(
        live_after_removal(Some(3), 3, 0),
        LiveAfterRemoval::Moved(3)
    );
}
