use crate::video::max_resolution::MaxResolution;
use crate::video::pipelines::{convert_pipeline, rewrite_pipeline};
use crate::video::probe::Probe;

#[test]
fn h264_is_rewritten_and_everything_else_converted() {
    let h264 = Probe {
        width: 1920,
        height: 1080,
        duration_ms: 1000,
        h264: true,
        audio: Some(true),
    };
    let rewrite = rewrite_pipeline(&h264);
    assert!(rewrite.contains("parsebin") && !rewrite.contains("decodebin"));
    assert!(rewrite.contains("aacparse"), "the AAC sound is kept");
    let silent = Probe {
        audio: None,
        ..h264.clone()
    };
    assert!(!rewrite_pipeline(&silent).contains("audio"));
    // Converting needs an encoder; where one exists, sound is AAC.
    if let Ok(convert) = convert_pipeline(
        &Probe {
            h264: false,
            ..h264
        },
        MaxResolution::UHD,
    ) {
        assert!(convert.contains("decodebin") && convert.contains("aacparse"));
        assert!(!convert.contains("x264"), "never a bundled encoder");
    }
}
