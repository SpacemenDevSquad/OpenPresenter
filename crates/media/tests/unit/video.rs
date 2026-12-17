use crate::error::MediaError;
use crate::video::add::add_video;
use crate::video::convert::convert_video;

#[test]
fn something_that_isnt_a_video_is_refused() {
    let folder = std::env::temp_dir().join(format!("media-video-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join("notes.mp4");
    std::fs::write(&path, b"not really a video").expect("writes");
    assert!(matches!(
        add_video(&path, &folder.join("media"), true, |_| None),
        Err(MediaError::NotAVideo(_))
    ));
    assert!(!folder.join("media").exists(), "nothing was copied");
    let _ = std::fs::remove_dir_all(folder);
}

/// Real videos are big and often private: set `OPENPRESENTER_VIDEO_SAMPLES`
/// to a folder of them to add and convert each in a temporary media folder
/// (deleted afterwards). Skipped when the variable isn't set (as in CI).
/// Converting a long video takes a while.
#[test]
fn real_videos_convert_when_available() {
    let Some(samples) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
        return;
    };
    let media = std::env::temp_dir().join(format!("media-videos-{}", std::process::id()));
    let mut converted = 0;
    for entry in std::fs::read_dir(samples)
        .expect("the folder exists")
        .flatten()
    {
        let path = entry.path();
        let started = std::time::Instant::now();
        let added = add_video(&path, &media, true, |_| None).expect("adds");
        let stored =
            convert_video(&added, &media, crate::MaxResolution::UHD, |_| {}).expect("converts");
        eprintln!(
            "{}x{}, {} s, {} in {:.1} s",
            stored.width,
            stored.height,
            stored.duration_ms / 1000,
            stored.file,
            started.elapsed().as_secs_f32()
        );
        assert!(media.join(&stored.file).is_file());
        converted += 1;
    }
    let _ = std::fs::remove_dir_all(&media);
    assert!(converted > 0, "no videos in the folder");
}
