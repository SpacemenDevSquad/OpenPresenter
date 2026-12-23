use crate::commands::{Command, DisplayScreen};
use crate::displays::{DisplayInfo, SplitDisplay};
use crate::events::{Event, LiveState, OutputState, Playback};
use crate::messages::{ClientMessage, ServerMessage, decode_line, encode_line};
use crate::previews::{Backdrop, BackdropStop, PreviewLook};
use crate::props::{PropPlace, PropShown};
use model::{Item, Presentation, Slide};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(message: T) {
    let line = encode_line(&message).expect("encodes");
    assert!(line.ends_with('\n'));
    assert_eq!(line.matches('\n').count(), 1, "exactly one line: {line:?}");
    assert_eq!(decode_line::<T>(&line).expect("decodes"), message);
}

#[test]
fn every_message_round_trips_on_one_line() {
    let presentation = Presentation {
        items: vec![
            Item::deck(
                "Deck",
                model::SlideSize::STANDARD,
                vec![Slide::from_text(
                    "Line one\nLine two",
                    model::SlideSize::STANDARD,
                )],
            ),
            Item::divider("Sermon", model::Color::WHITE),
        ],
    };
    round_trip(ClientMessage::Hello {
        app_version: "0.15.0-alpha".into(),
        client: "operator".into(),
    });
    for command in [
        Command::LoadPresentation {
            name: "Sunday.opp".into(),
            presentation: presentation.clone(),
        },
        Command::UpdatePresentation {
            name: "Sunday.opp".into(),
            presentation: presentation.clone(),
        },
        Command::GoToSlide { index: 3 },
        Command::Next,
        Command::Previous,
        Command::SetClear { on: true },
        Command::SetBlack { on: false },
        Command::SetDisplayBlack {
            display: "SHARP DLP PJ".into(),
            on: true,
        },
        Command::ShowProp {
            prop: 3,
            design: Box::new(model::Design::new("Logo")),
            display: None,
        },
        Command::HideProp {
            prop: 3,
            display: Some("SHARP DLP PJ".into()),
        },
        Command::HideAllProps,
        Command::SetClassText {
            class: "title".into(),
            text: "Good morning".into(),
        },
        Command::SetClassHidden {
            class: "logo".into(),
            hidden: true,
        },
        Command::SetTimerTexts {
            timers: vec![crate::TimerText {
                timer: 4,
                text: "-0:12".into(),
                overtime: true,
            }],
        },
        Command::AddDisplay {
            display: "SHARP DLP PJ".into(),
        },
        Command::ConfirmDisplay {
            display: "SHARP DLP PJ".into(),
        },
        Command::RemoveDisplay {
            display: "SHARP DLP PJ".into(),
        },
        Command::HighlightDisplay {
            display: Some("SHARP DLP PJ".into()),
        },
        Command::HighlightDisplay { display: None },
        Command::SetScreens {
            screens: vec![DisplayScreen {
                display: "SHARP DLP PJ".into(),
                screen: model::Screen {
                    hide_slide: true,
                    hide_by_class: true,
                    hidden_classes: vec!["lower third".into()],
                    ..model::Screen::new("Back")
                },
            }],
        },
        Command::MediaChanged {
            media: model::MediaId::from_hex(&"ab".repeat(16)).expect("hex"),
        },
        Command::SetDebugOverlay { on: true },
        Command::SetCcliLicense {
            number: Some(1234567),
        },
        Command::SetCcliLicense { number: None },
        Command::SetAudioOutput {
            device: Some("BuiltInSpeakerDevice".into()),
        },
        Command::SetAudioOutput { device: None },
        Command::SetOutputLevel { percent: 80 },
        Command::SetSlideLevel { percent: 40 },
        Command::SetMediaPaused { paused: true },
        Command::SeekMedia {
            position_ms: 61_250,
        },
        Command::PopOutPreview {
            display: "DELL U2720Q".into(),
            title: "Stage".into(),
        },
        Command::SetDisplaySplits {
            splits: vec![SplitDisplay {
                display: "DELL U2720Q".into(),
                split: model::DisplaySplit {
                    columns: 2,
                    rows: 2,
                    off: vec![(1, 1)],
                },
            }],
        },
        Command::SetPreviewLook {
            look: PreviewLook {
                backdrop: Backdrop {
                    angle: 135,
                    stops: vec![
                        BackdropStop {
                            color: [10, 18, 48],
                            percent: 0,
                        },
                        BackdropStop {
                            color: [52, 18, 122],
                            percent: 100,
                        },
                    ],
                },
                text: [240, 240, 245],
                muted_text: [150, 150, 160],
            },
        },
        Command::Shutdown,
    ] {
        round_trip(ClientMessage::Command(command));
    }
    round_trip(ServerMessage::Welcome {
        state: Box::new(OutputState {
            name: "Sunday.opp".into(),
            presentation: presentation.clone(),
            live: LiveState {
                slide: Some(0),
                clear: false,
                black: true,
            },
            props: vec![PropShown {
                prop: 3,
                place: PropPlace::Every {
                    except: vec!["Lobby".into()],
                },
            }],
            displays: vec![DisplayInfo {
                label: "SHARP DLP PJ".into(),
                width: 1024,
                height: 768,
                refresh_hz: Some(75),
                primary: false,
                connected: true,
                added: true,
                on_trial: false,
                has_output: true,
                capture: None,
            }],
            playback: Some(Playback {
                position_ms: 1500,
                duration_ms: Some(90_000),
                paused: false,
            }),
        }),
    });
    round_trip(ServerMessage::Rejected {
        app_version: "0.14.0-alpha".into(),
    });
    round_trip(ServerMessage::Event(Event::PlaybackChanged(Some(
        Playback {
            position_ms: 0,
            duration_ms: None,
            paused: true,
        },
    ))));
    round_trip(ServerMessage::Event(Event::PlaybackChanged(None)));
    round_trip(ServerMessage::Event(Event::PropsChanged {
        props: vec![PropShown {
            prop: 3,
            place: PropPlace::Only(vec!["SHARP DLP PJ".into()]),
        }],
    }));
    round_trip(ServerMessage::Event(Event::LiveChanged(
        LiveState::default(),
    )));
    round_trip(ServerMessage::Event(Event::PresentationChanged {
        name: String::new(),
        presentation,
    }));
}

/// The JSON shape is what a future web remote will see, so changes to it
/// should be deliberate (and bump the protocol version).
#[test]
fn json_shape_is_stable() {
    assert_eq!(
        encode_line(&ClientMessage::Command(Command::Next)).expect("encodes"),
        "{\"Command\":\"Next\"}\n"
    );
    assert_eq!(
        encode_line(&ClientMessage::Command(Command::SetBlack { on: true })).expect("encodes"),
        "{\"Command\":{\"SetBlack\":{\"on\":true}}}\n"
    );
    assert_eq!(
        encode_line(&ServerMessage::Event(Event::LiveChanged(LiveState {
            slide: Some(2),
            clear: false,
            black: false,
        })))
        .expect("encodes"),
        "{\"Event\":{\"LiveChanged\":{\"slide\":2,\"clear\":false,\"black\":false}}}\n"
    );
}

#[test]
fn garbage_is_an_error_not_a_panic() {
    assert!(decode_line::<ClientMessage>("not json").is_err());
    assert!(decode_line::<ClientMessage>("{\"Command\":\"Explode\"}").is_err());
    assert!(decode_line::<ClientMessage>("").is_err());
}
