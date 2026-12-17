//! The icon of a sound.

use crate::placement::Placement;
use crate::shapes::paths::paint;

/// A sound's icon (ADR-0012): a dark circle with a white speaker and two
/// sound waves, filling `frame`.
pub(crate) fn draw_audio_icon(
    frame: model::Frame,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let scale = placement.scale;
    let size = frame.width.min(frame.height) as f32 * scale;
    let left = placement.left + frame.x as f32 * scale;
    let top = placement.top + frame.y as f32 * scale;
    let (center_x, center_y) = (left + size / 2.0, top + size / 2.0);
    let fill = |path: &tiny_skia::Path, color: model::Color, pixmap: &mut tiny_skia::Pixmap| {
        pixmap.fill_path(
            path,
            &paint(color),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    };
    if let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, size / 2.0) {
        fill(&circle, model::Color::rgba(0x1D, 0x1D, 0x28, 0xE6), pixmap);
    }
    // The speaker: a small box and a cone, left of center.
    let unit = size / 10.0;
    let mut speaker = tiny_skia::PathBuilder::new();
    speaker.move_to(center_x - 3.0 * unit, center_y - 1.2 * unit);
    speaker.line_to(center_x - 1.6 * unit, center_y - 1.2 * unit);
    speaker.line_to(center_x + 0.2 * unit, center_y - 3.0 * unit);
    speaker.line_to(center_x + 0.2 * unit, center_y + 3.0 * unit);
    speaker.line_to(center_x - 1.6 * unit, center_y + 1.2 * unit);
    speaker.line_to(center_x - 3.0 * unit, center_y + 1.2 * unit);
    speaker.close();
    if let Some(speaker) = speaker.finish() {
        fill(&speaker, model::Color::WHITE, pixmap);
    }
    // Two sound waves: arcs to the right.
    let stroke = tiny_skia::Stroke {
        width: (0.6 * unit).max(1.0),
        line_cap: tiny_skia::LineCap::Round,
        ..tiny_skia::Stroke::default()
    };
    for radius in [1.6 * unit, 3.0 * unit] {
        let mut wave = tiny_skia::PathBuilder::new();
        let start = (-0.9f32, 0.9f32);
        wave.move_to(
            center_x + 0.6 * unit + radius * start.0.cos(),
            center_y + radius * start.0.sin(),
        );
        wave.quad_to(
            center_x + 0.6 * unit + radius / 0.9f32.cos(),
            center_y,
            center_x + 0.6 * unit + radius * start.1.cos(),
            center_y + radius * start.1.sin(),
        );
        if let Some(wave) = wave.finish() {
            pixmap.stroke_path(
                &wave,
                &paint(model::Color::WHITE),
                &stroke,
                tiny_skia::Transform::identity(),
                mask,
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/placeholders/audio.rs"]
mod tests;
