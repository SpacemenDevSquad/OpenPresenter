use super::{CLOSING_TIME, wait_until_closed};
use std::time::{Duration, Instant};

#[test]
fn a_new_copy_waits_until_the_old_one_is_gone() {
    let socket = ipc::SocketName::for_test("restart");
    let started = Instant::now();
    assert!(wait_until_closed(&socket), "nothing is open");
    assert!(started.elapsed() < CLOSING_TIME / 10);

    let server = ipc::Server::listen(&socket).expect("listens");
    let open = std::thread::spawn(move || {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(300) {
            let _ = server.accept();
        }
    });
    let started = Instant::now();
    assert!(wait_until_closed(&socket));
    assert!(started.elapsed() >= Duration::from_millis(200));
    open.join().expect("closes");
}
