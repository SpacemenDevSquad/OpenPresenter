//! The size of a presentation's slides.

use crate::convert::base_slide;
use crate::proto;
use model::SlideSize;

/// ProPresenter's slide size for a song (from its first slide that has
/// one), else 1920 × 1080.
pub(crate) fn source_size(presentation: &proto::Presentation) -> SlideSize {
    presentation
        .cues
        .iter()
        .flat_map(|cue| &cue.actions)
        .filter_map(base_slide)
        .find_map(|slide| slide.size.as_ref())
        .and_then(slide_size_of)
        .unwrap_or(SlideSize::WIDESCREEN)
}

/// The deck size for slides made at `source`: the OpenPresenter preset
/// with the nearest shape (16:9, 16:10 or 4:3).
pub(crate) fn deck_size(source: SlideSize) -> SlideSize {
    let aspect = |size: SlideSize| f64::from(size.width) / f64::from(size.height.max(1));
    let wanted = aspect(source);
    SlideSize::PRESETS
        .iter()
        .map(|(_, size)| *size)
        .min_by(|a, b| {
            (aspect(*a) - wanted)
                .abs()
                .total_cmp(&(aspect(*b) - wanted).abs())
        })
        .unwrap_or(SlideSize::WIDESCREEN)
}

fn slide_size_of(size: &proto::slide::Size) -> Option<SlideSize> {
    (size.width >= 1.0 && size.height >= 1.0).then(|| SlideSize {
        width: size.width.round() as u32,
        height: size.height.round() as u32,
    })
}
