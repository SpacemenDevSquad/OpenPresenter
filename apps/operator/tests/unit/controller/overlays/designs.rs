use crate::controller::overlays::designs::list::next_name;
use database::DesignKind;

#[test]
fn new_designs_get_the_first_free_number() {
    assert_eq!(next_name(DesignKind::Prop, [].into_iter()), "Prop 1");
    assert_eq!(
        next_name(DesignKind::Prop, ["Prop 1", "Logo"].into_iter()),
        "Prop 2"
    );
    assert_eq!(
        next_name(DesignKind::Theme, ["Prop 1"].into_iter()),
        "Theme 1"
    );
    assert_eq!(
        next_name(DesignKind::Theme, ["Theme 2"].into_iter()),
        "Theme 1"
    );
}
