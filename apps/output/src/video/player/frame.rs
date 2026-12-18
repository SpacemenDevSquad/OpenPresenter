//! A decoded picture, ready to copy to the GPU: a video's YUV planes, or a
//! live picture's RGBA (ADR-0013).

use crate::gpu::yuv::{PlaneLayout, YuvColors, YuvFrame};
use gstreamer_video::prelude::*;
use {gstreamer as gst, gstreamer_video as gst_video};

/// What videos' app sinks accept: the planes decoders make, so nothing is
/// converted on the processor (ADR-0011). NV12 first: hardware decoders
/// make it.
pub(crate) const VIDEO_FORMATS: [gst_video::VideoFormat; 2] =
    [gst_video::VideoFormat::Nv12, gst_video::VideoFormat::I420];

/// A decoded picture.
pub struct Frame {
    pub(crate) sample: gst::Sample,
}

/// A picture's pixels, borrowed from its frame.
pub enum Pixels<'a> {
    /// RGBA, this many bytes per row (live pictures).
    Rgba { stride: u32, rgba: &'a [u8] },
    /// A video's planes, for the GPU to convert.
    Yuv(YuvFrame<'a>),
}

impl Frame {
    /// A picture from an app sink.
    pub(crate) fn from_sample(sample: gst::Sample) -> Self {
        Self { sample }
    }

    /// Width, height and the pixels; nothing if the sample can't be read.
    pub fn with_pixels(&self, use_pixels: impl FnOnce(u32, u32, Pixels<'_>)) {
        let (Some(buffer), Some(caps)) = (self.sample.buffer(), self.sample.caps()) else {
            return;
        };
        let Ok(info) = gst_video::VideoInfo::from_caps(caps) else {
            return;
        };
        let Ok(frame) = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info) else {
            return;
        };
        let (width, height) = (frame.width(), frame.height());
        let plane = |index: u32| frame.plane_data(index).unwrap_or(&[]);
        let stride = |index: usize| {
            frame
                .plane_stride()
                .get(index)
                .map_or(0, |stride| (*stride).max(0) as u32)
        };
        let layout = match info.format() {
            gst_video::VideoFormat::Nv12 => PlaneLayout::Nv12,
            gst_video::VideoFormat::I420 => PlaneLayout::I420,
            _ => {
                use_pixels(
                    width,
                    height,
                    Pixels::Rgba {
                        stride: stride(0),
                        rgba: plane(0),
                    },
                );
                return;
            }
        };
        let third = if layout == PlaneLayout::I420 {
            plane(2)
        } else {
            &[]
        };
        use_pixels(
            width,
            height,
            Pixels::Yuv(YuvFrame {
                layout,
                width,
                height,
                planes: [plane(0), plane(1), third],
                strides: [stride(0), stride(1), stride(2)],
                colors: colors_of(&info),
            }),
        );
    }
}

/// How the frame's colors are stored, as its caps say. Unknown: BT.709 for
/// HD, BT.601 for smaller, in video range, as players assume.
pub(crate) fn colors_of(info: &gst_video::VideoInfo) -> YuvColors {
    let colorimetry = info.colorimetry();
    let mut colors = match colorimetry.matrix() {
        gst_video::VideoColorMatrix::Bt709 => YuvColors::BT709,
        gst_video::VideoColorMatrix::Bt601 => YuvColors::BT601,
        gst_video::VideoColorMatrix::Bt2020 => YuvColors::BT2020,
        gst_video::VideoColorMatrix::Smpte240m => YuvColors {
            red_weight: 0.212,
            blue_weight: 0.087,
            full_range: false,
        },
        _ if info.height() >= 720 => YuvColors::BT709,
        _ => YuvColors::BT601,
    };
    colors.full_range = colorimetry.range() == gst_video::VideoColorRange::Range0_255;
    colors
}

#[cfg(test)]
#[path = "../../../tests/unit/video/player/frame.rs"]
mod tests;
