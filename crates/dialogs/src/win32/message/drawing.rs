//! Drawing a message with Direct2D and DirectWrite, in the app's colors
//! and font: the window behind everything with its icon, and the title,
//! text and buttons, which are Windows controls drawn by us.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

use super::fonts::{Fonts, draw_text};
use super::layout::{Area, ICON};
use crate::Level;
use crate::win32::look::{Look, Rgba};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory,
    ID2D1Brush, ID2D1DCRenderTarget, ID2D1DeviceContext5, ID2D1Factory1, ID2D1HwndRenderTarget,
    ID2D1RenderTarget, ID2D1SvgDocument,
};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

/// The app's logo, for information.
const INFORMATION_ICON: &[u8] = include_bytes!("../../../../../docs/assets/logo.svg");
/// The triangle with the logo on it, for warnings and errors.
const WARNING_ICON: &[u8] = include_bytes!("../../../icons/warning.svg");
/// The size both icons are drawn at in their files.
const ICON_FILE_SIZE: f32 = 128.0;
/// The roundness of buttons, as in the app.
const BUTTON_RADIUS: f32 = 8.0;

/// What a button looks like at the moment.
pub(super) struct ButtonState {
    pub(super) main: bool,
    pub(super) hovered: bool,
    pub(super) pressed: bool,
    pub(super) focused: bool,
}

/// The factories and text styles, made once per message.
pub(super) struct Graphics {
    look: Look,
    d2d: ID2D1Factory1,
    pub(super) fonts: Fonts,
}

impl Graphics {
    pub(super) fn new(look: Look) -> Result<Graphics> {
        // SAFETY: creating the factory has no requirement.
        let d2d: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let fonts = Fonts::new(look.font.as_deref())?;
        Ok(Graphics { look, d2d, fonts })
    }

