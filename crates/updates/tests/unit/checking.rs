use crate::checking::{Check, Manifest, compare, platform, read_signed};
use crate::error::UpdateError;
use crate::source::public_key;
use crate::test_support::{MANIFEST, key};

const SIGNATURE: &str = include_str!("../fixtures/latest.json.minisig");

fn manifest(version: &str) -> Manifest {
    Manifest {
        version: version.into(),
        notes: String::new(),
        downloads: Default::default(),
    }
}

#[test]
fn a_signed_newer_version_is_offered_with_this_systems_download() {
    let manifest = read_signed(MANIFEST, SIGNATURE, &key()).expect("reads");
    let check = compare("1.0.0", manifest, false).expect("compares");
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
        for pre_releases in [false, true] {
            let check = compare(current, manifest("1.2.0"), pre_releases);
            assert_eq!(check.expect("compares"), Check::UpToDate, "{current}");
        }
    }
}

#[test]
fn a_pre_release_is_offered_only_when_asked_for() {
    for current in ["1.2.0", "1.3.0-alpha.1"] {
        let offered = |pre_releases| {
            compare(current, manifest("1.3.0-beta.1"), pre_releases).expect("compares")
        };
        assert_eq!(offered(false), Check::UpToDate, "{current}");
        assert!(
            matches!(offered(true), Check::Available { version, .. } if version == "1.3.0-beta.1"),
            "{current}"
        );
    }
}

#[test]
fn a_pre_release_moves_on_to_the_full_version() {
    for pre_releases in [false, true] {
        let check = compare("1.3.0-beta.1", manifest("1.3.0"), pre_releases).expect("compares");
        assert!(matches!(check, Check::Available { version, .. } if version == "1.3.0"));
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
        read_signed(&changed, SIGNATURE, &key()),
        Err(UpdateError::BadSignature)
    ));
    assert!(matches!(
        read_signed(MANIFEST, "not a signature", &key()),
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
        read_signed(MANIFEST, SIGNATURE, &other),
        Err(UpdateError::BadSignature)
    ));
}
