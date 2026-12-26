//! Where everything goes in a message, in device-independent pixels (as at
//! 100% scaling), like the app's own dialogs: the icon, then the title,
//! the text, and the buttons along the bottom on the right, the first one
//! last. When the buttons don't fit side by side they stack, full width,
//! the first one on top.

/// The dialog's width.
pub(super) const WIDTH: f32 = 440.0;
/// The space around everything.
const PADDING: f32 = 20.0;
/// The space between the icon, the title and the text.
const SPACING: f32 = 14.0;
/// The space above the buttons.
const ABOVE_BUTTONS: f32 = 20.0;
/// The size of the icon.
pub(super) const ICON: f32 = 48.0;
/// A button's height, and the space beside or between buttons.
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_GAP: f32 = 10.0;
/// The space on each side of a button's words, and its narrowest width.
const BUTTON_PADDING: f32 = 14.0;
const BUTTON_MIN_WIDTH: f32 = 80.0;

/// A rectangle: left, top, width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Area {
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// Where everything goes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Layout {
    pub(super) height: f32,
    pub(super) icon: Area,
    pub(super) title: Area,
    pub(super) text: Area,
    /// One per button, in the order they were given.
    pub(super) buttons: Vec<Area>,
}

impl Layout {
    /// Lays out a message whose title and text are `title_height` and
    /// `text_height` tall at the text width, with buttons whose words are
    /// `label_widths` wide.
    pub(super) fn new(title_height: f32, text_height: f32, label_widths: &[f32]) -> Layout {
        let inner = WIDTH - 2.0 * PADDING;
        let icon = Area {
            left: PADDING,
            top: PADDING,
            width: ICON,
            height: ICON,
        };
        let title = Area {
            left: PADDING,
            top: icon.top + ICON + SPACING,
            width: inner,
            height: title_height,
        };
        let text = Area {
            left: PADDING,
            top: title.top + title_height + SPACING / 2.0,
            width: inner,
            height: text_height,
        };
        let top = text.top + text_height + ABOVE_BUTTONS;
        let widths: Vec<f32> = label_widths
            .iter()
            .map(|label| (label + 2.0 * BUTTON_PADDING).max(BUTTON_MIN_WIDTH).ceil())
            .collect();
        let gaps = BUTTON_GAP * widths.len().saturating_sub(1) as f32;
        let side_by_side = widths.iter().sum::<f32>() + gaps <= inner;
        let mut buttons = Vec::with_capacity(widths.len());
        let bottom = if side_by_side {
            // From the right: the first button is the rightmost.
            let mut right = WIDTH - PADDING;
            for width in &widths {
                buttons.push(Area {
                    left: right - width,
                    top,
                    width: *width,
                    height: BUTTON_HEIGHT,
                });
                right -= width + BUTTON_GAP;
            }
            top + BUTTON_HEIGHT
        } else {
            let mut row_top = top;
            for _ in &widths {
                buttons.push(Area {
                    left: PADDING,
                    top: row_top,
                    width: inner,
                    height: BUTTON_HEIGHT,
                });
                row_top += BUTTON_HEIGHT + BUTTON_GAP;
            }
            row_top - BUTTON_GAP
        };
        Layout {
            height: (bottom + PADDING).ceil(),
            icon,
            title,
            text,
            buttons,
        }
    }

    /// The width the title and text wrap at.
    pub(super) fn text_width() -> f32 {
        WIDTH - 2.0 * PADDING
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/win32/message/layout.rs"]
mod tests;
