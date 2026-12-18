use crate::Database;
use crate::test_support::picture;
use model::{MediaId, StoredMedia};

#[test]
fn videos_are_recorded_updated_and_purged() {
    let database = Database::open_in_memory().expect("opens");
    let id = MediaId::from_hex(&"cd".repeat(16)).expect("hex");
    let video = StoredMedia {
        id: id.clone(),
        width: 1920,
        height: 1080,
        duration_ms: 30_000,
        file: format!("converting/{}.webm", id.as_str()),
        state: model::MediaState::Converting,
        name: "Welcome.webm".into(),
        kind: model::MediaKind::Video,
    };
    database.put_media(&video).expect("records");
    assert_eq!(database.media(&id).expect("reads"), Some(video.clone()));
    assert_eq!(
        database.media_converting().expect("reads"),
        std::slice::from_ref(&video)
    );
    // Converted: the same name, a new file and state.
    let video = StoredMedia {
        file: format!("{}.mp4", id.as_str()),
        state: model::MediaState::Converted,
        ..video
    };
    database.put_media(&video).expect("updates");
    assert_eq!(database.media(&id).expect("reads"), Some(video.clone()));
    assert!(database.media_converting().expect("reads").is_empty());
    // Its poster (ADR-0011): a picture that is kept while the video is.
    assert_eq!(
        database.media_without_poster().expect("reads"),
        std::slice::from_ref(&video)
    );
    let poster = picture(b"poster");
    assert_eq!(database.image_info(&poster.id).expect("reads"), None);
    assert_eq!(database.media_poster_info(&id).expect("reads"), None);
    database.set_media_poster(&id, &poster).expect("stores");
    assert_eq!(
        database.media_poster_info(&id).expect("reads"),
        Some(crate::PictureInfo {
            id: poster.id.clone(),
            width: poster.width,
            height: poster.height,
            name: String::new(),
        })
    );
    assert_eq!(
        database.media_poster(&id).expect("reads"),
        Some(poster.clone())
    );
    assert!(database.media_without_poster().expect("reads").is_empty());
    assert_eq!(
        database.image_info(&poster.id).expect("reads"),
        Some((poster.kind, poster.width, poster.height))
    );
    assert_eq!(database.remove_unused_images(&[]).expect("cleans"), 0);
    // A sound (ADR-0012): its kind comes back, and it needs no poster.
    let sound_id = MediaId::from_hex(&"ef".repeat(16)).expect("hex");
    let sound = StoredMedia {
        id: sound_id.clone(),
        width: 0,
        height: 0,
        duration_ms: 180_000,
        file: format!("{}.m4a", sound_id.as_str()),
        state: model::MediaState::Converted,
        name: "Walk-in.mp3".into(),
        kind: model::MediaKind::Audio,
    };
    database.put_media(&sound).expect("records");
    assert_eq!(
        database.media(&sound_id).expect("reads"),
        Some(sound.clone())
    );
    assert!(database.media_without_poster().expect("reads").is_empty());
    // Sounds go when nothing uses them, like pictures; videos stay.
    assert!(
        database
            .remove_unused_sounds(std::slice::from_ref(&sound_id))
            .expect("cleans")
            .is_empty(),
        "in use"
    );
    assert_eq!(
        database.remove_unused_sounds(&[]).expect("cleans"),
        std::slice::from_ref(&sound)
    );
    assert_eq!(database.media(&sound_id).expect("reads"), None);
    assert!(
        database.media(&id).expect("reads").is_some(),
        "the video stays"
    );
    database.put_media(&sound).expect("records again");
    assert_eq!(
        database.clear_media().expect("purges").len(),
        2,
        "the sound is purged with the videos"
    );
    database.put_media(&video).expect("records again");
    // Videos stay until purged (a saved playlist may need one).
    assert_eq!(
        database.clear_media().expect("purges"),
        [(id.clone(), video.file)]
    );
    assert_eq!(database.media(&id).expect("reads"), None);
}

#[test]
fn stored_videos_and_sounds_are_listed_by_name() {
    let database = Database::open_in_memory().expect("opens");
    let stored = |byte: &str, name: &str, kind| {
        let id = MediaId::from_hex(&byte.repeat(16)).expect("hex");
        let media = StoredMedia {
            file: format!("{}.mp4", id.as_str()),
            id,
            width: 0,
            height: 0,
            duration_ms: 1000,
            state: model::MediaState::Converted,
            name: name.into(),
            kind,
        };
        database.put_media(&media).expect("records");
        media
    };
    let walk = stored("01", "walk.mp4", model::MediaKind::Video);
    let anthem = stored("02", "Anthem.mov", model::MediaKind::Video);
    let bells = stored("03", "Bells.mp3", model::MediaKind::Audio);
    assert_eq!(
        database.all_media(model::MediaKind::Video).expect("lists"),
        [anthem, walk]
    );
    assert_eq!(
        database.all_media(model::MediaKind::Audio).expect("lists"),
        [bells]
    );
}
