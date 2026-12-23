//! Themes, props and screens.

use crate::elements::element::Element;
use crate::elements::live_input::LiveKind;
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::transitions::{Direction, Transition, TransitionKind};
use serde::{Deserialize, Serialize};

/// A one-slide design made in the Overlays tab and kept in the library
/// database: a [`Prop`] or a [`Theme`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Design {
    /// The design's name, shown in its list.
    pub name: String,
    /// The size the design is made at.
    pub slide_size: SlideSize,
    /// The design itself.
    pub slide: Slide,
    /// On a screen (ADR-0010): the live slide isn't shown on displays
    /// using it, only the screen's own elements (on black), such as the
    /// lyrics alone for a band's confidence monitor. Only the kinds of the
    /// slide's elements in [`hidden_kinds`](Self::hidden_kinds) are left
    /// out (ADR-0010).
    pub hide_slide: bool,
    /// On a screen with [`hide_slide`](Self::hide_slide): which kinds of
    /// the live slide's elements are left out (all, unless changed).
    pub hidden_kinds: HiddenKinds,
    /// On a screen (ADR-0010): the live slide's elements whose class is in
    /// [`hidden_classes`](Self::hidden_classes) are left out; the rest of
    /// it still shows.
    pub hide_by_class: bool,
    /// The classes [`hide_by_class`](Self::hide_by_class) leaves out, kept
    /// while it is off.
    pub hidden_classes: Vec<String>,
    /// On a prop (ADR-0014): how it comes on a display, and goes off it
    /// (the same, reversed). `None`: [`PROP_TRANSITION`]. On a screen
    /// (ADR-0010): the transition of every slide change on its displays,
    /// to black too, instead of the slides' and decks' (`None`: theirs).
    /// Themes have none.
    pub transition: Option<Transition>,
}

/// How a prop comes on and goes off a display unless it says otherwise
/// (ADR-0014): a half-second fade.
pub const PROP_TRANSITION: Transition = Transition {
    kind: TransitionKind::Fade,
    duration_ms: 500,
    direction: Direction::Left,
};

/// Which kinds of the live slide's elements a screen with Hide slide
/// content leaves out (ADR-0010). Sounds aren't drawn anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HiddenKinds {
    /// Text boxes.
    pub text: bool,
    /// Rectangles, circles, triangles, stars and hearts.
    pub shapes: bool,
    /// Pictures.
    pub images: bool,
    /// Videos.
    pub videos: bool,
    /// Cameras and display captures (a sound input isn't drawn anyway).
    pub live_inputs: bool,
}

impl Default for HiddenKinds {
    /// Everything left out, as Hide slide content did before.
    fn default() -> Self {
        Self::ALL
    }
}

impl HiddenKinds {
    /// Every kind left out.
    pub const ALL: Self = Self {
        text: true,
        shapes: true,
        images: true,
        videos: true,
        live_inputs: true,
    };

    /// Whether `element` is left out.
    pub fn hides(&self, element: &Element) -> bool {
        match element {
            Element::Text(_) => self.text,
            Element::Rectangle(_) | Element::Ellipse(_) | Element::Shape(_) | Element::Line(_) => {
                self.shapes
            }
            Element::Image(_) => self.images,
            Element::Video(_) => self.videos,
            Element::LiveInput(live) => live.kind != LiveKind::Audio && self.live_inputs,
            Element::Audio(_) => false,
        }
    }

    /// As a number for storing: one bit each for text, shapes, images,
    /// videos and live inputs.
    pub fn bits(&self) -> u8 {
        u8::from(self.text)
            | u8::from(self.shapes) << 1
            | u8::from(self.images) << 2
            | u8::from(self.videos) << 3
            | u8::from(self.live_inputs) << 4
    }

    /// From [`HiddenKinds::bits`].
    pub fn from_bits(bits: u8) -> Self {
        Self {
            text: bits & 1 != 0,
            shapes: bits & 2 != 0,
            images: bits & 4 != 0,
            videos: bits & 8 != 0,
            live_inputs: bits & 16 != 0,
        }
    }
}

impl Design {
    /// The text box imported text goes into, and how many lines it holds
    /// (ADR-0010). `None` if no box is set to receive it.
    pub fn import_box(&self) -> Option<(usize, u32)> {
        self.slide
            .elements
            .iter()
            .enumerate()
            .find_map(|(index, element)| match element {
                Element::Text(text_box) => Some((index, text_box.import_lines?)),
                _ => None,
            })
    }

