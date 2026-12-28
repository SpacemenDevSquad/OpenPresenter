//! The server on a real port on this computer.

use super::*;
use crate::test_remote::Remote;
use std::io::{Read, Write};
use std::net::TcpStream;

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

fn start(test: &str, port: u16) -> Result<(Server, PathBuf), NetworkError> {
    let folder = web_files(test);
    let identity = Identity::generate().expect("a signing key");
    let server = Server::start(
        port,
        folder.clone(),
        true,
        identity,
        PairingSettings::default(),
        [],
        |_| {},
    )?;
    Ok((server, folder))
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
    let started = start("taken", port);
    assert!(matches!(started, Err(NetworkError::PortTaken(taken)) if taken == port));
}

#[test]
fn stopping_frees_the_port() {
    let (server, _folder) = start("stop", 0).expect("starts");
    let port = server.port();
    server.stop();
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).expect("the port is free");
}

#[test]
fn the_web_files_are_served_only_once_installed_and_while_hosting() {
    let (server, folder) = start("pages", 0).expect("starts");
    let missing = get(&server, "/");
    assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
    assert!(!missing.contains('<'), "no page of its own: {missing}");
    std::fs::write(folder.join("index.html"), "<p>the remote</p>").expect("writes");
    let served = get(&server, "/");
    assert!(served.starts_with("HTTP/1.1 200"), "{served}");
    assert!(served.contains("<p>the remote</p>"));

    server.set_hosting(false);
    let refused = get(&server, "/");
    assert!(refused.starts_with("HTTP/1.1 404"), "{refused}");
    assert!(!refused.contains('<'));
    server.set_hosting(true);
    assert!(get(&server, "/").starts_with("HTTP/1.1 200"));
}

#[test]
fn every_device_is_told_the_theme_and_follows_a_change() {
    let (server, _folder) = start("theme", 0).expect("starts");
    let mut before = Remote::connect(server.port());
    assert_eq!(before.hear()["name"], "violet", "until the operator says");
    server.set_theme("orange");
    let (mut after, _) = Remote::with_options(server.port());
    // The one already connected is told; then the same again sends nothing.
    assert_eq!(before.hear()["type"], "options");
    let changed = before.hear();
    assert_eq!(
        (changed["type"].clone(), changed["name"].clone()),
        ("theme".into(), "orange".into())
    );
    server.set_theme("orange");
    server.set_theme("dark");
    assert_eq!(before.hear()["name"], "dark");
    assert_eq!(after.hear()["name"], "dark");
}
