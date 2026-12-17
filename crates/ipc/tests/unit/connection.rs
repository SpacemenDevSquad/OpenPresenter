use crate::connection::{Server, connect};
use crate::error::IpcError;
use crate::socket_name::SocketName;
use protocol::{ClientMessage, Command, PROTOCOL_VERSION, ServerMessage};

/// What a second copy of the operator sends the running one (ADR-0019):
/// the files to open, on its own socket.
#[test]
fn a_second_copy_hands_its_files_over() {
    let name = SocketName::for_test("hand-over");
    let server = Server::listen(&name).expect("listens");
    assert!(
        matches!(Server::listen(&name), Err(IpcError::AlreadyRunning)),
        "only one copy listens"
    );
    // The check above connected and left at once: like the running
    // operator, skip connections that send nothing.
    let waiter = std::thread::spawn(move || {
        loop {
            let (mut reader, _writer) = server.accept().expect("accepts");
            if let Some(files) = reader.read::<Vec<String>>().expect("reads") {
                return files;
            }
        }
    });
    let (_reader, mut writer) = connect(&name).expect("connects");
    let files = vec![
        "/Users/me/Sunday.opp".to_string(),
        "C:\\Songs\\Hymns.oplib".to_string(),
    ];
    writer.write(&files).expect("writes");
    assert_eq!(waiter.join().expect("joins"), files);
}

#[test]
fn messages_travel_both_ways() {
    let name = SocketName::for_test("both-ways");
    let server = Server::listen(&name).expect("listens");
    let server_thread = std::thread::spawn(move || {
        let (mut reader, mut writer) = server.accept().expect("accepts");
        let hello: ClientMessage = reader.read().expect("reads").expect("a message");
        writer
            .write(&ServerMessage::Rejected {
                reason: format!("got {hello:?}"),
                server_version: PROTOCOL_VERSION,
            })
            .expect("writes");
        let next: Option<ClientMessage> = reader.read().expect("reads");
        assert_eq!(next, Some(ClientMessage::Command(Command::Next)));
        let end: Option<ClientMessage> = reader.read().expect("reads");
        assert_eq!(end, None, "client hung up");
    });

    let (mut reader, mut writer) = connect(&name).expect("connects");
    writer
        .write(&ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client: "test".into(),
        })
        .expect("writes");
    let reply: ServerMessage = reader.read().expect("reads").expect("a message");
    assert!(matches!(reply, ServerMessage::Rejected { .. }));
    writer
        .write(&ClientMessage::Command(Command::Next))
        .expect("writes");
    drop(writer);
    drop(reader);
    server_thread.join().expect("server thread");
}

#[test]
fn a_second_server_sees_the_first() {
    let name = SocketName::for_test("second");
    let first = Server::listen(&name).expect("listens");
    assert!(matches!(
        Server::listen(&name),
        Err(IpcError::AlreadyRunning)
    ));
    drop(first);
}

#[test]
fn connecting_with_no_server_fails_at_once() {
    assert!(connect(&SocketName::for_test("nobody")).is_err());
}
