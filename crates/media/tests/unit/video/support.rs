//! What the tests beside it share.

use crate::video::pipelines::path_text;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::Path;

/// Runs `description` (a pipeline ending in `filesink name=sink`) to
/// write `path`, waiting up to `seconds`. The path is set as a property,
/// not written into the description: there, a Windows path's
/// backslashes would be read as escapes and the file would land
/// elsewhere. Returns false if it couldn't be made.
pub(crate) fn make_test_file(description: &str, path: &Path, seconds: u64) -> bool {
    let made = (|| {
        let pipeline = gst::parse::launch(description)
            .ok()?
            .downcast::<gst::Bin>()
            .ok()?;
        pipeline
            .by_name("sink")?
            .set_property("location", path_text(path));
        pipeline.set_state(gst::State::Playing).ok()?;
        let done = pipeline.bus()?.timed_pop_filtered(
            gst::ClockTime::from_seconds(seconds),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        );
        let _ = pipeline.set_state(gst::State::Null);
        done.filter(|message| message.type_() == gst::MessageType::Eos)
    })();
    made.is_some()
}