    /// A target that draws into the window, `dpi` dots per inch.
    pub(super) fn window_target(
        &self,
        window: HWND,
        pixels: (u32, u32),
        dpi: f32,
    ) -> Result<ID2D1HwndRenderTarget> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        };
        let window_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: window,
            pixelSize: D2D_SIZE_U {
                width: pixels.0,
                height: pixels.1,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: both property structs live through the call, and the
        // window is ours and alive.
        unsafe {
            self.d2d
                .CreateHwndRenderTarget(&properties, &window_properties)
        }
    }

    /// A target that draws the controls, into the drawing context Windows
    /// hands over each time.
    pub(super) fn controls_target(&self) -> Result<ID2D1DCRenderTarget> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            ..Default::default()
        };
        // SAFETY: the property struct lives through the call.
        unsafe { self.d2d.CreateDCRenderTarget(&properties) }
    }

    /// The icon for `level`, ready to draw on `target`; `None` where
    /// Windows can't draw SVG (before Windows 10 version 1703).
    pub(super) fn icon(
        &self,
        target: &ID2D1HwndRenderTarget,
        level: Level,
    ) -> Option<ID2D1SvgDocument> {
        let bytes = match level {
            Level::Information => INFORMATION_ICON,
            Level::Warning | Level::Error => WARNING_ICON,
        };
        // SAFETY: the stream copies `bytes`; the context is the window's
        // own target, alive through the call.
        unsafe {
            let context: ID2D1DeviceContext5 = target.cast().ok()?;
            let stream = SHCreateMemStream(Some(bytes))?;
            let size = D2D_SIZE_F {
                width: ICON_FILE_SIZE,
                height: ICON_FILE_SIZE,
            };
            context.CreateSvgDocument(&stream, size).ok()
        }
    }

    /// Draws the window: the background, its edge and the icon.
    pub(super) fn paint_window(
        &self,
        target: &ID2D1HwndRenderTarget,
        icon: Option<&ID2D1SvgDocument>,
        area: &Area,
        size: (f32, f32),
    ) -> Result<()> {
        // SAFETY: drawing on the window's own target between BeginDraw and
        // EndDraw, with brushes made from it.
        unsafe {
            target.BeginDraw();
            target.Clear(Some(&color(self.look.surface)));
            let edge = self.solid(target, self.look.edge)?;
            let outline = D2D_RECT_F {
                left: 0.5,
                top: 0.5,
                right: size.0 - 0.5,
                bottom: size.1 - 0.5,
            };
            target.DrawRectangle(&outline, &edge, 1.0, None);
            if let Some(icon) = icon
                && let Ok(context) = target.cast::<ID2D1DeviceContext5>()
            {
                let scale = ICON / ICON_FILE_SIZE;
                context.SetTransform(
                    &(Matrix3x2::scale(scale, scale) * Matrix3x2::translation(area.left, area.top)),
                );
                context.DrawSvgDocument(icon);
                context.SetTransform(&Matrix3x2::identity());
            }
            target.EndDraw(None, None)
        }
    }

    /// Draws the title or the text into a control's drawing context.
    pub(super) fn paint_text(
        &self,
        target: &ID2D1DCRenderTarget,
        context: (HDC, &RECT),
        text: &str,
        format: &IDWriteTextFormat,
        muted: bool,
    ) -> Result<()> {
        let tint = if muted {
            self.look.muted_text
        } else {
            self.look.text
        };
        // SAFETY: `context` is the one Windows handed over for this
        // control, valid until it returns from WM_DRAWITEM; drawing happens
        // between BeginDraw and EndDraw.
        unsafe {
            let size = begin(target, context)?;
            target.Clear(Some(&color(self.look.surface)));
            let brush = self.solid(target, tint)?;
            draw_text(target, text, format, &size, &brush);
            target.EndDraw(None, None)
        }
    }

    /// Draws a button into its drawing context.
    pub(super) fn paint_button(
        &self,
        target: &ID2D1DCRenderTarget,
        context: (HDC, &RECT),
        label: &str,
        state: &ButtonState,
    ) -> Result<()> {
        // SAFETY: as in `paint_text`.
        unsafe {
            let size = begin(target, context)?;
            target.Clear(Some(&color(self.look.surface)));
            let shape = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: size.right - 0.5,
                    bottom: size.bottom - 0.5,
                },
                radiusX: BUTTON_RADIUS,
                radiusY: BUTTON_RADIUS,
            };
            let fill: ID2D1Brush = if state.main {
                let colors = if state.hovered || state.pressed {
                    self.look.main_hover
                } else {
                    self.look.main
                };
                self.gradient(target, colors, size.right)?.cast()?
            } else {
                let tint = if state.hovered || state.pressed {
                    self.look.hover
                } else {
                    self.look.control
                };
                self.solid(target, tint)?.cast()?
            };
            target.FillRoundedRectangle(&shape, &fill);
            if !state.main {
                let line = self.solid(target, self.look.line)?;
                target.DrawRoundedRectangle(&shape, &line, 1.0, None);
            }
            if state.focused {
                let ring = self.solid(target, self.look.focus)?;
                target.DrawRoundedRectangle(&shape, &ring, 2.0, None);
            }
            let format = if state.main {
                &self.fonts.main_button
            } else {
                &self.fonts.button
            };
            let text = self.solid(target, self.look.text)?;
            draw_text(target, label, format, &size, &text);
            target.EndDraw(None, None)
        }
    }

    fn solid(
        &self,
        target: &ID2D1RenderTarget,
        tint: Rgba,
    ) -> Result<windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush> {
        // SAFETY: the color lives through the call.
        unsafe { target.CreateSolidColorBrush(&color(tint), None) }
    }

    /// The main button's gradient, from left to right across `width`.
    fn gradient(
        &self,
        target: &ID2D1RenderTarget,
        colors: [Rgba; 2],
        width: f32,
    ) -> Result<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: color(colors[0]),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: color(colors[1]),
            },
        ];
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: 0.0, Y: 0.0 },
            endPoint: Vector2 { X: width, Y: 0.0 },
        };
        // SAFETY: the stops and the line live through the calls.
        unsafe {
            let collection = target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            target.CreateLinearGradientBrush(&line, None, &collection)
        }
    }
}

/// Binds `target` to a control's drawing context, sets it to the window's
/// scale and begins drawing. Returns the control's area, in
/// device-independent pixels.
///
/// # Safety
///
/// The context must be valid until drawing ends.
unsafe fn begin(target: &ID2D1DCRenderTarget, (context, rect): (HDC, &RECT)) -> Result<D2D_RECT_F> {
    let dpi = crate::win32::message::dpi_of_context(context);
    // SAFETY: the caller keeps the context valid; `rect` lives through the
    // call.
    unsafe {
        target.BindDC(context, rect)?;
        target.SetDpi(dpi, dpi);
        target.BeginDraw();
    }
    let scale = dpi / 96.0;
    Ok(D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: (rect.right - rect.left) as f32 / scale,
        bottom: (rect.bottom - rect.top) as f32 / scale,
    })
}

/// A color as Direct2D wants it.
fn color([red, green, blue, alpha]: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(red) / 255.0,
        g: f32::from(green) / 255.0,
        b: f32::from(blue) / 255.0,
        a: f32::from(alpha) / 255.0,
    }
}
