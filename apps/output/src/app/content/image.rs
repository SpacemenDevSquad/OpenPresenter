//! What a display shows, piece by piece.

use crate::app::playing::live_input::LivePiece;
use crate::app::playing::video::{PieceKey, VideoPiece};
use crate::app::running::{Output, Running};

/// The size a video's pictures are made at (ADR-0011): the size it is
/// shown at, but never larger than the video itself, in even pixels.
pub(crate) fn made_size(video: (u32, u32), shown: (u32, u32)) -> (u32, u32) {
    let even = |side: u32| (side.max(2) + 1) & !1;
    if shown.0 == 0 || shown.1 == 0 {
        return (even(video.0), even(video.1));
    }
    (
        even(shown.0.min(video.0.max(2))),
        even(shown.1.min(video.1.max(2))),
    )
}

/// What an on-screen image shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    /// A slide of one presentation (the version tells presentations apart).
    Slide {
        presentation_version: u64,
        index: usize,
    },
    Black,
}

/// A slide's image on the GPU.
pub(crate) enum SlideImage {
    /// One image.
    Plain(wgpu::TextureView),
    /// A slide with moving elements (ADR-0011): still images
    /// and the moving pieces between them, bottom to top.
    Moving {
        draws: Vec<GpuDraw>,
        pieces: Vec<Piece>,
    },
}

/// One step of drawing a slide with moving elements.
pub(crate) enum GpuDraw {
    /// A still image.
    Still(wgpu::TextureView),
    /// The moving piece with this index (into `SlideImage::Moving::pieces`,
    /// and the playing list while the slide is on screen).
    Piece(usize),
}

/// A moving element of a slide and where it goes (pixels: left, top,
/// width, height).
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub(crate) rect: [f32; 4],
    /// How far it is turned clockwise, in degrees (ADR-0005).
    pub(crate) rotation: f32,
    /// How much of its picture is cut off on each side, as fractions
    /// (ADR-0006).
    pub(crate) crop: [f32; 4],
    pub(crate) source: PieceSource,
}

/// What moves: a video, or an animated GIF (ADR-0009).
#[derive(Debug, Clone)]
pub(crate) enum PieceSource {
    Video(VideoPiece),
    Gif {
        image: model::ImageId,
        /// Its size in pixels.
        size: (u32, u32),
    },
    /// A camera's live picture (ADR-0013).
    Live(LivePiece),
}

impl PieceSource {
    pub(crate) fn key(&self) -> PieceKey {
        match self {
            Self::Video(video) => PieceKey::Video(video.media.clone()),
            Self::Gif { image, .. } => PieceKey::Gif(image.clone()),
            Self::Live(live) => PieceKey::Live(live.picture.clone()),
        }
    }

    /// How much its colors are multiplied by (ADR-0011; GIFs as they are).
    pub(crate) fn brightness(&self) -> f32 {
        match self {
            Self::Video(video) => video.brightness,
            Self::Gif { .. } => 1.0,
            Self::Live(live) => live.brightness,
        }
    }
}

/// A slide image: presentation version, slide, size and look (which of
/// `Running::looks` it is drawn with; `None` for the default look).
pub(crate) type ImageKey = (u64, usize, (u32, u32), Option<usize>);

impl Running {
    /// What output `output` should show now: the live content, or black
    /// if its display is blacked out on its own (ADR-0014).
    pub(crate) fn target_for(&self, output: &Output, target: Content) -> Content {
        if self.show.display_black(&output.label) {
            Content::Black
        } else {
            target
        }
    }

    /// What should be on screen now.
    pub(crate) fn target_content(&self) -> Content {
        match self.show.live().visible_slide() {
            Some(index) => Content::Slide {
                presentation_version: self.presentation_version,
                index,
            },
            // No backgrounds yet, so "clear" and "black" both mean black.
            None => Content::Black,
        }
    }

    /// The key of `content`'s image for output `output`, or `None` for
    /// black.
    pub(crate) fn key_of(&self, content: Content, output: &Output) -> Option<ImageKey> {
        match content {
            Content::Black => None,
            Content::Slide {
                presentation_version,
                index,
            } => {
                let (size, look) = self.view_of(output);
                Some((presentation_version, index, size, look))
            }
        }
    }

    /// True if `content`'s image for output `output` is ready.
    pub(crate) fn ready(&self, content: Content, output: &Output) -> bool {
        self.key_of(content, output)
            .is_none_or(|key| self.textures.contains_key(&key))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/content/image.rs"]
mod tests;
