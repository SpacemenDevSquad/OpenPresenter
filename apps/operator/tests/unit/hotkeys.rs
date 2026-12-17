use crate::hotkeys::{is_bare, label, parse, text};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use std::str::FromStr;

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
