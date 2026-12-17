use crate::elements::audio::AudioBox;
use crate::elements::element::Element;
use crate::elements::media::{images_used, media_used, videos_used};
use crate::elements::video::{VideoBox, VideoSkip, play_parts};
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::stored_media::{ImageId, MediaHasher, MediaId};

#[test]
fn skips_leave_parts_out() {
    let skip = |start_ms, end_ms| VideoSkip { start_ms, end_ms };
    assert_eq!(play_parts(0, None, &[]), [(0, None)]);
    assert_eq!(
        play_parts(
            1_000,
            Some(9_000),
            &[skip(6_000, 7_000), skip(2_000, 3_000)]
        ),
        [
            (1_000, Some(2_000)),
            (3_000, Some(6_000)),
            (7_000, Some(9_000))
        ],
        "sorted"
    );
    assert_eq!(
        play_parts(2_000, None, &[skip(0, 3_000), skip(8_000, 20_000)]),
        [(3_000, Some(8_000)), (20_000, None)],
        "a skip over the start moves it; one to the video's end can't be known"
    );
    assert_eq!(
        play_parts(0, Some(5_000), &[skip(4_000, 6_000), skip(5_500, 7_000)]),
        [(0, Some(4_000))],
        "a skip over the end ends it; skips after it are ignored"
    );
    assert_eq!(
        play_parts(0, Some(5_000), &[skip(1_000, 3_000), skip(2_000, 4_000)]),
        [(0, Some(1_000)), (4_000, Some(5_000))],
        "overlapping skips join"
    );
    assert_eq!(play_parts(1_000, Some(2_000), &[skip(0, 3_000)]), []);
}

fn id_for_brightness() -> MediaId {
    MediaId::from_hex(&"9a".repeat(16)).expect("hex")
}

#[test]
fn video_names_match_picture_names_and_are_listed_once() {
    let mut hasher = MediaHasher::default();
    hasher.update(b"some ");
    hasher.update(b"video bytes");
    let id = hasher.finish();
    assert_eq!(id.as_str(), ImageId::of(b"some video bytes").as_str());
    assert_eq!(MediaId::from_hex(id.as_str()), Some(id.clone()));
    let size = SlideSize::default();
    let mut slide = Slide::default();
    for _ in 0..2 {
        slide.elements.push(Element::Video(VideoBox::new_on(
            size,
            id.clone(),
            1920,
            1080,
        )));
    }
    assert_eq!(media_used([&slide]), [id]);
    let mut video = VideoBox::new_on(size, id_for_brightness(), 1920, 1080);
    assert_eq!(video.brightness_factor(), 1.0, "50% is as recorded");
    video.brightness = 0;
    assert_eq!(video.brightness_factor(), 0.0);
    video.brightness = 100;
    assert_eq!(video.brightness_factor(), 2.0);
    assert_eq!((video.start_ms, video.end_ms), (0, None), "plays it all");
    assert_eq!(video.play_parts(), [(0, None)]);
    // A sound (ADR-0012): a fixed-size icon, listed with the videos.
    let audio = AudioBox::new_on(size, id_for_brightness());
    assert_eq!(
        (audio.frame.width, audio.frame.height),
        (AudioBox::ICON_SIZE, AudioBox::ICON_SIZE)
    );
    assert_eq!(audio.volume_factor(), 1.0);
    let mut with_audio = Slide::default();
    with_audio.elements.push(Element::Audio(audio.clone()));
    assert_eq!(
        media_used([&with_audio]),
        std::slice::from_ref(&audio.media)
    );
    assert!(
        videos_used([&with_audio]).is_empty(),
        "a sound isn't a video"
    );
    let scaled = Element::Audio(audio.clone()).scaled(2.0, 2.0, 2.0);
    assert_eq!(
        (scaled.frame().width, scaled.frame().x),
        (AudioBox::ICON_SIZE, audio.frame.x * 2),
        "the icon moves but keeps its size"
    );
    assert_eq!(video.volume_factor(), 1.0, "as recorded");
    video.volume = 0;
    assert_eq!(video.volume_factor(), 0.0);
    video.volume = 100;
    assert_eq!(video.volume_factor(), 2.0);
    assert!(images_used([&slide]).is_empty());
}
