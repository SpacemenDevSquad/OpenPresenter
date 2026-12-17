use crate::video::preview::{PreviewEvent, VideoPreview};
use std::sync::mpsc;

/// Like the output's playback test: set `OPENPRESENTER_VIDEO_SAMPLES`
/// to a folder of videos to open each, see its first picture while
/// paused, and see a picture after a jump. Skipped when the variable
/// isn't set (as in CI).
#[test]
fn real_videos_preview_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_VIDEO_SAMPLES") else {
        return;
    };
    let mut previewed = 0;
    for entry in std::fs::read_dir(folder)
        .expect("the folder exists")
        .flatten()
    {
        let path = std::fs::canonicalize(entry.path()).expect("a real file");
        let (send, events) = mpsc::channel();
        let send = std::sync::Mutex::new(send);
        let preview = VideoPreview::open(&path, 320, 180, None, move |event| {
            let _ = send.lock().map(|send| send.send(event));
        })
        .expect("opens");
        preview.set_muted(true);
        let next_frame = || loop {
            match events
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("a picture arrives")
            {
                PreviewEvent::Frame(frame) => return frame,
                PreviewEvent::Failed(reason) => panic!("{}: {reason}", path.display()),
                PreviewEvent::Ended => {}
            }
        };
        let first = next_frame();
        assert_eq!((first.width, first.height), (320, 180));
        assert_eq!(first.rgba.len(), 320 * 180 * 4);
        preview.seek(1000, None);
        next_frame();
        assert!(preview.position_ms().is_some());
        // Plays from 1 s and stops at 1.5 s.
        preview.seek(1000, Some(1500));
        preview.play();
        let started = std::time::Instant::now();
        loop {
            match events
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("it ends")
            {
                PreviewEvent::Ended => break,
                PreviewEvent::Failed(reason) => panic!("{}: {reason}", path.display()),
                PreviewEvent::Frame(_) => {}
            }
        }
        let played = started.elapsed().as_secs_f32();
        assert!((0.3..2.0).contains(&played), "played {played:.2} s");
        previewed += 1;
    }
    assert!(previewed > 0, "no videos in the folder");
}
