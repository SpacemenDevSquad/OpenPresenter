use super::{Playlist, PlaylistItem, PlaylistOffer, PlaylistSource, offer, piece, read};
use std::sync::Arc;

/// Every item reads as its own name.
struct Echo;

impl PlaylistSource for Echo {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        Some(name.as_bytes().to_vec())
    }
}

fn playlist() -> Playlist {
    Playlist {
        id: "abc".into(),
        name: "Sunday.opp".into(),
        fingerprint: "f".into(),
        ccli_license: Some(7),
        data: Arc::from(&b"slides"[..]),
        items: vec![PlaylistItem {
            name: "image/1".into(),
            size: 7,
        }],
        source: Arc::new(Echo),
    }
}

#[tokio::test]
async fn only_the_offered_pieces_are_read() {
    let playlist = playlist();
    assert_eq!(
        read(&playlist, "playlist").await.as_deref(),
        Some(&b"slides"[..])
    );
    assert_eq!(
        read(&playlist, "image/1").await.as_deref(),
        Some(&b"image/1"[..])
    );
    // Any other picture in the library isn't the remote's to ask for.
    assert_eq!(read(&playlist, "image/2").await, None);
}

#[test]
fn a_piece_carries_its_name_before_its_bytes() {
    let plain = piece("font/9", b"\x01\x02").expect("a short name");
    assert_eq!(plain[0], 0, "not JSON, which starts with {{");
    assert_eq!(u16::from_be_bytes([plain[1], plain[2]]), 6);
    assert_eq!(&plain[3..9], b"font/9");
    assert_eq!(&plain[9..], b"\x01\x02");
}

#[test]
fn the_offer_lists_the_pieces_and_their_sizes() {
    let offered = serde_json::to_value(offer(&PlaylistOffer::Saved(playlist()))).expect("writes");
    assert_eq!(offered["type"], "playlist");
    assert_eq!(offered["playlist"]["id"], "abc");
    assert_eq!(offered["playlist"]["name"], "Sunday.opp");
    assert_eq!(offered["playlist"]["size"], 6);
    assert_eq!(offered["playlist"]["ccli_license"], 7);
    assert_eq!(offered["playlist"]["items"][0]["name"], "image/1");
    assert_eq!(offered["playlist"]["items"][0]["size"], 7);
    assert_eq!(offered["unsaved"], false);
    let none = serde_json::to_value(offer(&PlaylistOffer::Nothing)).expect("writes");
    assert_eq!(none["playlist"], serde_json::Value::Null);
    assert_eq!(none["unsaved"], false);
    let unsaved = serde_json::to_value(offer(&PlaylistOffer::Unsaved)).expect("writes");
    assert_eq!(unsaved["playlist"], serde_json::Value::Null);
    assert_eq!(unsaved["unsaved"], true);
}

#[test]
fn controllers_are_offered_the_playlist_and_fetch_its_pieces() {
    let server = crate::Server::start(
        0,
        std::env::temp_dir().join(format!("openpresenter-playlist-{}", std::process::id())),
        false,
        crate::Identity::generate().expect("a signing key"),
        crate::RemoteSettings {
            allow_controller: true,
            ..crate::RemoteSettings::default()
        },
        [("tablet".to_string(), "Tablet".to_string())],
        |_| {},
    )
    .expect("starts");
    let (mut tablet, _) = crate::test_remote::Remote::with_options(server.port());
    tablet.say(r#"{"type":"sign_in","secret":"tablet"}"#);
    let [.., live, _, _, _, offered] = tablet.hear_controls();
    assert_eq!(live["playlist"], serde_json::Value::Null);
    assert_eq!(offered["playlist"], serde_json::Value::Null, "none open");

    let open = || Playlist {
        id: "abc".into(),
        name: "Sunday.opp".into(),
        fingerprint: "f".into(),
        ccli_license: None,
        data: Arc::from(&b"slides"[..]),
        items: vec![PlaylistItem {
            name: "image/1".into(),
            size: 7,
        }],
        source: Arc::new(Echo),
    };
    server.set_playlist(PlaylistOffer::Saved(open()));
    assert_eq!(tablet.hear()["playlist"]["id"], "abc");
    // The same again isn't offered again: the next message is the piece.
    server.set_playlist(PlaylistOffer::Saved(open()));
    tablet.send(r#"{"type":"fetch","names":["playlist","image/1","image/2"]}"#);
    assert_eq!(
        tablet.hear_piece(),
        Ok(("playlist".into(), b"slides".to_vec()))
    );
    assert_eq!(
        tablet.hear_piece(),
        Ok(("image/1".into(), b"image/1".to_vec()))
    );
    let missing = tablet.hear_piece().expect_err("not offered");
    assert_eq!(
        (&missing["type"], &missing["name"]),
        (&"missing".into(), &"image/2".into())
    );
    // Saved as another file: the same slides, but a new name to show.
    server.set_playlist(PlaylistOffer::Saved(Playlist {
        name: "Evening.opp".into(),
        ..open()
    }));
    assert_eq!(tablet.hear()["playlist"]["name"], "Evening.opp");

    server.set_controls(crate::Controls {
        live: crate::LiveSlide {
            playlist: Some("abc".into()),
            slide: Some(4),
        },
        ..crate::Controls::default()
    });
    let live = tablet.hear();
    assert_eq!((&live["type"], &live["slide"]), (&"live".into(), &4.into()));
    server.set_playlist(PlaylistOffer::Unsaved);
    assert_eq!(tablet.hear()["unsaved"], true);
    server.set_playlist(PlaylistOffer::Nothing);
    let nothing = tablet.hear();
    assert_eq!(
        (&nothing["playlist"], &nothing["unsaved"]),
        (&serde_json::Value::Null, &false.into())
    );
}
