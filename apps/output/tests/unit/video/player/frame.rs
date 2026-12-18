use super::colors_of;
use crate::gpu::yuv::YuvColors;
use gstreamer_video as gst_video;

fn info(height: u32, colorimetry: Option<&str>) -> gst_video::VideoInfo {
    gstreamer::init().expect("GStreamer starts");
    let mut builder = gst_video::VideoInfo::builder(gst_video::VideoFormat::Nv12, 320, height);
    let parsed;
    if let Some(text) = colorimetry {
        parsed = text
            .parse::<gst_video::VideoColorimetry>()
            .expect("a colorimetry");
        builder = builder.colorimetry(&parsed);
    }
    builder.build().expect("a video info")
}

#[test]
fn colors_follow_the_stream_or_its_size() {
    assert_eq!(colors_of(&info(1080, Some("bt709"))), YuvColors::BT709);
    assert_eq!(colors_of(&info(1080, Some("bt601"))), YuvColors::BT601);
    assert_eq!(colors_of(&info(2160, Some("bt2020"))), YuvColors::BT2020);
    // JPEG-style: BT.601, full range.
    assert_eq!(
        colors_of(&info(480, Some("1:4:0:0"))),
        YuvColors {
            full_range: true,
            ..YuvColors::BT601
        }
    );
}
