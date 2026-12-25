//! Remotes on a real port on this computer, through the encrypted channel.

use super::*;
use crate::test_remote::{Remote, closes, open_socket};
use crate::{
    Controls, Identity, MacroButton, PropButton, RemoteAction, RemoteSettings, Server,
    SlideButtons, TimerRow, TimerTime,
};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};
use tungstenite::Message;

fn settings(allow_new_devices: bool, password: &str) -> RemoteSettings {
    RemoteSettings {
        allow_controller: true,
        allow_new_devices,
        require_password: !password.is_empty(),
        password: password.into(),
    }
}

fn start(
    test: &str,
    remote: RemoteSettings,
    devices: &[(&str, &str)],
) -> (Server, Receiver<Event>) {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-remote-{test}-{}",
        std::process::id()
    ));
    let (sender, events) = channel();
    let server = Server::start(
        0,
        folder,
        false,
        Identity::generate().expect("a signing key"),
        remote,
        devices
            .iter()
            .map(|(key, name)| (key.to_string(), name.to_string())),
        move |event| {
            let _ = sender.send(event);
        },
    )
    .expect("starts");
    (server, events)
}

fn next_event(events: &Receiver<Event>) -> Event {
    events
        .recv_timeout(Duration::from_secs(5))
        .expect("an event")
}

