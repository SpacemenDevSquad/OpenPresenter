use crate::video::add::add_video;
use crate::video::convert::convert_video;
use crate::video::encoders::VIDEO_ENCODERS;
use crate::video::max_resolution::MaxResolution;
use crate::video::media_folder::{CONVERTING_FOLDER, remove_waiting_copy};
use crate::video::probe::probe;
use crate::video::test_support::make_test_file;
use gstreamer as gst;
use model::{MediaId, MediaKind, MediaState, StoredMedia};
use std::path::{Path, PathBuf};

/// Makes a short WebM (VP8 picture, Vorbis sound) with GStreamer's
/// test sources, or `None` if this computer can't.
fn test_webm(folder: &Path, seconds: u32) -> Option<PathBuf> {
    crate::gstreamer_setup::init().ok()?;
    for name in [
        "videotestsrc",
        "vp8enc",
        "audiotestsrc",
        "vorbisenc",
        "webmmux",
    ] {
        gst::ElementFactory::find(name)?;
    }
    let path = folder.join("test.webm");
    let frames = seconds * 30;
    let description = format!(
        "videotestsrc num-buffers={frames} ! video/x-raw,width=640,height=360,framerate=30/1 \
             ! vp8enc deadline=1 ! queue ! mux. \
             audiotestsrc num-buffers={} ! audioconvert ! vorbisenc ! queue ! mux. \
             webmmux name=mux ! filesink name=sink",
        seconds * 44100 / 1024,
    );
    make_test_file(&description, &path, 60).then_some(path)
}

#[test]
fn a_poster_is_a_picture_from_the_video() {
    let folder = std::env::temp_dir().join(format!("media-poster-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let Some(webm) = test_webm(&folder, 2) else {
        let _ = std::fs::remove_dir_all(&folder);
        return; // No WebM encoder here: nothing to check.
    };
    let poster = crate::video_poster(&webm, 640, 360, 2000).expect("a poster");
    assert_eq!(poster.kind, model::ImageKind::WebP);
    assert_eq!((poster.width, poster.height), (640, 360));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_webm_waits_then_becomes_h264_mp4_under_the_same_name() {
    let folder = std::env::temp_dir().join(format!("media-convert-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let Some(webm) = test_webm(&folder, 2) else {
        let _ = std::fs::remove_dir_all(&folder);
        return;
    };
    if VIDEO_ENCODERS
        .iter()
        .all(|name| gst::ElementFactory::find(name).is_none())
    {
        let _ = std::fs::remove_dir_all(&folder);
        return; // No encoder here (CI): nothing to check.
    }
    let media = folder.join("media");
    // Added: a copy waits to be converted.
    let added = add_video(&webm, &media, true, |_| None).expect("adds");
    assert_eq!(added.state, MediaState::Converting);
    assert!(added.file.starts_with("videos/converting/") && added.file.ends_with(".webm"));
    assert!(media.join(&added.file).is_file());
    assert_eq!((added.width, added.height), (640, 360));
    assert_eq!(added.name, "test.webm");
    // Adding it again finds the waiting copy.
    let known = added.clone();
    let again = add_video(&webm, &media, true, |id| {
        (*id == known.id).then(|| known.clone())
    })
    .expect("finds it");
    assert_eq!(again, added);
    // Converted: same name, H.264 with AAC, the waiting copy gone.
    let steps = std::cell::RefCell::new(Vec::new());
    let converted = convert_video(&added, &media, MaxResolution::UHD, |done| {
        steps.borrow_mut().push(done)
    })
    .expect("converts");
    assert_eq!(converted.id, added.id);
    assert_eq!(converted.state, MediaState::Converted);
    assert_eq!(converted.file, format!("videos/{}.mp4", added.id.as_str()));
    let kept = probe(&media.join(&converted.file)).expect("reads back");
    assert!(kept.h264, "the stored video is H.264");
    assert_eq!(kept.audio, Some(true), "its sound is AAC");
    assert!(converted.duration_ms > 1500, "{}", converted.duration_ms);
    assert_eq!(steps.borrow().last(), Some(&1.0), "progress ends at 100%");
    assert!(
        media.join(&added.file).is_file(),
        "the copy stays while it may play"
    );
    remove_waiting_copy(&media, &added.file);
    assert!(
        !media.join("videos").join(CONVERTING_FOLDER).exists(),
        "the waiting folder is cleared"
    );
    assert_eq!(
        std::fs::read_dir(media.join("videos"))
            .expect("reads")
            .count(),
        1,
        "nothing else left"
    );
    // An H.264 MP4 is only rewritten.
    let mp4 = folder.join("already.mp4");
    std::fs::copy(media.join(&converted.file), &mp4).expect("copies");
    let waiting = add_video(&mp4, &media, true, |_| None).expect("adds");
    let rewritten = convert_video(&waiting, &media, MaxResolution::UHD, |_| {}).expect("rewrites");
    remove_waiting_copy(&media, &waiting.file);
    let kept = probe(&media.join(&rewritten.file)).expect("reads back");
    assert!(kept.h264 && kept.audio == Some(true));
    // Conversion off: copied as it is.
    let original = add_video(&webm, &folder.join("plain"), false, |_| None).expect("copies");
    assert_eq!(original.state, MediaState::Original);
    assert_eq!(
        original.file,
        format!("videos/{}.webm", original.id.as_str())
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_video_that_cant_be_converted_is_kept_as_it_was() {
    let folder = std::env::temp_dir().join(format!("media-unconvertible-{}", std::process::id()));
    let media = folder.join("media");
    let converting = media.join("videos").join(CONVERTING_FOLDER);
    std::fs::create_dir_all(&converting).expect("temp folder");
    let id = MediaId::from_hex(&"12".repeat(16)).expect("hex");
    let file = format!("videos/{CONVERTING_FOLDER}/{}.mov", id.as_str());
    std::fs::write(media.join(&file), b"not a playable video").expect("writes");
    let waiting = StoredMedia {
        id: id.clone(),
        width: 1920,
        height: 1080,
        duration_ms: 1000,
        file,
        state: MediaState::Converting,
        name: "Broken.webm".into(),
        kind: MediaKind::Video,
    };
    let (kept, _error) =
        *convert_video(&waiting, &media, MaxResolution::UHD, |_| {}).expect_err("can't convert");
    assert_eq!(kept.state, MediaState::Unconvertible);
    assert_eq!(
        kept.file,
        format!("videos/{}.mov", id.as_str()),
        "moved out of the waiting folder"
    );
    assert!(media.join(&kept.file).is_file());
    assert!(!converting.exists());
    let _ = std::fs::remove_dir_all(&folder);
}
