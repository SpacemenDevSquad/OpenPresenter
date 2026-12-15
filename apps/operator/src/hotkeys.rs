//! Hotkeys that run macros (ADR-0015), even while another app is in
//! front.
//!
//! The `global-hotkey` crate registers them with the system: Carbon's
//! hotkeys on macOS (no Accessibility permission needed), `RegisterHotKey`
//! on Windows, and X11's key grabs on Linux. Linux under Wayland has no
//! such thing for apps, so there they work only while OpenPresenter is in
//! front: the window's key presses are matched here instead.
//!
//! A hotkey is **recorded** from the key actually pressed. Slint's key
//! events only carry the typed character (on a Mac, ⌥1 types "¡"), so the
//! window's key events are read through Slint's winit hook (shared with
//! [`crate::drops`], ADR-0006), whose physical key codes are the W3C codes
//! `global-hotkey` uses. While recording, the hotkeys are let go, so
//! pressing one that is already used reaches the window.
//!
//! Hotkeys are kept as `global-hotkey`'s text (`control+alt+Digit1`), and
//! shown with the platform's symbols or names (⌃⌥1, Ctrl+Alt+1).

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use slint::winit_030::EventResult;
use slint::winit_030::winit::event::{ElementState, WindowEvent};
use slint::winit_030::winit::keyboard::{ModifiersState, PhysicalKey};
use std::cell::RefCell;
use std::str::FromStr;

/// What the hotkeys know, on the UI thread.
#[derive(Default)]
struct State {
    /// The system's hotkeys; `None` where there are none (Wayland) or they
    /// couldn't start: then the window's key presses are matched.
    manager: Option<GlobalHotKeyManager>,
    /// The hotkeys in use, each with its macro.
    registered: Vec<(HotKey, i64)>,
    /// The next key pressed in the window becomes a hotkey.
    recording: bool,
    /// The modifier keys held down, as the window last heard.
    modifiers: ModifiersState,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Starts the system's hotkeys (on the UI thread, which on macOS must be
/// the main thread). A press runs its macro on the UI thread.
pub fn start() {
    let manager = if platform::has_system_hotkeys() {
        GlobalHotKeyManager::new()
            .map_err(|error| tracing::warn!(%error, "hotkeys work only in OpenPresenter"))
            .ok()
    } else {
        tracing::info!("no system hotkeys here: they work only in OpenPresenter");
        None
    };
    if manager.is_some() {
        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            if event.state() != HotKeyState::Pressed {
                return;
            }
            let id = event.id();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(macro_id) = macro_for(id) {
                    crate::with_controller(|controller| controller.hotkey_pressed(macro_id));
                }
            });
        }));
    }
    STATE.with(|state| state.borrow_mut().manager = manager);
}

/// Uses `hotkeys` (each with its macro) from now on, in place of the ones
/// before. Returns the macros whose hotkey the system refused (another
/// app has it).
pub fn set(hotkeys: Vec<(HotKey, i64)>) -> Vec<i64> {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = &mut *state;
        let mut refused = Vec::new();
        if let Some(manager) = &state.manager {
            let old: Vec<HotKey> = state.registered.iter().map(|(hotkey, _)| *hotkey).collect();
            if let Err(error) = manager.unregister_all(&old) {
                tracing::warn!(%error, "couldn't let go of the old hotkeys");
            }
            if !state.recording {
                for (hotkey, macro_id) in &hotkeys {
                    if let Err(error) = manager.register(*hotkey) {
                        tracing::warn!(%error, hotkey = %hotkey, "a hotkey is taken");
                        refused.push(*macro_id);
                    }
                }
            }
        }
        state.registered = hotkeys;
        refused
    })
}

/// Starts (or stops) recording: the next key pressed in the window
/// becomes a hotkey ([`crate::controller::Controller::hotkey_recorded`]).
/// The hotkeys are let go meanwhile, and taken again after.
pub fn record(on: bool) {
    let hotkeys = STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.recording = on;
        state.registered.clone()
    });
    set(hotkeys);
}

