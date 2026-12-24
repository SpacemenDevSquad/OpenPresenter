//! The server on a real port on this computer, with a WebSocket client.

use super::*;
use crate::RemoteAction;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, channel};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

type Client = WebSocket<MaybeTlsStream<TcpStream>>;

/// A folder of its own for a test's web files.
fn web_files(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-network-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("makes the folder");
    folder
}

fn settings(allow_new_devices: bool) -> RemoteSettings {
    RemoteSettings {
        enabled: true,
        allow_new_devices,
        password: "amen".into(),
    }
}

fn start(test: &str, remote: RemoteSettings, keys: &[&str]) -> (Server, Receiver<Event>, PathBuf) {
    let folder = web_files(test);
    let (sender, events) = channel();
    let server = Server::start(
        0,
        folder.clone(),
        true,
        remote,
        keys.iter().map(|key| key.to_string()),
        move |event| {
            let _ = sender.send(event);
        },
    )
    .expect("starts");
    (server, events, folder)
}

fn connect(server: &Server) -> Client {
    let address = format!("ws://127.0.0.1:{}/socket/remote", server.port());
    tungstenite::connect(address).expect("connects").0
}

fn say(client: &mut Client, json: &str) -> serde_json::Value {
    client.send(Message::text(json)).expect("sends");
    hear(client)
}

fn hear(client: &mut Client) -> serde_json::Value {
    loop {
        if let Message::Text(text) = client.read().expect("hears") {
            return serde_json::from_str(&text).expect("json");
        }
    }
}

fn next_event(events: &Receiver<Event>) -> Event {
    events
        .recv_timeout(Duration::from_secs(5))
        .expect("an event")
}

fn get(server: &Server, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", server.port())).expect("connects");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n"
    )
    .expect("asks");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("reads");
    answer
}

#[test]
fn a_port_in_use_is_reported_as_taken() {
    let other = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).expect("binds");
    let port = other.local_addr().expect("address").port();
    let started = Server::start(port, web_files("taken"), true, settings(true), [], |_| {});
    assert!(matches!(started, Err(NetworkError::PortTaken(taken)) if taken == port));
}

#[test]
fn stopping_frees_the_port() {
    let (server, _events, _folder) = start("stop", settings(true), &[]);
    let port = server.port();
    server.stop();
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).expect("the port is free");
}

#[test]
fn the_web_files_are_served_once_installed() {
    let (server, _events, folder) = start("pages", settings(true), &[]);
    let missing = get(&server, "/");
    assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
    assert!(!missing.contains("<"), "no page of its own: {missing}");
    std::fs::write(folder.join("index.html"), "<p>the remote</p>").expect("writes");
    let served = get(&server, "/");
    assert!(served.starts_with("HTTP/1.1 200"), "{served}");
    assert!(served.contains("<p>the remote</p>"));
}

#[test]
fn the_pages_are_served_only_while_hosting_but_remotes_still_connect() {
    let (server, _events, folder) = start("hosting", settings(true), &["phone"]);
    std::fs::write(folder.join("index.html"), "<p>the remote</p>").expect("writes");
    server.set_hosting(false);
    let refused = get(&server, "/");
    assert!(refused.starts_with("HTTP/1.1 404"), "{refused}");
    assert!(!refused.contains("<p>the remote</p>"));
    let mut phone = connect(&server);
    assert_eq!(
        say(&mut phone, r#"{"type":"hello","key":"phone"}"#)["type"],
        "welcome"
    );
    server.set_hosting(true);
    assert!(get(&server, "/").starts_with("HTTP/1.1 200"));
}

#[test]
fn a_device_pairs_signs_in_again_and_moves_through_slides() {
    let (server, events, _folder) = start("pair", settings(true), &[]);

    let mut stranger = connect(&server);
    let wrong = say(&mut stranger, r#"{"type":"pair","password":"nope"}"#);
    assert_eq!(wrong["reason"], "wrong_password");

    let mut phone = connect(&server);
    let paired = say(
        &mut phone,
        r#"{"type":"pair","password":"amen","name":"Phone"}"#,
    );
    let key = paired["key"].as_str().expect("a key").to_owned();
    assert_eq!(
        next_event(&events),
        Event::Paired {
            name: "Phone".into(),
            key: key.clone()
        }
    );
    assert_eq!(next_event(&events), Event::Connected { key: key.clone() });
    phone
        .send(Message::text(r#"{"type":"next"}"#))
        .expect("sends");
    phone
        .send(Message::text(r#"{"type":"black"}"#))
        .expect("sends");
    assert_eq!(
        next_event(&events),
        Event::Action {
            key: key.clone(),
            action: RemoteAction::Next
        }
    );
    assert_eq!(
        next_event(&events),
        Event::Action {
            key: key.clone(),
            action: RemoteAction::Black
        }
    );
    phone.close(None).expect("closes");
    assert_eq!(
        next_event(&events),
        Event::Disconnected { key: key.clone() }
    );

    server.set_remote(settings(false));
    let mut again = connect(&server);
    let hello = format!(r#"{{"type":"hello","key":"{key}"}}"#);
    assert_eq!(say(&mut again, &hello)["type"], "welcome");
    let mut newcomer = connect(&server);
    let refused = say(&mut newcomer, r#"{"type":"pair","password":"amen"}"#);
    assert_eq!(refused["reason"], "new_devices_off");
}

#[test]
fn forgetting_a_device_or_turning_the_remote_off_signs_devices_out() {
    let (server, events, _folder) = start("forget", settings(true), &["tablet", "phone"]);
    let mut tablet = connect(&server);
    assert_eq!(
        say(&mut tablet, r#"{"type":"hello","key":"tablet"}"#)["type"],
        "welcome"
    );
    let mut phone = connect(&server);
    assert_eq!(
        say(&mut phone, r#"{"type":"hello","key":"phone"}"#)["type"],
        "welcome"
    );
    let _ = next_event(&events);
    let _ = next_event(&events);

    server.forget_device("tablet");
    assert_eq!(hear(&mut tablet)["reason"], "unknown_device");
    let mut returning = connect(&server);
    let refused = say(&mut returning, r#"{"type":"hello","key":"tablet"}"#);
    assert_eq!(refused["reason"], "unknown_device");

    server.set_remote(RemoteSettings::default());
    assert_eq!(hear(&mut phone)["reason"], "remote_off");
}
