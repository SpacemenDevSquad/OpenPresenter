use super::{CHOICES, from_setting, name, to_setting};
use protocol::VideoDecoder;

#[test]
fn every_choice_is_saved_and_read_back() {
    for choice in CHOICES {
        assert_eq!(from_setting(to_setting(choice)), choice);
    }
    assert_eq!(from_setting(""), VideoDecoder::Auto);
    assert_eq!(
        from_setting("gpu"),
        VideoDecoder::Auto,
        "anything else is Auto"
    );
}

#[test]
fn the_menu_names_this_systems_hardware_decoders() {
    assert_eq!(name(VideoDecoder::Auto), "Auto");
    assert!(name(VideoDecoder::Hardware).starts_with("Hardware ("));
    #[cfg(target_os = "macos")]
    assert_eq!(name(VideoDecoder::Hardware), "Hardware (VideoToolbox)");
    assert_eq!(name(VideoDecoder::Software), "Software");
}
