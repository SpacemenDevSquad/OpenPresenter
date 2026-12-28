use super::*;
use crate::LiveSlide;
use crate::pairing::{PairingSettings, PairingState};

fn state(allow_new_devices: bool, require_password: bool) -> PairingState {
    PairingState {
        settings: PairingSettings {
            allowed: true,
            allow_new_devices,
            require_password,
            password: "amen".into(),
        },
        ..PairingState::default()
    }
}

#[test]
fn remotes_sign_in_pair_and_ask_for_actions_in_json() {
    let pair: Request =
        serde_json::from_str(r#"{"type":"pair","password":"amen","name":"Phone"}"#).expect("reads");
    assert_eq!(
        pair,
        Request::Pair {
            password: "amen".into(),
            name: "Phone".into()
        }
    );
    let bare: Request = serde_json::from_str(r#"{"type":"pair"}"#).expect("reads");
    assert!(
        matches!(bare, Request::Pair { name, password } if name.is_empty() && password.is_empty())
    );
    let sign_in: Request =
        serde_json::from_str(r#"{"type":"sign_in","secret":"abc","name":"Lectern"}"#)
            .expect("reads");
    assert_eq!(
        sign_in,
        Request::SignIn {
            secret: "abc".into(),
            name: "Lectern".into()
        }
    );
    let actions: Vec<Option<RemoteAction>> = [
        r#"{"type":"next","playlist":"ab","slide":3}"#,
        r#"{"type":"previous"}"#,
        r#"{"type":"go_to","playlist":"ab","slide":7}"#,
        r#"{"type":"run_macro","id":4}"#,
        r#"{"type":"prop","id":5,"on":false}"#,
        r#"{"type":"timer","id":6,"running":true}"#,
        r#"{"type":"reset_timer","id":6}"#,
        r#"{"type":"rename"}"#,
    ]
    .iter()
    .map(|json| {
        serde_json::from_str::<Request>(json)
            .expect("reads")
            .action()
    })
    .collect();
    assert_eq!(
        actions,
        [
            Some(RemoteAction::Next {
                from: LiveSlide {
                    playlist: Some("ab".into()),
                    slide: Some(3)
                }
            }),
            // Nothing open, nothing live.
            Some(RemoteAction::Previous {
                from: LiveSlide::default()
            }),
            Some(RemoteAction::GoTo {
                playlist: "ab".into(),
                slide: 7
            }),
            Some(RemoteAction::RunMacro { id: 4 }),
            Some(RemoteAction::SetProp { id: 5, on: false }),
            Some(RemoteAction::SetTimer {
                id: 6,
                running: true
            }),
            Some(RemoteAction::ResetTimer { id: 6 }),
            None
        ]
    );
    // Black and clear are no longer asked for here.
    for gone in ["black", "clear", "jump"] {
        assert!(serde_json::from_str::<Request>(&format!(r#"{{"type":"{gone}"}}"#)).is_err());
    }
    let fetch: Request =
        serde_json::from_str(r#"{"type":"fetch","names":["playlist","font/1"]}"#).expect("reads");
    assert_eq!(
        fetch,
        Request::Fetch {
            names: vec!["playlist".into(), "font/1".into()]
        }
    );
    assert_eq!(fetch.action(), None);
    // An action without what it acts on isn't one.
    assert!(serde_json::from_str::<Request>(r#"{"type":"run_macro"}"#).is_err());
}

#[test]
fn replies_say_what_happened_and_why() {
    let refused = serde_json::to_value(Reply::Refused {
        reason: Refusal::WrongPassword,
    })
    .expect("writes");
    assert_eq!(refused["type"], "refused");
    assert_eq!(refused["reason"], "wrong_password");
    let options = serde_json::to_value(Reply::Options {
        controller: true,
        new_devices: false,
        password: true,
    })
    .expect("writes");
    assert_eq!(options["type"], "options");
    assert_eq!(options["new_devices"], false);
    let paired = serde_json::to_value(Reply::Paired { secret: "s".into() }).expect("writes");
    assert_eq!(paired["secret"], "s");
}

#[test]
fn the_live_slide_names_its_playlist() {
    let live = serde_json::to_value(Reply::Live {
        live: LiveSlide {
            playlist: Some("ab".into()),
            slide: Some(2),
        },
    })
    .expect("writes");
    assert_eq!(
        live,
        serde_json::json!({"type": "live", "playlist": "ab", "slide": 2})
    );
    let nothing = serde_json::to_value(Reply::Live {
        live: LiveSlide::default(),
    })
    .expect("writes");
    assert_eq!(nothing["slide"], serde_json::Value::Null);
}

#[test]
fn devices_are_told_what_they_may_do() {
    assert_eq!(
        Reply::options(&state(true, false)),
        Reply::Options {
            controller: true,
            new_devices: true,
            password: false
        }
    );
    let mut controller_off = state(true, true);
    controller_off.settings.allowed = false;
    assert_eq!(
        Reply::options(&controller_off),
        Reply::Options {
            controller: false,
            new_devices: false,
            password: true
        }
    );
}
