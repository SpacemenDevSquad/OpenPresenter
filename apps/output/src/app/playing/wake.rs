//! How players reach the window thread from their own.

use crate::app::UserEvent;
use crate::app::running::Running;

impl Running {
    /// Wakes the window thread for a player's new picture, once for all
    /// players until `video_frame` has run.
    pub(crate) fn wake_for_frames(&self) -> impl Fn() + Send + Sync + 'static {
        let frames = self.proxy.clone();
        let pending = self.frames_pending.clone();
        move || {
            if !pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                let _ = frames.send_event(UserEvent::VideoFrame);
            }
        }
    }

    /// Tells the window thread that a player's sound device went away.
    pub(crate) fn tell_audio_lost(&self) -> impl Fn() + Send + Sync + 'static {
        let lost = self.proxy.clone();
        move || {
            let _ = lost.send_event(UserEvent::AudioLost);
        }
    }
}
