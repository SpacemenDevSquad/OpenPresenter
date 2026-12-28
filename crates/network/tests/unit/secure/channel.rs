use super::*;

const ONE: [u8; 32] = [1; 32];
const TWO: [u8; 32] = [2; 32];

/// OpenPresenter's end and the device's.
fn ends() -> (Channel, Channel) {
    (Channel::new(&ONE, &TWO), Channel::new(&TWO, &ONE))
}

#[test]
fn messages_open_at_the_other_end_in_order() {
    let (mut server, mut device) = ends();
    let first = device.seal(b"pair");
    let second = device.seal(b"pair");
    assert_ne!(first, second, "the same words seal differently each time");
    assert!(!first.windows(4).any(|window| window == b"pair"));
    assert_eq!(server.open(&first).as_deref(), Some(&b"pair"[..]));
    assert_eq!(server.open(&second).as_deref(), Some(&b"pair"[..]));
    let answer = server.seal(b"paired");
    assert_eq!(device.open(&answer).as_deref(), Some(&b"paired"[..]));
}

#[test]
fn changed_replayed_or_skipped_messages_do_not_open() {
    let (mut server, mut device) = ends();
    let mut changed = device.seal(b"next");
    changed[0] ^= 1;
    assert_eq!(server.open(&changed), None);

    let (mut server, mut device) = ends();
    let first = device.seal(b"next");
    assert!(server.open(&first).is_some());
    assert_eq!(server.open(&first), None, "replayed");

    let (mut server, mut device) = ends();
    let _skipped = device.seal(b"next");
    let second = device.seal(b"next");
    assert_eq!(server.open(&second), None);
}

#[test]
fn a_message_sealed_with_another_key_does_not_open() {
    let mut stranger = Channel::new(&[3; 32], &ONE);
    let (mut server, _device) = ends();
    assert_eq!(server.open(&stranger.seal(b"next")), None);
}
