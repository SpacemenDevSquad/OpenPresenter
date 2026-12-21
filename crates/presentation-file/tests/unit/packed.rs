use crate::error::FileError;
use crate::libraries::{load_bundle, load_library, save_bundle, save_library};
use crate::packed::Attachments;
use crate::packed::PackedVideo;
use crate::test_support::{sample, sample_library};
use model::StoredMedia;

#[test]
fn a_library_carries_its_videos() {
    let folder = std::env::temp_dir().join(format!("oplib-videos-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    // A stand-in for a video file: its bytes are copied in as they are.
    let bytes: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
    let source = folder.join("video.mp4");
    std::fs::write(&source, &bytes).expect("writes");
    let id = model::MediaId::from_hex(&"5e".repeat(16)).expect("hex");
    let packed = PackedVideo {
        media: StoredMedia {
            id: id.clone(),
            width: 1920,
            height: 1080,
            duration_ms: 4_000,
            file: format!("{}.mp4", id.as_str()),
            state: model::MediaState::Converted,
            name: "Welcome.mp4".into(),
            kind: model::MediaKind::Video,
        },
        poster: None,
    };
    let path = folder.join("Library.oplib");
    let library = sample_library();
    save_library(
        &path,
        &library,
        &Attachments::default(),
        &[(packed.clone(), source)],
    )
    .expect("saves");
    assert!(!folder.join("Library.oplib.saving").exists());

    let opened = load_library(&path).expect("opens");
    assert_eq!(opened.data, library);
    assert_eq!(opened.videos, [packed]);
    let copy = folder.join("media").join("copy.mp4");
    opened.copy_video(0, &copy).expect("copies");
    assert_eq!(std::fs::read(&copy).expect("reads"), bytes);
    assert!(opened.copy_video(1, &copy).is_err(), "no such video");

    // A playlist bundle packs the same way (ADR-0004).
    let bundle = folder.join("Sunday.opb");
    let presentation = sample();
    save_bundle(
        &bundle,
        &presentation,
        &Attachments::default(),
        &[(opened.videos[0].clone(), copy.clone())],
    )
    .expect("saves");
    let opened_bundle = load_bundle(&bundle).expect("opens");
    assert_eq!(opened_bundle.data, presentation);
    assert_eq!(opened_bundle.videos, opened.videos);
    assert!(matches!(load_bundle(&path), Err(FileError::NotABundle)));
    assert!(matches!(load_library(&bundle), Err(FileError::NotALibrary)));

    // Cut short: the videos don't fit in the file any more.
    let whole = std::fs::read(&path).expect("reads");
    std::fs::write(&path, &whole[..whole.len() - 10]).expect("writes");
    assert!(matches!(load_library(&path), Err(FileError::Damaged(_))));
    let _ = std::fs::remove_dir_all(&folder);
}
