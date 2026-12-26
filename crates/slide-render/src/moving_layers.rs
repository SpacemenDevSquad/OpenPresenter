//! Slides with videos: what is drawn below, between and above them.

use crate::placement::Placement;
use crate::renderer::{RenderError, RenderedSlide, SlideRenderer};
use model::{Element, Slide, SlideSize};

/// A slide with moving elements (videos, animated pictures), drawn for
/// playing them ([`SlideRenderer::render_moving`], ADR-0011): what to draw,
/// bottom to top.
#[derive(Debug, Clone)]
pub struct MovingLayers {
    /// Still images and moving elements, bottom to top. The first is always
    /// a still image (the slide's background); still images between moving
    /// elements are left out when nothing is in them.
    pub draws: Vec<LayerDraw>,
}

/// One step of drawing a slide with moving elements.
#[derive(Debug, Clone)]
pub enum LayerDraw {
    /// Still elements: the first on the slide's background, the others on
    /// transparency (premultiplied).
    Still(RenderedSlide),
    /// A moving element, drawn by the caller frame by frame: the element,
    /// and where it goes in the image, in pixels (left, top, width,
    /// height). Its background is in the still image under it and its
    /// outline in the one over it.
    Moving {
        /// The element (a video, or an animated picture).
        element: Box<Element>,
        /// Where it goes, in pixels.
        rect: [f32; 4],
    },
}

impl MovingLayers {
    /// The moving elements, bottom to top.
    pub fn moving(&self) -> impl Iterator<Item = (&Element, [f32; 4])> {
        self.draws.iter().filter_map(|draw| match draw {
            LayerDraw::Moving { element, rect } => Some((element.as_ref(), *rect)),
            LayerDraw::Still(_) => None,
        })
    }
}

impl SlideRenderer {
    /// The slide split around its moving elements (those `moving` says
    /// yes to: videos, animated pictures), for playing them (ADR-0011). Still elements are drawn into images between them, in the
    /// slide's order. Each moving element's background goes into the image
    /// under it and its outline into the one over it. `None` if nothing on
    /// the slide moves.
    ///
    /// Images between moving elements that would show nothing are left
    /// out, so videos side by side cost no images of their own.
    pub fn render_moving(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
        moving: impl Fn(&Element) -> bool,
    ) -> Result<Option<MovingLayers>, RenderError> {
        // Hidden elements (ADR-0005) are drawn nowhere and never played.
        let moving = |element: &Element| !element.hidden() && moving(element);
        if !slide.elements.iter().any(&moving) {
            return Ok(None);
        }
        let placement = Placement::fit(slide_size, width, height);
        let scale = placement.scale;
        // A plain rectangle with the moving element's frame: its
        // background (under it) or its outline (over it).
        let shape = |element: &Element, fill, stroke_width| {
            let outline = element.outline();
            Element::Rectangle(model::Rectangle {
                tag: model::Tag::new(),
                frame: *element.frame(),
                fill,
                gradient: None,
                stroke_width,
                stroke_style: outline.stroke_style,
                stroke_color: outline.stroke_color,
                corner_radius: outline.corner_radius,
                class: String::new(),
                hidden: false,
            })
        };
        let shows_nothing = |element: &Element| {
            matches!(element, Element::Rectangle(rectangle)
                if rectangle.fill.alpha == 0
                    && rectangle.gradient.is_none()
                    && rectangle.stroke_width == 0)
        };
        let mut draws = Vec::new();
        let mut group: Vec<Element> = Vec::new();
        for element in &slide.elements {
            if !moving(element) {
                group.push(element.clone());
                continue;
            }
            group.push(shape(element, element.outline().fill, 0));
            let first = draws.is_empty();
            if first || !group.iter().all(shows_nothing) {
                let still = Slide {
                    elements: std::mem::take(&mut group),
                    ..slide.clone()
                };
                draws.push(LayerDraw::Still(
                    self.render_on(&still, slide_size, width, height, first)?,
                ));
            }
            group.clear();
            let frame = element.frame();
            draws.push(LayerDraw::Moving {
                element: Box::new(element.clone()),
                rect: [
                    placement.left + frame.x as f32 * scale,
                    placement.top + frame.y as f32 * scale,
                    frame.width as f32 * scale,
                    frame.height as f32 * scale,
                ],
            });
            group.push(shape(
                element,
                model::Color::transparent(),
                element.outline().stroke_width,
            ));
        }
        if !group.iter().all(shows_nothing) {
            let still = Slide {
                elements: group,
                ..slide.clone()
            };
            draws.push(LayerDraw::Still(
                self.render_on(&still, slide_size, width, height, false)?,
            ));
        }
        Ok(Some(MovingLayers { draws }))
    }
}

#[cfg(test)]
#[path = "../tests/unit/moving_layers.rs"]
mod tests;
