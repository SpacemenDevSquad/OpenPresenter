use crate::connection::{Server, connect};
use crate::socket_name::SocketName;
use protocol::{ClientMessage, Command};

#[test]
fn large_presentations_fit_in_one_message() {
    let name = SocketName::for_test("large");
    let server = Server::listen(&name).expect("listens");
    let text = "A line of lyrics that repeats\n".repeat(20_000);
    let presentation = model::Presentation {
        items: vec![model::Item::deck(
            "Big",
            model::SlideSize::default(),
            vec![model::Slide::from_text(text, model::SlideSize::default())],
        )],
    };
    let expected = presentation.clone();
    let server_thread = std::thread::spawn(move || {
        let (mut reader, _writer) = server.accept().expect("accepts");
        let message: ClientMessage = reader.read().expect("reads").expect("a message");
        assert_eq!(
            message,
            ClientMessage::Command(Command::LoadPresentation {
                name: "big".into(),
                presentation: expected,
            })
        );
    });
    let (_reader, mut writer) = connect(&name).expect("connects");
    writer
        .write(&ClientMessage::Command(Command::LoadPresentation {
            name: "big".into(),
            presentation,
        }))
        .expect("writes");
    server_thread.join().expect("server thread");
}