/// The macro of the hotkey whose `global-hotkey` id is `id`.
fn macro_for(id: u32) -> Option<i64> {
    STATE.with(|state| {
        state
            .borrow()
            .registered
            .iter()
            .find(|(hotkey, _)| hotkey.id() == id)
            .map(|(_, macro_id)| *macro_id)
    })
}

/// A key event of the operator window (from the winit hook in
/// [`crate::drops`]): recorded as a hotkey or command key while recording;
/// otherwise noted for the command keys ([`crate::commands`]), and, where
/// there are no system hotkeys, a hotkey runs its macro. A recorded key or
/// a macro's hotkey never reaches the window.
pub fn window_event(event: &WindowEvent) -> EventResult {
    match event {
        WindowEvent::ModifiersChanged(modifiers) => {
            STATE.with(|state| state.borrow_mut().modifiers = modifiers.state());
            EventResult::Propagate
        }
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            // winit's key names are the W3C codes (`KeyA`, `Digit1`, `F5`).
            let code = match event.physical_key {
                PhysicalKey::Code(code) => Code::from_str(&format!("{code:?}")).ok(),
                PhysicalKey::Unidentified(_) => None,
            };
            let Some(code) = code.filter(|code| !is_modifier(*code)) else {
                crate::commands::note_pressed(None);
                return EventResult::Propagate;
            };
            let (recording, modifiers, in_app) = STATE.with(|state| {
                let state = state.borrow();
                (state.recording, state.modifiers, state.manager.is_none())
            });
            let hotkey = HotKey::new(Some(modifiers_of(modifiers)), code);
            // Which commands it is, for the key handlers Slint runs next
            // (ADR-0015).
            crate::commands::note_pressed((!recording).then_some(hotkey));
            if recording {
                if !event.repeat {
                    // Esc alone cancels.
                    let recorded = (hotkey != HotKey::new(None, Code::Escape)).then_some(hotkey);
                    crate::with_controller(|controller| controller.hotkey_recorded(recorded));
                }
                return EventResult::PreventDefault;
            }
            if in_app
                && !event.repeat
                && let Some(macro_id) = macro_for(hotkey.id())
            {
                crate::with_controller(|controller| controller.hotkey_pressed(macro_id));
                return EventResult::PreventDefault;
            }
            EventResult::Propagate
        }
        _ => EventResult::Propagate,
    }
}

/// The hotkey kept as `text`, if it is one.
pub fn parse(text: &str) -> Option<HotKey> {
    HotKey::from_str(text).ok()
}

/// How `hotkey` is kept ([`parse`] reads it back).
pub fn text(hotkey: HotKey) -> String {
    hotkey.into_string()
}

/// True if `hotkey` has no ⌘, ⌃ or ⌥ (Ctrl, Alt, Windows key): used
/// everywhere, it stops that key working in every other app.
pub fn is_bare(hotkey: HotKey) -> bool {
    !hotkey
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
}

/// What the user sees for `hotkey`: ⌃⌥⇧⌘ then the key on a Mac
/// (`⌃⌥1`), names joined by + elsewhere (`Ctrl+Alt+1`).
pub fn label(hotkey: HotKey) -> String {
    let mods = hotkey.mods;
    let held = [
        (Modifiers::CONTROL, "⌃", "Ctrl"),
        (Modifiers::ALT, "⌥", "Alt"),
        (Modifiers::SHIFT, "⇧", "Shift"),
        (Modifiers::META, "⌘", "Win"),
    ];
    let key = key_name(hotkey.key);
    if cfg!(target_os = "macos") {
        let mut label: String = held
            .iter()
            .filter(|(modifier, _, _)| mods.intersects(*modifier))
            .map(|(_, symbol, _)| *symbol)
            .collect();
        label.push_str(&key);
        label
    } else {
        let mut parts: Vec<&str> = held
            .iter()
            .filter(|(modifier, _, _)| mods.intersects(*modifier))
            .map(|(_, _, name)| *name)
            .collect();
        parts.push(&key);
        parts.join("+")
    }
}