    /// A copy of the design's slide with `text` in its import box, styled
    /// as that box is (ADR-0010). `None` if it has no import box.
    pub fn slide_with_text(&self, text: &str) -> Option<Slide> {
        let (index, _) = self.import_box()?;
        let mut slide = self.slide.clone();
        if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
            text_box.text = text.to_string();
            // The box's own style applies to all of the new text.
            text_box.spans.clear();
            text_box.import_lines = None;
        }
        Some(slide)
    }

    /// `slide` in this theme's look, for a deck of `size` (ADR-0010): a copy of the theme, scaled to `size` if its shape
    /// differs, with the slide's text in the import box. The slide's label
    /// and whether it is disabled are kept; its other elements are not.
    /// `None` if the theme has no import box.
    pub fn applied_to(&self, slide: &Slide, size: SlideSize) -> Option<Slide> {
        let mut themed = self.slide_with_text(&slide.text())?;
        if self.slide_size != size {
            themed = themed.scaled(self.slide_size, size);
        }
        themed.label = slide.label.clone();
        themed.disabled = slide.disabled;
        Some(themed)
    }
}

/// A prop (ADR-0010): a ready-made overlay, such as a logo or a lower
/// third, shown over whatever is on screen.
pub type Prop = Design;

/// A screen (ADR-0010): a look for what a display shows, chosen per
/// display in Settings → Displays. For now a design like a prop; what it
/// does to the output comes later.
pub type Screen = Design;

/// A theme (ADR-0010): how imported songs and PowerPoints will look. For
/// now a design like a prop; what imports take from it comes later.
pub type Theme = Design;

impl Design {
    /// A new, empty design named `name`, 16:9.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            slide_size: SlideSize::default(),
            slide: Slide::default(),
            hide_slide: false,
            hidden_kinds: HiddenKinds::default(),
            hide_by_class: false,
            hidden_classes: Vec::new(),
            transition: None,
        }
    }

    /// Whether a screen leaves the live slide's `element` out: by its kind
    /// or by its class (either is enough).
    pub fn hides(&self, element: &Element) -> bool {
        let class = element.class();
        (self.hide_slide && self.hidden_kinds.hides(element))
            || (self.hide_by_class
                && !class.is_empty()
                && self.hidden_classes.iter().any(|hidden| hidden == class))
    }

    /// How this prop comes on and goes off a display (ADR-0014): its own
    /// transition, or [`PROP_TRANSITION`]. Props can't turn as a block,
    /// which needs a slide on both faces: one says Fade instead.
    pub fn prop_transition(&self) -> Transition {
        let mut transition = self.transition.unwrap_or(PROP_TRANSITION);
        if transition.kind == TransitionKind::Block {
            transition.kind = TransitionKind::Fade;
        }
        transition
    }

    /// What a display using this screen shows while slide `index` of
    /// `slides` is live, for slides of `size` (ADR-0010): the live slide
    /// (without the kinds of elements [`hide_slide`](Self::hide_slide)
    /// hides, nor the classes [`hide_by_class`](Self::hide_by_class) hides),
    /// with the screen's
    /// elements on top, scaled to `size`. A text box with a
    /// [`TextSource`](crate::TextSource) shows that slide's text in its own style (empty if
    /// there is no such slide), and a Song info box `song_info`.
    pub fn screen_view(
        &self,
        slides: &[Slide],
        index: usize,
        size: SlideSize,
        song_info: &str,
    ) -> Slide {
        let mut view = match slides.get(index) {
            Some(live) if self.hide_slide || self.hide_by_class => {
                let mut kept = live.clone();
                kept.elements.retain(|element| !self.hides(element));
                kept
            }
            Some(live) => live.clone(),
            None => Slide::default(),
        };
        let screen = if self.slide_size == size {
            self.slide.clone()
        } else {
            self.slide.scaled(self.slide_size, size)
        };
        view.elements.extend(screen.elements);
        // The live slide's own boxes may show other text too.
        view.with_text_sources(slides, index, song_info)
            .unwrap_or(view)
    }
}

#[cfg(test)]
#[path = "../tests/unit/designs.rs"]
mod tests;