#[test]
fn a_device_pairs_with_the_code_both_screens_show_and_signs_in_again() {
    let (server, events) = start("pair", settings(true, "amen"), &[]);
    let (mut phone, options) = Remote::with_options(server.port());
    assert_eq!(options["controller"], true);
    assert_eq!(options["new_devices"], true);
    assert_eq!(options["password"], true);

    phone.send(r#"{"type":"pairing","name":"  iPhone  Safari "}"#);
    let Event::Pairing {
        connection,
        name,
        code,
    } = next_event(&events)
    else {
        panic!("pairing first");
    };
    assert_eq!(name, "iPhone Safari");
    assert_eq!(code, phone.code, "both screens show the same code");

    let wrong = phone.say(r#"{"type":"pair","password":"nope"}"#);
    assert_eq!(wrong["reason"], "wrong_password");
    let paired = phone.say(r#"{"type":"pair","password":"amen","name":"Pastor's iPhone"}"#);
    assert_eq!(paired["type"], "paired");
    let secret = paired["secret"].as_str().expect("a secret").to_owned();
    assert_eq!(
        next_event(&events),
        Event::Paired {
            name: "Pastor's iPhone".into(),
            key: secret.clone()
        }
    );
    assert_eq!(next_event(&events), Event::PairingEnded { connection });
    assert_eq!(
        next_event(&events),
        Event::Connected {
            key: secret.clone()
        }
    );
    phone.send(r#"{"type":"next","slide":0}"#);
    assert_eq!(
        next_event(&events),
        Event::Action {
            key: secret.clone(),
            action: RemoteAction::Next {
                from: crate::LiveSlide {
                    playlist: None,
                    slide: Some(0)
                }
            }
        }
    );
    drop(phone);
    assert_eq!(
        next_event(&events),
        Event::Disconnected {
            key: secret.clone()
        }
    );

    // New devices off: the paired one still signs in, as the same
    // OpenPresenter; a new one is told it can't pair.
    server.set_remote(settings(false, "amen"));
    let (mut again, options) = Remote::with_options(server.port());
    assert_eq!(options["new_devices"], false);
    let signed_in = again.say(&format!(r#"{{"type":"sign_in","secret":"{secret}"}}"#));
    assert_eq!(signed_in["type"], "signed_in");
    let (mut newcomer, _) = Remote::with_options(server.port());
    assert_eq!(newcomer.identity, again.identity);
    assert_ne!(
        newcomer.code, again.code,
        "every connection has its own keys"
    );
    let refused = newcomer.say(r#"{"type":"pairing","name":"Tablet"}"#);
    assert_eq!(refused["reason"], "new_devices_off");
    assert!(newcomer.closes());
}

#[test]
fn without_a_required_password_a_device_pairs_with_none() {
    let (server, _events) = start("no-password", settings(true, ""), &[]);
    let (mut phone, options) = Remote::with_options(server.port());
    assert_eq!(options["password"], false);
    let paired = phone.say(r#"{"type":"pair","name":"Phone"}"#);
    assert_eq!(paired["type"], "paired");
}

#[test]
fn a_required_password_never_set_lets_nobody_pair() {
    let mut remote = settings(true, "");
    remote.require_password = true;
    let (server, _events) = start("unset-password", remote, &[]);
    let (mut phone, _) = Remote::with_options(server.port());
    let refused = phone.say(r#"{"type":"pair","name":"Phone"}"#);
    assert_eq!(refused["reason"], "no_password");
}

#[test]
fn guessing_passwords_closes_the_connection_after_a_few() {
    let (server, _events) = start("guesses", settings(true, "amen"), &[]);
    let (mut phone, _) = Remote::with_options(server.port());
    for _ in 0..5 {
        let refused = phone.say(r#"{"type":"pair","password":"nope"}"#);
        assert_eq!(refused["reason"], "wrong_password");
    }
    assert!(phone.closes());
}

#[test]
fn controllers_turned_off_are_signed_out_and_devices_see_it() {
    let (server, _events) = start(
        "controller-off",
        settings(false, ""),
        &[("tablet", "Tablet")],
    );
    let (mut tablet, _) = Remote::with_options(server.port());
    assert_eq!(
        tablet.say(r#"{"type":"sign_in","secret":"tablet"}"#)["type"],
        "signed_in"
    );
    tablet.hear_controls();
    let (mut watching, _) = Remote::with_options(server.port());
    server.set_remote(RemoteSettings::default());
    assert_eq!(tablet.hear()["reason"], "controller_off");
    let options = watching.hear();
    assert_eq!(options["type"], "options");
    assert_eq!(options["controller"], false);
    let refused = watching.say(r#"{"type":"sign_in","secret":"tablet"}"#);
    assert_eq!(refused["reason"], "controller_off");
}

#[test]
fn devices_name_themselves_and_removed_ones_are_signed_out() {
    let (server, events) = start(
        "names",
        settings(false, ""),
        &[("tablet", "Tablet"), ("phone", "Phone")],
    );
    let (mut tablet, _) = Remote::with_options(server.port());
    tablet.say(r#"{"type":"sign_in","secret":"tablet","name":"Lectern"}"#);
    tablet.hear_controls();
    assert_eq!(
        next_event(&events),
        Event::Connected {
            key: "tablet".into()
        }
    );
    assert_eq!(
        next_event(&events),
        Event::Renamed {
            key: "tablet".into(),
            name: "Lectern".into()
        }
    );
    // A right-to-left override, written as JSON escapes it.
    tablet.send(r#"{"type":"rename","name":"  Front\u202e row  "}"#);
    assert_eq!(
        next_event(&events),
        Event::Renamed {
            key: "tablet".into(),
            name: "Front row".into()
        }
    );
    // The same name as before changes nothing.
    let (mut phone, _) = Remote::with_options(server.port());
    phone.say(r#"{"type":"sign_in","secret":"phone","name":"Phone"}"#);
    assert_eq!(
        next_event(&events),
        Event::Connected {
            key: "phone".into()
        }
    );

    server.forget_device("tablet");
    assert_eq!(tablet.hear()["reason"], "unknown_device");
    assert_eq!(
        next_event(&events),
        Event::Disconnected {
            key: "tablet".into()
        }
    );
    let (mut returning, _) = Remote::with_options(server.port());
    let refused = returning.say(r#"{"type":"sign_in","secret":"tablet"}"#);
    assert_eq!(refused["reason"], "unknown_device");
}

#[test]
fn remotes_connect_while_the_pages_are_not_hosted() {
    let (server, _events) = start("not-hosting", settings(true, ""), &[]);
    server.set_hosting(false);
    let (_phone, options) = Remote::with_options(server.port());
    assert_eq!(options["controller"], true);
}

#[test]
fn a_connection_that_skips_the_handshake_or_breaks_its_word_is_closed() {
    let (server, _events) = start("handshake", settings(true, ""), &[]);
    let mut plain = open_socket(server.port());
    plain
        .send(Message::text(r#"{"type":"pair","name":"Phone"}"#))
        .expect("sends");
    assert!(closes(&mut plain));

    // The key it shows isn't the one it committed to.
    let mut liar = open_socket(server.port());
    let hello = format!(r#"{{"type":"hello","commitment":"{}"}}"#, "00".repeat(32));
    liar.send(Message::text(hello)).expect("sends");
    assert!(matches!(liar.read(), Ok(Message::Text(_))));
    let key = format!(r#"{{"type":"key","key":"{}"}}"#, "09".repeat(32));
    liar.send(Message::text(key)).expect("sends");
    assert!(closes(&mut liar));
}

#[test]
fn an_action_before_signing_in_is_refused() {
    let (server, events) = start("early", settings(true, ""), &[]);
    let (mut stranger, _) = Remote::with_options(server.port());
    assert_eq!(
        stranger.say(r#"{"type":"next"}"#)["reason"],
        "not_signed_in"
    );
    assert!(events.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn a_name_changed_while_pairing_is_shown_and_a_stopped_pairing_ends() {
    let (server, events) = start("stop-pairing", settings(true, ""), &[]);
    let (mut phone, _) = Remote::with_options(server.port());
    phone.send(r#"{"type":"pairing","name":"iPhone"}"#);
    let Event::Pairing { connection, .. } = next_event(&events) else {
        panic!("pairing first");
    };
    // The same name again isn't news.
    phone.send(r#"{"type":"pairing","name":"iPhone"}"#);
    phone.send(r#"{"type":"pairing","name":"Pastor's iPhone"}"#);
    assert_eq!(
        next_event(&events),
        Event::Pairing {
            connection,
            name: "Pastor's iPhone".into(),
            code: phone.code.clone()
        }
    );
    server.stop_pairing(connection);
    assert_eq!(phone.hear()["reason"], "pairing_stopped");
    assert!(phone.closes());
    assert_eq!(next_event(&events), Event::PairingEnded { connection });
    // Another device pairs as before.
    let (mut tablet, _) = Remote::with_options(server.port());
    assert_eq!(
        tablet.say(r#"{"type":"pair","name":"Tablet"}"#)["type"],
        "paired"
    );
}

#[test]
fn controllers_get_the_controls_once_then_only_what_changes() {
    let (server, events) = start("controls", settings(false, ""), &[("tablet", "Tablet")]);
    let mut controls = Controls {
        slides: SlideButtons {
            previous: false,
            next: true,
        },
        macros: vec![MacroButton {
            id: 1,
            name: "Welcome".into(),
            symbol: "star".into(),
            running: false,
        }],
        props: vec![PropButton {
            id: 7,
            name: "Logo".into(),
            on: false,
        }],
        timers: Vec::new(),
        ..Controls::default()
    };
    server.set_controls(controls.clone());
    let (mut tablet, _) = Remote::with_options(server.port());
    tablet.say(r#"{"type":"sign_in","secret":"tablet"}"#);
    let [slides, _, macros, props, timers, _] = tablet.hear_controls();
    assert_eq!(
        (slides["previous"].clone(), slides["next"].clone()),
        (false.into(), true.into())
    );
    assert_eq!(macros["macros"][0]["name"], "Welcome");
    assert_eq!(props["props"][0]["id"], 7);
    assert_eq!(timers["timers"], serde_json::json!([]));

    server.set_prop_picture(7, 2, 1, vec![255, 0, 0, 255, 0, 0, 0, 0]);
    let picture = tablet.hear();
    assert_eq!(
        (picture["type"].clone(), picture["prop"].clone()),
        ("picture".into(), 7.into())
    );
    assert!(
        picture["jpeg"]
            .as_str()
            .is_some_and(|jpeg| jpeg.starts_with("/9j/"))
    );

    // The same again sends nothing: the next message is the timer.
    server.set_controls(controls.clone());
    controls.timers.push(TimerRow {
        id: 3,
        name: "Countdown".into(),
        time: TimerTime::Running(SystemTime::now() + Duration::from_secs(60)),
        keeps_counting: false,
    });
    server.set_controls(controls);
    let timers = tablet.hear();
    assert_eq!(timers["type"], "timers");
    assert_eq!(timers["timers"][0]["running"], true);
    let left = timers["timers"][0]["left"].as_i64().expect("time left");
    assert!((50_000..=60_000).contains(&left), "{left}");

    assert_eq!(
        next_event(&events),
        Event::Connected {
            key: "tablet".into()
        }
    );
    tablet.send(r#"{"type":"prop","id":7,"on":true}"#);
    assert_eq!(
        next_event(&events),
        Event::Action {
            key: "tablet".into(),
            action: RemoteAction::SetProp { id: 7, on: true }
        }
    );
}
