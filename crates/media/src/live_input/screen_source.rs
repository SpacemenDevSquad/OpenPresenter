//! Capturing a display, on each system.

use crate::live_input::error::LiveInputError;
use gstreamer as gst;

#[cfg(target_os = "macos")]
/// A source capturing display `index` (macOS, Windows) or the area `rect`
/// (Linux), with the pointer if `pointer`.
pub fn screen_source(
    index: u64,
    _rect: (i32, i32, u32, u32),
    pointer: bool,
) -> Result<gst::Element, LiveInputError> {
    Ok(gst::ElementFactory::make("avfvideosrc")
        .property("capture-screen", true)
        .property("capture-screen-cursor", pointer)
        .property("device-index", i32::try_from(index)?)
        .build()?)
}

#[cfg(target_os = "windows")]
/// A source capturing display `index` (macOS, Windows) or the area `rect`
/// (Linux), with the pointer if `pointer`.
pub fn screen_source(
    index: u64,
    _rect: (i32, i32, u32, u32),
    pointer: bool,
) -> Result<gst::Element, LiveInputError> {
    Ok(gst::ElementFactory::make("d3d11screencapturesrc")
        .property("monitor-handle", index)
        .property("show-cursor", pointer)
        .build()?)
}

#[cfg(target_os = "linux")]
/// A source capturing display `index` (macOS, Windows) or the area `rect`
/// (Linux), with the pointer if `pointer`.
pub fn screen_source(
    _index: u64,
    rect: (i32, i32, u32, u32),
    pointer: bool,
) -> Result<gst::Element, LiveInputError> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Err(LiveInputError(
            "Wayland doesn't let apps capture a display".into(),
        ));
    }
    let (left, top, width, height) = rect;
    let (left, top) = (u32::try_from(left)?, u32::try_from(top)?);
    Ok(gst::ElementFactory::make("ximagesrc")
        .property("startx", left)
        .property("starty", top)
        .property("endx", left + width.saturating_sub(1))
        .property("endy", top + height.saturating_sub(1))
        .property("show-pointer", pointer)
        .property("use-damage", false)
        .build()?)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
/// A source capturing display `index` (macOS, Windows) or the area `rect`
/// (Linux), with the pointer if `pointer`.
pub fn screen_source(
    _index: u64,
    _rect: (i32, i32, u32, u32),
    _pointer: bool,
) -> Result<gst::Element, LiveInputError> {
    Err(LiveInputError("no display capture on this system".into()))
}
