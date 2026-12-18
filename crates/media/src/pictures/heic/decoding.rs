//! Decoding a HEIC picture's tiles with GStreamer's HEVC decoder
//! (`avdec_h265`, from the `libav` plugin every installer carries for
//! videos), then putting them together.

use crate::MediaError;
use crate::pictures::heic::container::Layout;
use crate::pictures::heic::pixels::{Colors, apply, place};
use gstreamer::prelude::*;
use image::RgbaImage;
use std::time::{Duration, Instant};
use {gstreamer as gst, gstreamer_app as gst_app, gstreamer_video as gst_video};

/// How long decoding may take before it is given up: a 12-megapixel iPhone
/// photo takes well under a second.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The decoded formats read (`pixels::place` reads any planar YUV or gray
/// one; these are what the decoder makes, so nothing is converted).
const FORMATS: [gst_video::VideoFormat; 8] = [
    gst_video::VideoFormat::I420,
    gst_video::VideoFormat::I42010le,
    gst_video::VideoFormat::Y42b,
    gst_video::VideoFormat::I42210le,
    gst_video::VideoFormat::Y444,
    gst_video::VideoFormat::Y44410le,
    gst_video::VideoFormat::Gray8,
    gst_video::VideoFormat::Gray16Le,
];

/// The picture `layout` describes, upright and cropped.
pub(crate) fn decode(layout: &Layout) -> Result<RgbaImage, MediaError> {
    crate::gstreamer_setup::init().map_err(|_| MediaError::HeicUnsupported)?;
    if gst::ElementFactory::find("avdec_h265").is_none()
        || gst::ElementFactory::find("h265parse").is_none()
    {
        return Err(MediaError::HeicUnsupported);
    }
    let failed =
        |what: &str| MediaError::Convert(format!("couldn't decode the HEIC picture ({what})"));
    let pipeline = gst::parse::launch(
        "appsrc name=source format=time ! h265parse ! avdec_h265 ! videoconvert ! appsink name=sink sync=false",
    )
    .map_err(|_| MediaError::HeicUnsupported)?
    .downcast::<gst::Pipeline>()
    .map_err(|_| failed("pipeline"))?;
    let stopper = Stopper(pipeline.clone());
    let source = pipeline
        .by_name("source")
        .and_then(|element| element.downcast::<gst_app::AppSrc>().ok())
        .ok_or_else(|| failed("source"))?;
    let sink = pipeline
        .by_name("sink")
        .and_then(|element| element.downcast::<gst_app::AppSink>().ok())
        .ok_or_else(|| failed("sink"))?;
    source.set_caps(Some(
        &gst::Caps::builder("video/x-h265")
            .field("stream-format", "hvc1")
            .field("alignment", "au")
            .field("codec_data", gst::Buffer::from_slice(layout.codec.clone()))
            .build(),
    ));
    sink.set_caps(Some(
        &gst_video::VideoCapsBuilder::new()
            .format_list(FORMATS)
            .build(),
    ));
    pipeline
        .set_state(gst::State::Playing)
        .map_err(|_| failed("start"))?;
    for (index, tile) in layout.tiles.iter().enumerate() {
        let mut buffer = gst::Buffer::from_slice(tile.clone());
        // Each tile is a picture of its own, one after another.
        let at = gst::ClockTime::from_mseconds(index as u64 * 40);
        buffer.make_mut().set_pts(at);
        source.push_buffer(buffer).map_err(|_| failed("a tile"))?;
    }
    source.end_of_stream().map_err(|_| failed("the end"))?;

    let mut picture = RgbaImage::new(layout.width, layout.height);
    let bus = pipeline.bus().ok_or_else(|| failed("bus"))?;
    let started = Instant::now();
    let mut decoded = 0;
    loop {
        if let Some(sample) = sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) {
            let column = decoded as u32 % layout.columns;
            let row = decoded as u32 / layout.columns;
            draw(&sample, layout, &mut picture, column, row).map_err(|_| failed("a tile"))?;
            decoded += 1;
            continue;
        }
        if sink.is_eos() {
            break;
        }
        if let Some(message) = bus.pop_filtered(&[gst::MessageType::Error])
            && let gst::MessageView::Error(error) = message.view()
        {
            return Err(failed(&error.error().to_string()));
        }
        if started.elapsed() > TIMEOUT {
            return Err(failed("it took too long"));
        }
    }
    drop(stopper);
    if decoded != layout.tiles.len() {
        return Err(failed("some tiles are missing"));
    }
    Ok(layout
        .turns
        .iter()
        .fold(picture, |picture, turn| apply(picture, *turn)))
}

/// One decoded tile into its place.
fn draw(
    sample: &gst::Sample,
    layout: &Layout,
    picture: &mut RgbaImage,
    column: u32,
    row: u32,
) -> Result<(), gst::glib::BoolError> {
    let missing = || gst::glib::bool_error!("an empty sample");
    let caps = sample.caps().ok_or_else(missing)?;
    let buffer = sample.buffer().ok_or_else(missing)?;
    let info = gst_video::VideoInfo::from_caps(caps)?;
    let frame =
        gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info).map_err(|_| missing())?;
    let colors = layout
        .colors
        .unwrap_or_else(|| Colors::of_stream(&info.colorimetry()));
    place(
        &frame,
        colors,
        picture,
        column * layout.tile_width,
        row * layout.tile_height,
    )
}

/// Stops the pipeline however decoding ends.
struct Stopper(gst::Pipeline);

impl Drop for Stopper {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}
