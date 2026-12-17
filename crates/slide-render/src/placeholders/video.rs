//! What a video shows where it can't play.

use crate::images;
use crate::placement::Placement;
use crate::shapes::outline::{Form, draw_outline};
use crate::shapes::paths::paint;
use model::Outline;

/// A video where it doesn't play (the editor, thumbnails, the preview):
/// its poster (ADR-0011) on its background, or without a poster a gray box
/// (so its shape shows on black); a play sign; then its outline.
pub(crate) fn draw_video_placeholder(
    video: &model::VideoBox,
    outline: Outline,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    images: &mut images::Images,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let line = Outline {
        fill: model::Color::transparent(),
        ..outline
    };
    let background = Outline {
        stroke_width: 0,
        ..outline
    };
    draw_outline(video.frame, background, Form::Box, placement, mask, pixmap);
    let has_poster = images.draw_poster(video, placement, mask, pixmap);
    if !has_poster {
        let box_color = Outline {
            fill: model::Color::rgb(0x3A, 0x3A, 0x45),
            stroke_width: 0,
            ..outline
        };
        draw_outline(video.frame, box_color, Form::Box, placement, mask, pixmap);
    }
    // The play sign, so a video doesn't look like a picture: a triangle, a
    // third of the box's shorter side; on a poster, on a dark circle so it
    // shows on bright pictures too.
    let scale = placement.scale;
    let left = placement.left + video.frame.x as f32 * scale;
    let top = placement.top + video.frame.y as f32 * scale;
    let width = video.frame.width as f32 * scale;
    let height = video.frame.height as f32 * scale;
    let side = width.min(height) / 3.0;
    let (center_x, center_y) = (left + width / 2.0, top + height / 2.0);
    if has_poster
        && let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, side * 0.75)
    {
        pixmap.fill_path(
            &circle,
            &paint(model::Color::rgba(0, 0, 0, 0x90)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    let mut path = tiny_skia::PathBuilder::new();
    path.move_to(center_x - side * 0.4, center_y - side / 2.0);
    path.line_to(center_x + side * 0.55, center_y);
    path.line_to(center_x - side * 0.4, center_y + side / 2.0);
    path.close();
    if let Some(path) = path.finish() {
        pixmap.fill_path(
            &path,
            &paint(model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    draw_outline(video.frame, line, Form::Box, placement, mask, pixmap);
}

#[cfg(test)]
#[path = "../../tests/unit/placeholders/video.rs"]
mod tests;
