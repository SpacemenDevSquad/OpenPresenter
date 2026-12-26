//! A mirror pairing with, signing in to and talking with a master on a
//! real port on this computer.

use super::*;
use crate::pairing::PairingSettings;
use crate::{Event, Identity, MirrorEvent, Server};
use std::sync::mpsc::{Receiver, channel};

const WAIT: Duration = Duration::from_secs(5);

fn master(settings: PairingSettings) -> (Server, Receiver<MirrorEvent>) {
    let (events, heard) = channel();
    let server = Server::start(
        0,
        std::env::temp_dir(),
        false,
        Identity::generate().expect("a signing key"),
        PairingSettings::default(),
        [],
        move |event| {
            if let Event::Mirror(event) = event {
                let _ = events.send(event);
            }
        },
    )
    .expect("starts");
    server.set_mirroring(settings, []);
    (server, heard)
}

fn open_to_all() -> PairingSettings {
    PairingSettings {
        allowed: true,
        allow_new_devices: true,
        ..PairingSettings::default()
    }
}

fn mirror(server: &Server, secret: Option<String>) -> (MirrorClient, Receiver<MirrorUpdate>) {
    let (updates, heard) = channel();
    let master = Master {
        host: "127.0.0.1".into(),
        port: server.port(),
        identity: None,
        secret,
    };
    let client = MirrorClient::connect(master, "Laptop".into(), move |update| {
        let _ = updates.send(update);
    })
    .expect("starts its thread");
    (client, heard)
}

/// The next update that `pick` takes, skipping others.
fn wait_for<T>(heard: &Receiver<MirrorUpdate>, pick: impl Fn(MirrorUpdate) -> Option<T>) -> T {
    loop {
        let update = heard.recv_timeout(WAIT).expect("hears the master");
        if let Some(picked) = pick(update) {
            return picked;
        }
    }
}

#[test]
fn a_mirror_pairs_with_the_code_both_show_then_passes_bytes_both_ways() {
    let (server, events) = master(open_to_all());
    let (client, updates) = mirror(&server, None);
    let code = wait_for(&updates, |update| match update {
        MirrorUpdate::Pairing { code } => Some(code),
        _ => None,
    });
    match events.recv_timeout(WAIT).expect("the master hears it") {
        MirrorEvent::Pairing {
            name, code: shown, ..
        } => {
            assert_eq!(name, "Laptop");
            assert_eq!(shown, code);
        }
        other => panic!("not pairing: {other:?}"),
    }
    client.pair("");
    let secret = wait_for(&updates, |update| match update {
        MirrorUpdate::Paired { secret, .. } => Some(secret),
        _ => None,
    });
    wait_for(&updates, |update| {
        (update == MirrorUpdate::SignedIn).then_some(())
    });
    let connection = loop {
        if let MirrorEvent::SignedIn {
            connection, key, ..
        } = events.recv_timeout(WAIT).expect("hears it sign in")
        {
            assert_eq!(key, secret);
            break connection;
        }
    };
    server.send_to_mirror(connection, b"playlist".to_vec());
    let data = wait_for(&updates, |update| match update {
        MirrorUpdate::Data(bytes) => Some(bytes),
        _ => None,
    });
    assert_eq!(data, b"playlist");
    client.send(b"an edit".to_vec());
    loop {
        if let MirrorEvent::Data { bytes, .. } = events.recv_timeout(WAIT).expect("hears it") {
            assert_eq!(bytes, b"an edit");
            break;
        }
    }
}

#[test]
fn a_paired_mirror_signs_in_and_is_signed_out_when_mirroring_goes_off() {
    let (server, _events) = master(open_to_all());
    server.set_mirroring(open_to_all(), [("secret".to_owned(), "Laptop".to_owned())]);
    let (_client, updates) = mirror(&server, Some("secret".into()));
    wait_for(&updates, |update| {
        (update == MirrorUpdate::SignedIn).then_some(())
    });
    server.set_mirroring(
        PairingSettings::default(),
        [("secret".to_owned(), "Laptop".to_owned())],
    );
    let refused = wait_for(&updates, |update| match update {
        MirrorUpdate::Refused(reason) => Some(reason),
        _ => None,
    });
    assert_eq!(refused, Refusal::Off);
}

#[test]
fn a_wrong_password_is_refused_without_closing() {
    let (server, _events) = master(PairingSettings {
        require_password: true,
        password: "amen".into(),
        ..open_to_all()
    });
    let (client, updates) = mirror(&server, None);
    client.pair("wrong");
    let refused = wait_for(&updates, |update| match update {
        MirrorUpdate::Refused(reason) => Some(reason),
        _ => None,
    });
    assert_eq!(refused, Refusal::WrongPassword);
    client.pair("amen");
    wait_for(&updates, |update| {
        (update == MirrorUpdate::SignedIn).then_some(())
    });
}

#[test]
fn another_open_presenter_at_the_same_address_is_refused() {
    let (server, _events) = master(open_to_all());
    let (updates, heard) = channel();
    let master = Master {
        host: "127.0.0.1".into(),
        port: server.port(),
        identity: Some("00".repeat(32)),
        secret: Some("secret".into()),
    };
    let _client = MirrorClient::connect(master, "Laptop".into(), move |update| {
        let _ = updates.send(update);
    })
    .expect("starts its thread");
    let end = wait_for(&heard, |update| match update {
        MirrorUpdate::Ended(end) => Some(end),
        _ => None,
    });
    assert_eq!(end, MirrorEnd::DifferentOpenPresenter);
}

#[test]
fn nothing_listening_ends_as_unreachable() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port();
    let (updates, heard) = channel();
    let master = Master {
        host: "127.0.0.1".into(),
        port,
        identity: None,
        secret: None,
    };
    let _client = MirrorClient::connect(master, "Laptop".into(), move |update| {
        let _ = updates.send(update);
    })
    .expect("starts its thread");
    let end = wait_for(&heard, |update| match update {
        MirrorUpdate::Ended(end) => Some(end),
        _ => None,
    });
    assert_eq!(end, MirrorEnd::Unreachable);
}
