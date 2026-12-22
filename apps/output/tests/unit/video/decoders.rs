use super::rank_for;
use gstreamer as gst;
use protocol::VideoDecoder;

#[test]
fn auto_keeps_every_decoders_own_rank() {
    for hardware in [true, false] {
        assert_eq!(
            rank_for(VideoDecoder::Auto, hardware, gst::Rank::PRIMARY),
            gst::Rank::PRIMARY
        );
        assert_eq!(
            rank_for(VideoDecoder::Auto, hardware, gst::Rank::NONE),
            gst::Rank::NONE
        );
    }
}

#[test]
fn hardware_ranks_software_decoders_out_and_counts_its_own() {
    assert_eq!(
        rank_for(VideoDecoder::Hardware, false, gst::Rank::PRIMARY),
        gst::Rank::NONE
    );
    let vtdec_hw = gst::Rank::PRIMARY + 1;
    assert_eq!(rank_for(VideoDecoder::Hardware, true, vtdec_hw), vtdec_hw);
    assert_eq!(
        rank_for(VideoDecoder::Hardware, true, gst::Rank::NONE),
        gst::Rank::MARGINAL,
        "one shipped ranked out still counts"
    );
}

#[test]
fn software_ranks_hardware_decoders_out() {
    assert_eq!(
        rank_for(VideoDecoder::Software, true, gst::Rank::PRIMARY),
        gst::Rank::NONE
    );
    assert_eq!(
        rank_for(VideoDecoder::Software, false, gst::Rank::PRIMARY),
        gst::Rank::PRIMARY
    );
}

#[test]
fn software_takes_a_software_decoder() {
    if crate::gstreamer_setup::init().is_err() {
        return;
    }
    super::use_decoder(VideoDecoder::Software);
    let best = gst::ElementFactory::factories_with_type(
        gst::ElementFactoryType::DECODER | gst::ElementFactoryType::MEDIA_VIDEO,
        gst::Rank::MARGINAL,
    );
    assert!(best.iter().all(|factory| {
        !factory
            .metadata(gst::ELEMENT_METADATA_KLASS)
            .is_some_and(|klass| klass.contains("Hardware"))
    }));
    assert_eq!(super::chosen(), VideoDecoder::Software);
    super::use_decoder(VideoDecoder::Auto);
    assert_eq!(super::chosen(), VideoDecoder::Auto);
}
