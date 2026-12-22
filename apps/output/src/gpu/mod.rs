//! Everything that talks to the GPU: one shared device, one surface per
//! output window, slide textures, the crossfade and corner badges (the
//! debug overlay and the ✕ that removes a display).
//!
//! Slides arrive here already drawn (see `prerender`). The GPU only blends
//! two textures per window, which even old integrated graphics do easily at
//! 60 fps.
//!
//! - [`Gpu`](crate::gpu::device::Gpu) is shared: device, queue, pipelines, uploaded slide textures.
//! - [`OutputSurface`](crate::gpu::surface::OutputSurface) belongs to one window: its surface and what it is
//!   currently blending. Its frame buffers are fetched on a thread of its
//!   own (`presenter`, through `window_surface`), so each display keeps its
//!   own refresh rate.

pub(crate) mod badge;
pub(crate) mod composer;
pub(crate) mod device;
pub(crate) mod frame_stats;
pub(crate) mod pipelines;
pub(crate) mod presenter;
pub(crate) mod preview;
pub(crate) mod preview_header;
pub(crate) mod surface;
pub(crate) mod textures;
pub(crate) mod window_surface;
pub(crate) mod yuv;

#[cfg(test)]
#[path = "../../tests/unit/gpu.rs"]
mod tests;
