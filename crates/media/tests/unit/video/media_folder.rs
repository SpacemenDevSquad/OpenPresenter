use crate::video::media_folder::{CONVERTING_FOLDER, tidy_media_folder};
use model::MediaId;

#[test]
fn leftovers_are_tidied_away_and_recorded_videos_kept() {
    let media = std::env::temp_dir().join(format!("media-tidy-{}", std::process::id()));
    let videos = media.join("videos");
    let converting = videos.join(CONVERTING_FOLDER);
    let sounds = media.join("sounds");
    std::fs::create_dir_all(&converting).expect("temp folder");
    std::fs::create_dir_all(&sounds).expect("temp folder");
    let kept = "a1".repeat(16);
    let waiting = "b2".repeat(16);
    let orphan = "c3".repeat(16);
    let sound = "d4".repeat(16);
    for file in [
        format!("{kept}.mp4"),
        format!(".{kept}.mp4.partial"),
        format!("{orphan}.mov"),
        "notes.txt".to_string(),
    ] {
        std::fs::write(videos.join(file), b"x").expect("writes");
    }
    std::fs::write(converting.join(format!("{waiting}.webm")), b"x").expect("writes");
    std::fs::write(converting.join(format!("{orphan}.webm")), b"x").expect("writes");
    std::fs::write(sounds.join(format!("{sound}.m4a")), b"x").expect("writes");
    std::fs::write(sounds.join(format!("{orphan}.mp3")), b"x").expect("writes");
    let recorded = |id: &MediaId| match id.as_str() {
        id if id == kept => Some(format!("videos/{kept}.mp4")),
        id if id == waiting => Some(format!("videos/{CONVERTING_FOLDER}/{waiting}.webm")),
        id if id == sound => Some(format!("sounds/{sound}.m4a")),
        _ => None,
    };
    assert_eq!(tidy_media_folder(&media, recorded), 5);
    assert!(videos.join(format!("{kept}.mp4")).is_file());
    assert!(
        converting.join(format!("{waiting}.webm")).is_file(),
        "still waiting"
    );
    assert!(sounds.join(format!("{sound}.m4a")).is_file());
    assert!(!converting.join(format!("{orphan}.webm")).exists());
    assert!(!videos.join(format!("{orphan}.mov")).exists());
    assert!(!sounds.join(format!("{orphan}.mp3")).exists());
    // Nothing waiting any more: the converting folder goes too.
    let none = |id: &MediaId| (id.as_str() == kept).then(|| format!("videos/{kept}.mp4"));
    tidy_media_folder(&media, none);
    assert!(!converting.exists());
    let _ = std::fs::remove_dir_all(&media);
}