/// A key's name as printed on it: `A` for `KeyA`, `1` for `Digit1`,
/// arrows as arrows; other keys by their code (`F5`, `Space`).
fn key_name(code: Code) -> String {
    let name = code.to_string();
    if let Some(letter) = name.strip_prefix("Key") {
        return letter.into();
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.into();
    }
    if let Some(digit) = name.strip_prefix("Numpad") {
        return format!("Num {digit}");
    }
    match code {
        Code::ArrowUp => "↑".into(),
        Code::ArrowDown => "↓".into(),
        Code::ArrowLeft => "←".into(),
        Code::ArrowRight => "→".into(),
        Code::Minus => "-".into(),
        Code::Equal => "=".into(),
        Code::BracketLeft => "[".into(),
        Code::BracketRight => "]".into(),
        Code::Backslash => "\\".into(),
        Code::Semicolon => ";".into(),
        Code::Quote => "'".into(),
        Code::Backquote => "`".into(),
        Code::Comma => ",".into(),
        Code::Period => ".".into(),
        Code::Slash => "/".into(),
        Code::Enter => "Return".into(),
        Code::Escape => "Esc".into(),
        _ => name,
    }
}

/// The modifier keys themselves never make a hotkey on their own.
fn is_modifier(code: Code) -> bool {
    matches!(
        code,
        Code::ShiftLeft
            | Code::ShiftRight
            | Code::ControlLeft
            | Code::ControlRight
            | Code::AltLeft
            | Code::AltRight
            | Code::MetaLeft
            | Code::MetaRight
            | Code::CapsLock
            | Code::Fn
    )
}

/// winit's held modifiers as `global-hotkey`'s (⌘ and the Windows key are
/// winit's `SUPER`).
fn modifiers_of(held: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    if held.shift_key() {
        modifiers |= Modifiers::SHIFT;
    }
    if held.control_key() {
        modifiers |= Modifiers::CONTROL;
    }
    if held.alt_key() {
        modifiers |= Modifiers::ALT;
    }
    if held.super_key() {
        modifiers |= Modifiers::META;
    }
    modifiers
}

/// Whether this computer lets apps have hotkeys of their own.
mod platform {
    /// Linux under Wayland doesn't (X11 does); macOS and Windows do.
    #[cfg(target_os = "linux")]
    pub fn has_system_hotkeys() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_none()
            && std::env::var("XDG_SESSION_TYPE").map_or(true, |session| session != "wayland")
    }

    #[cfg(not(target_os = "linux"))]
    pub fn has_system_hotkeys() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_are_kept_as_text_and_read_back() {
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Digit1);
        let kept = text(hotkey);
        assert_eq!(kept, "control+alt+Digit1");
        assert_eq!(parse(&kept), Some(hotkey));
        assert_eq!(parse("F5"), Some(HotKey::new(None, Code::F5)));
        assert_eq!(parse("not a key"), None);
    }

    #[test]
    fn labels_use_the_platforms_names() {
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Digit1);
        let expected = if cfg!(target_os = "macos") {
            "⌃⌥1"
        } else {
            "Ctrl+Alt+1"
        };
        assert_eq!(label(hotkey), expected);
        assert_eq!(label(HotKey::new(None, Code::F5)), "F5");
        assert_eq!(label(HotKey::new(None, Code::KeyQ)), "Q");
        assert_eq!(label(HotKey::new(None, Code::ArrowUp)), "↑");
    }

    #[test]
    fn a_hotkey_without_command_control_or_option_is_bare() {
        assert!(is_bare(HotKey::new(None, Code::F5)));
        assert!(is_bare(HotKey::new(Some(Modifiers::SHIFT), Code::KeyA)));
        assert!(!is_bare(HotKey::new(Some(Modifiers::META), Code::KeyA)));
        assert!(!is_bare(HotKey::new(Some(Modifiers::ALT), Code::Digit1)));
    }

    #[test]
    fn winit_key_names_are_w3c_codes() {
        use slint::winit_030::winit::keyboard::KeyCode;
        for (winit, w3c) in [
            (KeyCode::KeyA, Code::KeyA),
            (KeyCode::Digit1, Code::Digit1),
            (KeyCode::F5, Code::F5),
            (KeyCode::ArrowUp, Code::ArrowUp),
            (KeyCode::Space, Code::Space),
            (KeyCode::Numpad1, Code::Numpad1),
        ] {
            assert_eq!(Code::from_str(&format!("{winit:?}")).ok(), Some(w3c));
        }
    }
}
