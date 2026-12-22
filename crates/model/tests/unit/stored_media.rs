use crate::stored_media::ImageId;

#[test]
fn image_names_are_fingerprints_of_their_bytes() {
    let name = ImageId::of(b"a picture");
    assert_eq!(name, ImageId::of(b"a picture"));
    assert_ne!(name, ImageId::of(b"another picture"));
    assert_eq!(name.as_str().len(), 32);
    assert_eq!(ImageId::from_hex(name.as_str()), Some(name.clone()));
    assert_eq!(ImageId::from_hex("not a name"), None);
    // The fingerprint never changes between versions (names are saved).
    assert_eq!(
        ImageId::of(b"").as_str(),
        "6c62272e07bb014262b821756295c58d"
    );
}

#[test]
fn videos_and_sounds_each_have_their_own_folder() {
    use crate::MediaKind;
    assert_eq!(MediaKind::Video.folder(), "videos");
    assert_eq!(MediaKind::Audio.folder(), "sounds");
}
