//! Capturing a display, on each system.

use crate::live_input::Screen;
use gstreamer as gst;

#[cfg(target_os = "macos")]
pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
    Ok(gst::ElementFactory::make("avfvideosrc")
        .property("capture-screen", true)
        .property("capture-screen-cursor", screen.pointer)
        .property("device-index", i32::try_from(screen.index)?)
        .build()?)
}

#[cfg(target_os = "windows")]
pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
    Ok(gst::ElementFactory::make("d3d11screencapturesrc")
        .property("monitor-handle", screen.index)
        .property("show-cursor", screen.pointer)
        .build()?)
}

#[cfg(target_os = "linux")]
pub fn screen_source(screen: Screen) -> anyhow::Result<gst::Element> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        anyhow::bail!("Wayland doesn't let apps capture a display");
    }
    let (left, top, width, height) = screen.rect;
    let (left, top) = (u32::try_from(left)?, u32::try_from(top)?);
    Ok(gst::ElementFactory::make("ximagesrc")
        .property("startx", left)
        .property("starty", top)
        .property("endx", left + width.saturating_sub(1))
        .property("endy", top + height.saturating_sub(1))
        .property("show-pointer", screen.pointer)
        .property("use-damage", false)
        .build()?)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn screen_source(_screen: Screen) -> anyhow::Result<gst::Element> {
    anyhow::bail!("no display capture on this system")
}
