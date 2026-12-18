//! Where a video's pictures arrive: an app sink that keeps only the newest
//! and wakes the window thread to show it.

use crate::video::player::frame;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use {gstreamer as gst, gstreamer_app as gst_app, gstreamer_video as gst_video};

/// The app sink: each picture goes into `latest`, and `wake` is called.
/// Pictures a paused video stops on (after a jump with Show's bar) count
/// too, once `started` is set: before that, a trimmed video stops on its
/// file's first picture, which isn't one of its parts.
pub(crate) fn video_sink(
    size: Option<(u32, u32)>,
    latest: Arc<Mutex<Option<gst::Sample>>>,
    started: Arc<AtomicBool>,
    wake: impl Fn() + Send + Sync + 'static,
) -> gst_app::AppSink {
    // The decoder's own planes, turned into RGB on the GPU (ADR-0011):
    // nothing is converted here unless the decoder makes another format
    // (10-bit, say).
    let mut caps = gst_video::VideoCapsBuilder::new().format_list(frame::VIDEO_FORMATS);
    if let Some((width, height)) = size {
        caps = caps
            .width(width.max(2) as i32)
            .height(height.max(2) as i32)
            .pixel_aspect_ratio(gst::Fraction::new(1, 1));
    }
    let sink = gst_app::AppSink::builder()
        .caps(&caps.build())
        // Behind? Show the newest picture, never a queue of old ones.
        .max_buffers(1)
        .drop(true)
        .build();
    let store = latest.clone();
    let wake = Arc::new(wake);
    let wake_paused = wake.clone();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Ok(mut latest) = store.lock() {
                    *latest = Some(sample);
                }
                wake();
                Ok(gst::FlowSuccess::Ok)
            })
            .new_preroll(move |sink| {
                let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Eos)?;
                if started.load(Ordering::Relaxed)
                    && let Ok(mut latest) = latest.lock()
                {
                    *latest = Some(sample);
                    wake_paused();
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    sink
}
