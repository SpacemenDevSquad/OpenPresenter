use crate::checking::{Check, check_signed, platform};
use crate::error::UpdateError;
use crate::source::public_key;
use crate::test_support::{MANIFEST, key};

const SIGNATURE: &str = include_str!("../fixtures/latest.json.minisig");

#[test]
fn a_signed_newer_version_is_offered_with_this_systems_download() {
    let check = check_signed("1.0.0", MANIFEST, SIGNATURE, &key()).expect("checks");
    let Check::Available {
        version,
        notes,
        download,
    } = check
    else {
        panic!("1.2.0 is newer than 1.0.0");
    };
    assert_eq!(version, "1.2.0");
    assert_eq!(notes, "https://openpresenter.org/releases/1.2.0");
    let expected = matches!(platform().as_str(), "macos-aarch64" | "windows-x86_64");
    assert_eq!(download.is_some(), expected, "on {}", platform());
}

#[test]
fn the_same_or_an_older_version_is_up_to_date() {
    for current in ["1.2.0", "1.3.0-beta.1", "2.0.0"] {
        assert_eq!(
            check_signed(current, MANIFEST, SIGNATURE, &key()).expect("checks"),
            Check::UpToDate,
            "{current}"
        );
    }
}

#[test]
fn a_changed_manifest_is_refused() {
    let mut changed = MANIFEST.to_vec();
    let at = changed
        .windows(5)
        .position(|window| window == b"1.2.0")
        .expect("has the version");
    changed[at..at + 5].copy_from_slice(b"9.9.9");
    assert!(matches!(
        check_signed("1.0.0", &changed, SIGNATURE, &key()),
        Err(UpdateError::BadSignature)
    ));
    assert!(matches!(
        check_signed("1.0.0", MANIFEST, "not a signature", &key()),
        Err(UpdateError::BadSignature)
    ));
}

#[test]
fn another_key_is_refused() {
    // A real key in the right format, but not the one that signed.
    let other =
        "untrusted comment: another key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    let other = public_key(other).expect("reads");
    assert!(matches!(
        check_signed("1.0.0", MANIFEST, SIGNATURE, &other),
        Err(UpdateError::BadSignature)
    ));
}
