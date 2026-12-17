use crate::checking::Manifest;
use crate::downloading::{download_with, verify_stream};
use crate::error::UpdateError;
use crate::test_support::{MANIFEST, key};
use std::ops::ControlFlow;

const DOWNLOAD: &[u8] = include_bytes!("../fixtures/download.bin");

#[test]
fn downloads_are_checked_against_their_signature() {
    let manifest: Manifest = serde_json::from_slice(MANIFEST).expect("reads");
    let signature = &manifest.downloads["macos-aarch64"].signature;
    verify_stream(DOWNLOAD, signature, &key()).expect("the real file passes");
    let mut changed = DOWNLOAD.to_vec();
    changed[0] ^= 1;
    assert!(matches!(
        verify_stream(changed.as_slice(), signature, &key()),
        Err(UpdateError::BadSignature)
    ));
}

#[test]
fn downloads_are_saved_only_when_their_signature_matches() {
    let folder = std::env::temp_dir().join(format!("op-update-dl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let manifest: Manifest = serde_json::from_slice(MANIFEST).expect("reads");
    let good = manifest.downloads["macos-aarch64"].clone();
    let mut heard = 0;
    let path = download_with(
        &good,
        &folder,
        &key(),
        |so_far, _| {
            heard = so_far;
            ControlFlow::Continue(())
        },
        |_| Ok(Box::new(DOWNLOAD)),
    )
    .expect("a signed download is kept");
    assert_eq!(std::fs::read(&path).expect("there"), DOWNLOAD);
    assert_eq!(heard, DOWNLOAD.len() as u64);
    assert_eq!(
        path.file_name().expect("named"),
        "OpenPresenter-1.2.0-macOS-AppleSilicon.dmg"
    );

    let mut changed = DOWNLOAD.to_vec();
    changed[3] ^= 1;
    let refused = download_with(
        &good,
        &folder,
        &key(),
        |_, _| ControlFlow::Continue(()),
        |_| Ok(Box::new(std::io::Cursor::new(changed))),
    );
    assert!(matches!(refused, Err(UpdateError::BadSignature)));
    let short = download_with(
        &good,
        &folder,
        &key(),
        |_, _| ControlFlow::Continue(()),
        |_| Ok(Box::new(&DOWNLOAD[..10])),
    );
    assert!(matches!(short, Err(UpdateError::Network(_))));
    let mut sneaky = good.clone();
    sneaky.url = "https://example.org/../../etc/passwd".into();
    let named = download_with(
        &sneaky,
        &folder,
        &key(),
        |_, _| ControlFlow::Continue(()),
        |_| Ok(Box::new(DOWNLOAD)),
    )
    .expect("kept");
    assert_eq!(
        named.parent(),
        Some(folder.as_path()),
        "stays in the folder"
    );
    let canceled = download_with(
        &good,
        &folder,
        &key(),
        |_, _| ControlFlow::Break(()),
        |_| Ok(Box::new(DOWNLOAD)),
    );
    assert!(matches!(canceled, Err(UpdateError::Canceled)));
    let parts = std::fs::read_dir(&folder)
        .expect("reads")
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
        .count();
    assert_eq!(
        parts, 0,
        "refused and canceled downloads leave nothing behind"
    );
    let _ = std::fs::remove_dir_all(&folder);
}
