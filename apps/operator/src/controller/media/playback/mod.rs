//! The Playback window (ADR-0011): how a video plays, chosen
//! while watching it.
//!
//! The editor's VIDEO section → Playback… opens a separate window that
//! plays the selected video (with its sound, through
//! [`media::VideoPreview`]) at the video's volume (ADR-0011). A timebar
//! shows the whole video, with a bar at the start and the end: drag them or
//! type the times. **Skips** (red on the timebar) are parts left out: Add
//! Skip adds one at the play line, their bars can be dragged, and a
//! selected one's times typed or removed. The preview plays only what the
//! slide will: between the bars, without the skips (and loops there with
//! Loop ticked). Done saves the times, skips, Loop and volume on the video
//! element; Cancel or closing the window throws them away.
//!
//! The preview plays one part at a time, told where to stop; when a part
//! ends, the next starts (a short jump in the preview; on the output it is
//! seamless).
//!
//! While the window is open, its video's waiting copy is kept even if the
//! video finishes converting meanwhile (it is the file being previewed);
//! it is deleted when the window closes, unless the video is live then.

pub(crate) mod controls;
pub(crate) mod session;
pub(crate) mod times;
pub(crate) mod trimming;
pub(crate) mod window;

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/playback.rs"]
mod tests;
