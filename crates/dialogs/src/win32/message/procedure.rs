//! What the message's window does with each message Windows sends: paint,
//! draw its controls, light up the button under the pointer, and take the
//! answer.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

use super::drawing::ButtonState;
use super::window::{FIRST_BUTTON_ID, State, TEXT_ID, TITLE_ID, place_controls};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, ODS_FLAGS, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED, WM_MOUSELEAVE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// The state of the window `window`, if it has been given one.
///
/// # Safety
///
/// Only for our message windows, whose state outlives them.
unsafe fn state_of<'a>(window: HWND) -> Option<&'a State> {
    // SAFETY: the pointer was stored at WM_NCCREATE from a live `State`
    // and is cleared at WM_NCDESTROY.
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() }
}

pub(super) extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this on the window's thread with the
    // arguments of a real message; `state_of` is only used for our class.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
            return DefWindowProcW(window, message, wparam, lparam);
        }
        if message == WM_NCDESTROY {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        }
        let Some(state) = state_of(window) else {
            return DefWindowProcW(window, message, wparam, lparam);
        };
        let last = state.setup.labels.len().saturating_sub(1);
        match message {
            // Dragging anywhere but on a control moves the window.
            WM_NCHITTEST => LRESULT(HTCAPTION as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(window, &mut paint);
                if let Err(error) = paint_window(window, state) {
                    // The graphics card was reset or changed: start again
                    // on the next paint.
                    tracing::debug!(%error, "redrawing the message window");
                    state.target.replace(None);
                    state.icon.replace(None);
                }
                let _ = EndPaint(window, &paint);
                LRESULT(0)
            }
            WM_DRAWITEM => {
                let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
                if let Err(error) = paint_control(state, item) {
                    tracing::debug!(%error, "redrawing a message control");
                    state.controls.replace(None);
                }
                LRESULT(1)
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let chosen = match id {
                    _ if id == IDOK.0 => focused_button(window).unwrap_or(0),
                    _ if id == IDCANCEL.0 => last,
                    _ if id >= FIRST_BUTTON_ID => (id - FIRST_BUTTON_ID) as usize,
                    _ => return LRESULT(0),
                };
                state.answer.set(Some(chosen));
                LRESULT(0)
            }
            WM_CLOSE => {
                state.answer.set(Some(last));
                LRESULT(0)
            }
            WM_DPICHANGED => {
                state.dpi.set((wparam.0 & 0xFFFF) as u32);
                let suggested = &*(lparam.0 as *const RECT);
                state.target.replace(None);
                state.icon.replace(None);
                let _ = SetWindowPos(
                    window,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                place_controls(window, state);
                let _ = InvalidateRect(Some(window), None, true);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// The button that has the keyboard, if one does.
fn focused_button(window: HWND) -> Option<usize> {
    // SAFETY: these only read.
    unsafe {
        let focused = GetFocus();
        if GetParent(focused).ok() != Some(window) {
            return None;
        }
        let id = GetDlgCtrlID(focused);
        (id >= FIRST_BUTTON_ID).then(|| (id - FIRST_BUTTON_ID) as usize)
    }
}

/// Draws the window behind the controls: its background, edge and icon.
fn paint_window(window: HWND, state: &State) -> Result<()> {
    let mut client = RECT::default();
    // SAFETY: reading our own window's size.
    unsafe { GetClientRect(window, &mut client)? };
    let pixels = (client.right as u32, client.bottom as u32);
    let dpi = state.dpi.get() as f32;
    let graphics = &state.setup.graphics;
    if state.target.borrow().is_none() {
        let target = graphics.window_target(window, pixels, dpi)?;
        state
            .icon
            .replace(graphics.icon(&target, state.setup.level));
        state.target.replace(Some(target));
    }
    let target = state.target.borrow();
    let icon = state.icon.borrow();
    let Some(target) = target.as_ref() else {
        return Ok(());
    };
    let scale = dpi / 96.0;
    let size = (pixels.0 as f32 / scale, pixels.1 as f32 / scale);
    graphics.paint_window(target, icon.as_ref(), &state.setup.layout.icon, size)
}

/// Draws the title, the text or a button.
fn paint_control(state: &State, item: &DRAWITEMSTRUCT) -> Result<()> {
    let graphics = &state.setup.graphics;
    if state.controls.borrow().is_none() {
        state.controls.replace(Some(graphics.controls_target()?));
    }
    let controls = state.controls.borrow();
    let Some(target) = controls.as_ref() else {
        return Ok(());
    };
    let context = (item.hDC, &item.rcItem);
    match item.CtlID as i32 {
        TITLE_ID => graphics.paint_text(
            target,
            context,
            &state.setup.title,
            &graphics.fonts.title,
            false,
        ),
        TEXT_ID => graphics.paint_text(
            target,
            context,
            &state.setup.text,
            &graphics.fonts.body,
            true,
        ),
        id => {
            let index = (id - FIRST_BUTTON_ID) as usize;
            let Some(label) = state.setup.labels.get(index) else {
                return Ok(());
            };
            let flags = item.itemState;
            let has = |flag: ODS_FLAGS| flags.0 & flag.0 != 0;
            let button = ButtonState {
                main: index == 0,
                hovered: state.hovered.get() == Some(index),
                pressed: has(ODS_SELECTED),
                focused: has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT),
            };
            graphics.paint_button(target, context, label, &button)
        }
    }
}

/// Watches the pointer over a button, to light it up.
pub(super) extern "system" fn button_procedure(
    button: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: Windows calls this on the window's thread for our buttons,
    // whose parent is a message window.
    unsafe {
        let index = (GetDlgCtrlID(button) - FIRST_BUTTON_ID) as usize;
        let state = GetParent(button).ok().and_then(|parent| state_of(parent));
        match message {
            WM_MOUSEMOVE => {
                if let Some(state) = state
                    && state.hovered.get() != Some(index)
                {
                    state.hovered.set(Some(index));
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: button,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut track);
                    let _ = InvalidateRect(Some(button), None, false);
                }
            }
            WM_MOUSELEAVE => {
                if let Some(state) = state
                    && state.hovered.get() == Some(index)
                {
                    state.hovered.set(None);
                    let _ = InvalidateRect(Some(button), None, false);
                }
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(button, Some(button_procedure), 0);
            }
            _ => {}
        }
        DefSubclassProc(button, message, wparam, lparam)
    }
}
