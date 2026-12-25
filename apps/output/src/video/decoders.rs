//! Choosing the video decoders (Settings → Video → Video decoder,
//! ADR-0011): playbin takes the best-ranked decoder that fits, so the
//! choice is made by ranking the hardware or the software decoders out.
//!
//! GStreamer marks hardware decoders "Hardware" in their class
//! (VideoToolbox's `vtdec_hw` and `vtdec`, Direct3D 11's and VA-API's).
//! The ranks are the whole program's, so they change only between videos:
//! one already playing keeps its decoder.

use gstreamer as gst;
use gstreamer::prelude::*;
use protocol::VideoDecoder;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

/// The choice in use, for the message on a video that can't play.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// Each video decoder's own rank, kept the first time one changes, so Auto
/// can put them back.
static OWN_RANKS: OnceLock<Mutex<HashMap<String, gst::Rank>>> = OnceLock::new();

/// Uses `choice` for the videos started from now on.
pub(crate) fn use_decoder(choice: VideoDecoder) {
    if let Err(error) = media::gstreamer_setup::init() {
        tracing::warn!(%error, "couldn't start GStreamer to choose a video decoder");
        return;
    }
    CHOSEN.store(
        match choice {
            VideoDecoder::Auto => 0,
            VideoDecoder::Hardware => 1,
            VideoDecoder::Software => 2,
        },
        Ordering::Relaxed,
    );
    let own_ranks = OWN_RANKS.get_or_init(Default::default);
    let mut own_ranks = own_ranks.lock().unwrap_or_else(PoisonError::into_inner);
    let factories = gst::ElementFactory::factories_with_type(
        gst::ElementFactoryType::DECODER | gst::ElementFactoryType::MEDIA_VIDEO,
        gst::Rank::NONE,
    );
    for factory in factories {
        let name = factory.name().to_string();
        let own = *own_ranks.entry(name).or_insert_with(|| factory.rank());
        let hardware = factory
            .metadata(gst::ELEMENT_METADATA_KLASS)
            .is_some_and(|klass| klass.contains("Hardware"));
        factory.set_rank(rank_for(choice, hardware, own));
    }
    tracing::info!(?choice, "video decoder chosen");
}

/// The choice in use (Auto until one is sent).
pub(crate) fn chosen() -> VideoDecoder {
    match CHOSEN.load(Ordering::Relaxed) {
        1 => VideoDecoder::Hardware,
        2 => VideoDecoder::Software,
        _ => VideoDecoder::Auto,
    }
}

/// A decoder's rank under `choice`, from its own rank `own`. The decoders
/// not chosen are ranked out (playbin never picks a decoder ranked none);
/// the chosen keep their order among themselves.
fn rank_for(choice: VideoDecoder, hardware: bool, own: gst::Rank) -> gst::Rank {
    match (choice, hardware) {
        (VideoDecoder::Auto, _) | (VideoDecoder::Software, false) => own,
        // Some systems ship a hardware decoder ranked out (VA-API's, on some
        // Linux versions): chosen, it counts.
        (VideoDecoder::Hardware, true) => own.max(gst::Rank::MARGINAL),
        // Kept out even as playbin's fallback: the owner's choice is an
        // error rather than another decoder (ADR-0011).
        (VideoDecoder::Hardware, false) | (VideoDecoder::Software, true) => gst::Rank::NONE,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/video/decoders.rs"]
mod tests;
