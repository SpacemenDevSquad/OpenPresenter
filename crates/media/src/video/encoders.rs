//! The encoders each system has.

/// The computer's own H.264 encoders, best first (ADR-0011).
#[cfg(target_os = "macos")]
pub(crate) const VIDEO_ENCODERS: &[&str] = &["vtenc_h264_hw", "vtenc_h264"];

#[cfg(target_os = "windows")]
pub(crate) const VIDEO_ENCODERS: &[&str] = &["mfh264enc", "nvh264enc", "qsvh264enc", "amfh264enc"];

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) const VIDEO_ENCODERS: &[&str] = &["vah264enc", "vaapih264enc", "v4l2h264enc"];

/// AAC encoders for the sound, best first.
#[cfg(target_os = "macos")]
pub(crate) const AUDIO_ENCODERS: &[&str] = &["atenc"];

#[cfg(target_os = "windows")]
pub(crate) const AUDIO_ENCODERS: &[&str] = &["mfaacenc"];

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) const AUDIO_ENCODERS: &[&str] = &["avenc_aac", "fdkaacenc", "voaacenc"];
