use crate::audio::output::{AudioOutput, Route};
use gstreamer::prelude::*;

#[test]
fn the_default_output_needs_no_device() {
    let output = AudioOutput::default();
    assert_eq!(output.route(), Route::Default);
    assert!(output.sink().is_none(), "playbin picks the default");
}

#[test]
fn a_device_that_isnt_plugged_in_plays_nothing() {
    if media::gstreamer_setup::init().is_err() {
        return;
    }
    let mut output = AudioOutput::default();
    let (sender, found) = std::sync::mpsc::channel();
    output.choose(Some("no such device".into()), move || {
        let _ = sender.send(());
    });
    found
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the devices are listed");
    assert_eq!(output.route(), Route::Silent);
    let sink = output.sink().expect("a silent sink");
    assert_eq!(
        sink.factory().map(|factory| factory.name().to_string()),
        Some("fakesink".into())
    );
}
