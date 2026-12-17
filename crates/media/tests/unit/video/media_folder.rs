use crate::video::media_folder::{CONVERTING_FOLDER, tidy_media_folder};
use model::MediaId;

#[test]
fn leftovers_are_tidied_away_and_recorded_videos_kept() {
    let media = std::env::temp_dir().join(format!("media-tidy-{}", std::process::id()));
    let converting = media.join(CONVERTING_FOLDER);
    std::fs::create_dir_all(&converting).expect("temp folder");
    let kept = "a1".repeat(16);
    let waiting = "b2".repeat(16);
    let orphan = "c3".repeat(16);
    for file in [
        format!("{kept}.mp4"),
        format!(".{kept}.mp4.partial"),
        format!("{orphan}.mov"),
        "notes.txt".to_string(),
    ] {
        std::fs::write(media.join(file), b"x").expect("writes");
    }
    std::fs::write(converting.join(format!("{waiting}.webm")), b"x").expect("writes");
    std::fs::write(converting.join(format!("{orphan}.webm")), b"x").expect("writes");
    let recorded = |id: &MediaId| match id.as_str() {
        id if id == kept => Some(format!("{kept}.mp4")),
        id if id == waiting => Some(format!("{CONVERTING_FOLDER}/{waiting}.webm")),
        _ => None,
    };
    assert_eq!(tidy_media_folder(&media, recorded), 4);
    assert!(media.join(format!("{kept}.mp4")).is_file());
    assert!(
        converting.join(format!("{waiting}.webm")).is_file(),
        "still waiting"
    );
    assert!(!converting.join(format!("{orphan}.webm")).exists());
    assert!(!media.join(format!("{orphan}.mov")).exists());
    // Nothing waiting any more: the converting folder goes too.
    let none = |id: &MediaId| (id.as_str() == kept).then(|| format!("{kept}.mp4"));
    tidy_media_folder(&media, none);
    assert!(!converting.exists());
    let _ = std::fs::remove_dir_all(&media);
}
