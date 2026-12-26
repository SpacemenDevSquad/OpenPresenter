//! Windows: messages take the operator's theme and font, read from `Theme`
//! in `ui/theme/theme.slint` so the colors are written down once.

use crate::ui::{AppWindow, Theme};
use dialogs::{Look, Rgba};
use slint::{Brush, Color, ComponentHandle};

/// Gives the next messages the theme `ui` shows now.
pub(crate) fn follow_theme(ui: &AppWindow) {
    let theme = ui.global::<Theme>();
    dialogs::set_look(Look {
        surface: rgba(theme.get_surface()),
        edge: rgba(first(&theme.get_glass_edge())),
        text: rgba(theme.get_text()),
        muted_text: rgba(theme.get_muted_text()),
        control: rgba(theme.get_control()),
        hover: rgba(theme.get_hover()),
        line: rgba(theme.get_line()),
        main: ends(&theme.get_main()),
        main_hover: ends(&theme.get_main_hover()),
        focus: rgba(theme.get_outline()),
        font: crate::window::fonts::window_font_file(),
    });
}

/// The first color of a brush (the top of a gradient).
fn first(brush: &Brush) -> Color {
    match brush {
        Brush::LinearGradient(gradient) => gradient
            .stops()
            .next()
            .map_or_else(|| brush.color(), |stop| stop.color),
        _ => brush.color(),
    }
}

/// The colors at the two ends of a brush; the same twice for one color.
fn ends(brush: &Brush) -> [Rgba; 2] {
    match brush {
        Brush::LinearGradient(gradient) => {
            let start = gradient.stops().next().map(|stop| stop.color);
            let end = gradient.stops().last().map(|stop| stop.color);
            let fallback = brush.color();
            [
                rgba(start.unwrap_or(fallback)),
                rgba(end.unwrap_or(fallback)),
            ]
        }
        _ => [rgba(brush.color()); 2],
    }
}

fn rgba(color: Color) -> Rgba {
    [color.red(), color.green(), color.blue(), color.alpha()]
}
