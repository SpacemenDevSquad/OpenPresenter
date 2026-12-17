//! What a live input shows where it can't play.

use crate::placement::Placement;
use crate::shapes::outline::{Form, draw_outline};
use crate::shapes::paths::{paint, rounded_rectangle};
use model::Outline;

/// A live picture where it doesn't play (ADR-0013): its
/// background, a gray box and its type's symbol above the middle. Its name and outline go
/// on top ([`live_label`]).
pub(crate) fn draw_live_placeholder(
    live: &model::LiveInputBox,
    outline: Outline,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let background = Outline {
        stroke_width: 0,
        ..outline
    };
    draw_outline(live.frame, background, Form::Box, placement, mask, pixmap);
    let box_color = Outline {
        fill: model::Color::rgb(0x3A, 0x3A, 0x45),
        stroke_width: 0,
        ..outline
    };
    draw_outline(live.frame, box_color, Form::Box, placement, mask, pixmap);
    // Its symbol, a third of the box's shorter side, a little above the
    // middle (the name goes under it): a video camera for a camera, a
    // screen on a stand for a display; none before a type is chosen.
    let scale = placement.scale;
    let left = placement.left + live.frame.x as f32 * scale;
    let top = placement.top + live.frame.y as f32 * scale;
    let width = live.frame.width as f32 * scale;
    let height = live.frame.height as f32 * scale;
    let side = width.min(height) / 3.0;
    let (center_x, center_y) = (left + width / 2.0, top + height * 0.42);
    let color = paint(model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0));
    let fill = |path: Option<tiny_skia::Path>, pixmap: &mut tiny_skia::Pixmap| {
        if let Some(path) = path {
            pixmap.fill_path(
                &path,
                &color,
                tiny_skia::FillRule::EvenOdd,
                tiny_skia::Transform::identity(),
                mask,
            );
        }
    };
    match live.kind {
        model::LiveKind::Video => {
            fill(
                rounded_rectangle(
                    center_x - side * 0.55,
                    center_y - side * 0.32,
                    side * 0.75,
                    side * 0.64,
                    side * 0.08,
                ),
                pixmap,
            );
            let mut cone = tiny_skia::PathBuilder::new();
            cone.move_to(center_x + side * 0.25, center_y - side * 0.08);
            cone.line_to(center_x + side * 0.55, center_y - side * 0.28);
            cone.line_to(center_x + side * 0.55, center_y + side * 0.28);
            cone.line_to(center_x + side * 0.25, center_y + side * 0.08);
            cone.close();
            fill(cone.finish(), pixmap);
        }
        model::LiveKind::Display => {
            // The screen as a frame (its middle left open), then the stand.
            let mut screen = tiny_skia::PathBuilder::new();
            let (half_width, half_height) = (side * 0.55, side * 0.34);
            let edge = side * 0.07;
            let top_y = center_y - half_height - side * 0.1;
            if let Some(outer) = tiny_skia::Rect::from_xywh(
                center_x - half_width,
                top_y,
                half_width * 2.0,
                half_height * 2.0,
            ) {
                screen.push_rect(outer);
            }
            if let Some(inner) = tiny_skia::Rect::from_xywh(
                center_x - half_width + edge,
                top_y + edge,
                half_width * 2.0 - 2.0 * edge,
                half_height * 2.0 - 2.0 * edge,
            ) {
                screen.push_rect(inner);
            }
            fill(screen.finish(), pixmap);
            let stand_top = top_y + half_height * 2.0;
            let mut stand = tiny_skia::PathBuilder::new();
            if let Some(neck) =
                tiny_skia::Rect::from_xywh(center_x - edge, stand_top, edge * 2.0, side * 0.14)
            {
                stand.push_rect(neck);
            }
            if let Some(foot) = tiny_skia::Rect::from_xywh(
                center_x - side * 0.25,
                stand_top + side * 0.14,
                side * 0.5,
                edge,
            ) {
                stand.push_rect(foot);
            }
            fill(stand.finish(), pixmap);
        }
        model::LiveKind::None | model::LiveKind::Audio => {}
    }
}

/// A live sound input's icon (ADR-0013): a dark circle with a white
/// microphone, filling `frame`, like a sound's.
pub(crate) fn draw_microphone_icon(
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
    if let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, size / 2.0) {
        pixmap.fill_path(
            &circle,
            &paint(model::Color::rgba(0x1D, 0x1D, 0x28, 0xE6)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    let unit = size / 10.0;
    // The head: a capsule above the middle.
    if let Some(head) = rounded_rectangle(
        center_x - 1.2 * unit,
        center_y - 3.2 * unit,
        2.4 * unit,
        4.2 * unit,
        1.2 * unit,
    ) {
        pixmap.fill_path(
            &head,
            &paint(model::Color::WHITE),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    // The holder (a cup around the head's bottom), the stem and the foot.
    let stroke = tiny_skia::Stroke {
        width: (0.6 * unit).max(1.0),
        line_cap: tiny_skia::LineCap::Round,
        ..tiny_skia::Stroke::default()
    };
    let mut holder = tiny_skia::PathBuilder::new();
    holder.move_to(center_x - 2.1 * unit, center_y - 0.4 * unit);
    holder.quad_to(
        center_x - 2.1 * unit,
        center_y + 2.4 * unit,
        center_x,
        center_y + 2.4 * unit,
    );
    holder.quad_to(
        center_x + 2.1 * unit,
        center_y + 2.4 * unit,
        center_x + 2.1 * unit,
        center_y - 0.4 * unit,
    );
    holder.move_to(center_x, center_y + 2.4 * unit);
    holder.line_to(center_x, center_y + 3.4 * unit);
    holder.move_to(center_x - 1.4 * unit, center_y + 3.4 * unit);
    holder.line_to(center_x + 1.4 * unit, center_y + 3.4 * unit);
    if let Some(holder) = holder.finish() {
        pixmap.stroke_path(
            &holder,
            &paint(model::Color::WHITE),
            &stroke,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
}

/// The name a live picture's placeholder shows under its symbol: its
/// source's, or what is missing.
pub(crate) fn live_label(live: &model::LiveInputBox) -> model::TextBox {
    let missing = match live.kind {
        model::LiveKind::Video => "No Source",
        model::LiveKind::Display => "No Display",
        model::LiveKind::None | model::LiveKind::Audio => "No Input",
    };
    let name = live
        .source
        .as_ref()
        .map_or(missing, |source| source.name.as_str());
    let frame = live.frame;
    let mut label = model::TextBox::filling(
        model::SlideSize {
            width: frame.width.max(1),
            height: frame.height.max(1),
        },
        name,
    );
    label.frame = model::Frame {
        x: frame.x,
        y: frame.y + (frame.height as f32 * 0.62) as i32,
        width: frame.width.max(1),
        height: ((frame.height as f32 * 0.3) as u32).max(1),
        rotation: 0,
    };
    label.style.font_size = (frame.height / 12).min(frame.width / 16).max(1);
    label.style.color = model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0);
    label
}

#[cfg(test)]
#[path = "../../tests/unit/placeholders/live_input.rs"]
mod tests;
