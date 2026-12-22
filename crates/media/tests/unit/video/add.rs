use crate::video::add::add_audio;
use crate::video::convert::convert_video;
use crate::video::encoders::AUDIO_ENCODERS;
use crate::video::max_resolution::MaxResolution;
use crate::video::probe::probe_audio;
use crate::video::test_support::make_test_file;
use gstreamer as gst;
use model::{MediaKind, MediaState};
use std::path::Path;

/// Converts a sound file to AAC in M4A and checks it (ADR-0012).
fn check_sound(source: &Path, folder: &Path) {
    let media = folder.join("media");
    let added = add_audio(source, &media, true, |_| None).expect("adds");
    assert_eq!(added.kind, MediaKind::Audio);
    assert_eq!(added.state, MediaState::Converting);
    assert!(added.duration_ms > 500, "{}", added.duration_ms);
    let converted = convert_video(&added, &media, MaxResolution::UHD, |_| {}).expect("converts");
    assert_eq!(converted.kind, MediaKind::Audio);
    assert_eq!(converted.file, format!("sounds/{}.m4a", added.id.as_str()));
    let stored = probe_audio(&media.join(&converted.file)).expect("reads back");
    assert!(stored.aac, "stored as AAC");
    assert!(
        stored.duration_ms + 200 >= added.duration_ms,
        "{} vs {}",
        stored.duration_ms,
        added.duration_ms
    );
    // AAC added again is only rewritten.
    let again = folder.join("again.m4a");
    std::fs::copy(media.join(&converted.file), &again).expect("copies");
    let waiting = add_audio(&again, &folder.join("media2"), true, |_| None).expect("adds");
    convert_video(&waiting, &folder.join("media2"), MaxResolution::UHD, |_| {}).expect("rewrites");
}

#[test]
fn a_sound_becomes_aac_in_m4a() {
    if crate::gstreamer_setup::init().is_err()
        || AUDIO_ENCODERS
            .iter()
            .all(|name| gst::ElementFactory::find(name).is_none())
    {
        return; // No GStreamer or AAC encoder here (CI): nothing to check.
    }
    let folder = std::env::temp_dir().join(format!("media-sound-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let wav = folder.join("tone.wav");
    let made = make_test_file(
        "audiotestsrc num-buffers=100 ! audioconvert ! wavenc ! filesink name=sink",
        &wav,
        30,
    );
    if made {
        check_sound(&wav, &folder);
    }
    assert!(add_audio(&folder.join("missing.mp3"), &folder, true, |_| None).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

/// Set `OPENPRESENTER_AUDIO_SAMPLE` to a sound file (an MP3, say) to
/// convert it. Skipped when it isn't set (as in CI).
#[test]
fn a_real_sound_converts_when_available() {
    let Some(path) = std::env::var_os("OPENPRESENTER_AUDIO_SAMPLE") else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("media-real-sound-{}", std::process::id()));
    let started = std::time::Instant::now();
    check_sound(Path::new(&path), &folder);
    eprintln!("converted in {:.1} s", started.elapsed().as_secs_f32());
    let _ = std::fs::remove_dir_all(&folder);
}
