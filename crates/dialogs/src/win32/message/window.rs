//! The message's window: made, its controls placed, run until a button is
//! chosen, then closed. What it does with each message Windows sends is in
//! `procedure`.

// The Windows calls are `unsafe` in the windows crate; each block says why
// it is sound.
#![allow(unsafe_code)]

use super::drawing::Graphics;
use super::layout::{Area, Layout, WIDTH};
use super::procedure::{button_procedure, procedure};
use crate::Level;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1HwndRenderTarget, ID2D1SvgDocument,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetActiveWindow, SetFocus};
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// The control numbers: the title, the text, and the first button (the
/// others follow it).
pub(super) const TITLE_ID: i32 = 10;
pub(super) const TEXT_ID: i32 = 11;
pub(super) const FIRST_BUTTON_ID: i32 = 100;
/// A static control that its parent draws. The windows crate keeps this
/// in a part of the API nothing else here needs.
const SS_OWNERDRAW: u32 = 13;

/// Everything the window is made from.
pub(super) struct Setup {
    pub(super) graphics: Graphics,
    pub(super) layout: Layout,
    pub(super) level: Level,
    pub(super) title: String,
    pub(super) text: String,
    pub(super) labels: Vec<String>,
}

/// The window's state, shared by its window procedure. Only read through
/// shared references (with cells), since Windows can call the procedure
/// again from inside it.
pub(super) struct State {
    pub(super) setup: Setup,
    pub(super) dpi: Cell<u32>,
    pub(super) target: RefCell<Option<ID2D1HwndRenderTarget>>,
    pub(super) icon: RefCell<Option<ID2D1SvgDocument>>,
    pub(super) controls: RefCell<Option<ID2D1DCRenderTarget>>,
    pub(super) hovered: Cell<Option<usize>>,
    pub(super) answer: Cell<Option<usize>>,
}

/// Shows the window and waits; returns the index of the button chosen.
pub(super) fn run(setup: Setup) -> Result<usize> {
    let last = setup.labels.len().saturating_sub(1);
    // SAFETY: these only read the thread's active window and its scale.
    let (owner, dpi) = unsafe {
        let owner = GetActiveWindow();
        let dpi = match GetDpiForWindow(owner) {
            0 => GetDpiForSystem(),
            dpi => dpi,
        };
        (owner, dpi)
    };
    let state = Box::into_raw(Box::new(State {
        setup,
        dpi: Cell::new(dpi),
        target: RefCell::new(None),
        icon: RefCell::new(None),
        controls: RefCell::new(None),
        hovered: Cell::new(None),
        answer: Cell::new(None),
    }));
    // SAFETY: `state` stays alive until the window is destroyed below
    // (after which the procedure no longer sees it) and is then freed
    // once. Every call here is on the thread that owns the window.
    unsafe {
        let window = match create(&*state, owner) {
            Ok(window) => window,
            Err(error) => {
                drop(Box::from_raw(state));
                return Err(error);
            }
        };
        if !owner.is_invalid() {
            let _ = EnableWindow(owner, false);
        }
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        if let Ok(first) = GetDlgItem(Some(window), FIRST_BUTTON_ID) {
            let _ = SetFocus(Some(first));
        }
        let mut message = MSG::default();
        while (*state).answer.get().is_none() {
            let result = GetMessageW(&mut message, None, 0, 0);
            if result.0 == 0 {
                // The app is quitting: let its own loop see that too.
                PostQuitMessage(message.wParam.0 as i32);
                (*state).answer.set(Some(last));
                break;
            }
            if result.0 == -1 {
                (*state).answer.set(Some(last));
                break;
            }
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        // Give the app's window back before this one goes, so it gets the
        // keyboard again.
        if !owner.is_invalid() {
            let _ = EnableWindow(owner, true);
        }
        let _ = DestroyWindow(window);
        let state = Box::from_raw(state);
        Ok(state.answer.get().unwrap_or(last))
    }
}

/// Makes the window and its controls, placed for its scale.
///
/// # Safety
///
/// `state` must outlive the window.
unsafe fn create(state: &State, owner: HWND) -> Result<HWND> {
    // SAFETY: the class name and strings live through the calls; `state`
    // outlives the window (the caller's promise).
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("OpenPresenterMessage");
        let description = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        };
        // Registering twice fails harmlessly: the class is already there.
        RegisterClassExW(&description);
        let (left, top, width, height) = placement(state, owner);
        let window = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class,
            &HSTRING::from(state.setup.title.as_str()),
            WS_POPUP | WS_CLIPCHILDREN,
            left,
            top,
            width,
            height,
            (!owner.is_invalid()).then_some(owner),
            None,
            Some(instance.into()),
            Some(std::ptr::from_ref(state).cast()),
        )?;
        let corners = DWMWCP_ROUND;
        // Rounded corners on Windows 11; Windows 10 says no and keeps them
        // square.
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&corners).cast(),
            size_of_val(&corners) as u32,
        );
        let control = |class: PCWSTR, text: &str, style: WINDOW_STYLE, id: i32| {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &HSTRING::from(text),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                Some(window),
                Some(HMENU(id as isize as *mut _)),
                Some(instance.into()),
                None,
            )
        };
        control(
            w!("STATIC"),
            &state.setup.title,
            WINDOW_STYLE(SS_OWNERDRAW),
            TITLE_ID,
        )?;
        control(
            w!("STATIC"),
            &state.setup.text,
            WINDOW_STYLE(SS_OWNERDRAW),
            TEXT_ID,
        )?;
        for (index, label) in state.setup.labels.iter().enumerate() {
            let button = control(
                w!("BUTTON"),
                label,
                WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                FIRST_BUTTON_ID + index as i32,
            )?;
            let _ = SetWindowSubclass(button, Some(button_procedure), 0, 0);
        }
        place_controls(window, state);
        Ok(window)
    }
}

/// Where the window goes, in pixels: over the app's window, or in the
/// middle of the main display, and never off its display.
fn placement(state: &State, owner: HWND) -> (i32, i32, i32, i32) {
    let scale = state.dpi.get() as f32 / 96.0;
    let width = (WIDTH * scale).round() as i32;
    let height = (state.setup.layout.height * scale).round() as i32;
    let mut display = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut over = RECT::default();
    // SAFETY: these only read; `display` and `over` are written by them.
    unsafe {
        let monitor = MonitorFromWindow(owner, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(monitor, &mut display);
        if owner.is_invalid() || GetWindowRect(owner, &mut over).is_err() {
            over = display.rcWork;
        }
    }
    let work = display.rcWork;
    let left = (over.left + (over.right - over.left - width) / 2)
        .clamp(work.left, (work.right - width).max(work.left));
    let top = (over.top + (over.bottom - over.top - height) / 2)
        .clamp(work.top, (work.bottom - height).max(work.top));
    (left, top, width, height)
}

/// Puts each control where the layout says, at the window's scale.
pub(super) fn place_controls(window: HWND, state: &State) {
    let scale = state.dpi.get() as f32 / 96.0;
    let layout = &state.setup.layout;
    let mut areas = vec![(TITLE_ID, layout.title), (TEXT_ID, layout.text)];
    for (index, area) in layout.buttons.iter().enumerate() {
        areas.push((FIRST_BUTTON_ID + index as i32, *area));
    }
    for (id, area) in areas {
        let Area {
            left,
            top,
            width,
            height,
        } = area;
        // SAFETY: moving our own child windows.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(window), id) {
                let _ = SetWindowPos(
                    control,
                    None,
                    (left * scale).round() as i32,
                    (top * scale).round() as i32,
                    (width * scale).round() as i32,
                    (height * scale).round() as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}
