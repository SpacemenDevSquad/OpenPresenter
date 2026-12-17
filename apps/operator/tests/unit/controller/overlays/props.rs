use crate::controller::overlays::props::is_anywhere;
use protocol::PropPlace;

#[test]
fn a_prop_is_on_until_no_display_has_it() {
    let every = |except: &[&str]| PropPlace::Every {
        except: except.iter().map(ToString::to_string).collect(),
    };
    let both = ["Front", "Lobby"];
    assert!(is_anywhere(&every(&[]), &both));
    assert!(is_anywhere(&every(&[]), &[]));
    assert!(is_anywhere(&every(&["Front"]), &both));
    assert!(!is_anywhere(&every(&both), &both));
    assert!(is_anywhere(&PropPlace::Only(vec!["Lobby".into()]), &both));
    assert!(!is_anywhere(&PropPlace::Only(Vec::new()), &both));
}
