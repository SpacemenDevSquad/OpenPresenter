use crate::test_support::version;
use crate::version::{Version, is_newer};

#[test]
fn versions_are_ordered_like_semantic_versions() {
    let ordered = [
        "0.12.0",
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.2.0",
        "10.0.0",
    ];
    for pair in ordered.windows(2) {
        assert!(
            version(pair[0]) < version(pair[1]),
            "{} < {}",
            pair[0],
            pair[1]
        );
    }
    assert_eq!(version("1.2.0"), version(" 1.2.0 "));
    for bad in ["1.2", "1.2.3.4", "one.2.3", "1.2.3-", "1.2.3-beta..1", ""] {
        assert!(Version::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn newer_compares_versions() {
    assert!(is_newer("0.12.0-beta.2", "0.12.0-beta.1"));
    assert!(!is_newer("0.12.0-beta.1", "0.12.0-beta.1"));
    assert!(!is_newer("not a version", "1.0.0"));
}
