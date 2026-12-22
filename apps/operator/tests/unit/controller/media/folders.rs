use crate::controller::media::folders::format_size;

#[test]
fn sizes_read_like_a_file_manager() {
    assert_eq!(format_size(0), "0 bytes");
    assert_eq!(format_size(820_000), "820 KB");
    assert_eq!(format_size(1_400_000_000), "1.4 GB");
    assert_eq!(format_size(942_181_344), "942 MB");
}

#[test]
fn carried_media_goes_in_its_kinds_folder_under_its_own_name() {
    use crate::controller::media::folders::carried_file;
    use model::{MediaId, MediaKind, MediaState, StoredMedia};
    let id = MediaId::from_hex(&"ab".repeat(16)).expect("hex");
    let media = |file: &str, state, kind| StoredMedia {
        id: id.clone(),
        width: 0,
        height: 0,
        duration_ms: 0,
        file: file.into(),
        state,
        name: String::new(),
        kind,
    };
    let sound = media("sounds/a.m4a", MediaState::Converted, MediaKind::Audio);
    assert_eq!(carried_file(&sound).as_deref(), Some("sounds/a.m4a"));
    let waiting = media(
        "x/converting/b.wav",
        MediaState::Converting,
        MediaKind::Audio,
    );
    assert_eq!(
        carried_file(&waiting).as_deref(),
        Some("sounds/converting/b.wav")
    );
    let video = media("c.mov", MediaState::Original, MediaKind::Video);
    assert_eq!(carried_file(&video).as_deref(), Some("videos/c.mov"));
    // A file can't put one outside the media folder.
    let sneaky = media("../../d.mp4", MediaState::Converted, MediaKind::Video);
    assert_eq!(carried_file(&sneaky).as_deref(), Some("videos/d.mp4"));
    assert_eq!(
        carried_file(&media("..", MediaState::Converted, MediaKind::Video)),
        None
    );
}
