//! # OpenPresenter protocol
//!
//! The one shared language spoken between OpenPresenter processes.
//!
//! The operator app and the output engine run as **separate processes** and
//! talk only through the types defined here: [`Command`]s go to the output
//! engine ("go to slide 4", "black"), and [`Event`]s come back ("the live
//! slide changed", "a display was connected"). A future network remote will
//! speak this same protocol, so every command must make sense coming from
//! another device. See ADR-0005.
//!
//! ## On the wire
//!
//! One JSON message per line ([`encode_line`], [`decode_line`]).
//!
//! 1. The client sends [`ClientMessage::Hello`] with its [`PROTOCOL_VERSION`].
//! 2. The output answers [`ServerMessage::Welcome`] with the full current
//!    state, or [`ServerMessage::Rejected`] if the versions differ.
//! 3. The client sends [`ClientMessage::Command`]s. Every client receives
//!    every [`ServerMessage::Event`].
//!
//! Commands set state rather than toggle it (`SetBlack { on: true }`, not
//! "toggle black"), so a remote that repeats a message can't flip things
//! back by accident.
//!
//! ## Boundaries
//!
//! - Depends on `model` for slide data.
//! - No I/O, no transport code. The socket lives in `crates/ipc`.
//! - **Every change to a message bumps [`PROTOCOL_VERSION`]** once a
//!   version has been released.
//!
//! ## Versions
//!
//! - 1: Phase 3 (v0.3.0).
//! - 2: Phase 4. Slides are made of styled text boxes, and a presentation
//!   has a slide size (ADR-0009). The display commands save to the local
//!   database instead of `displays.toml` (ADR-0008).
//! - 3: Phase 5. Slides carry an optional section label (ADR-0015).
//! - 4: Phase 6. Decks carry song details: author, copyright and CCLI
//!   number (ADR-0016).
//! - 5: Phase 6. Text boxes carry styled parts and a vertical alignment
//!   (ADR-0017); slides can be disabled (ADR-0019).
//! - 6: Phase 8. Slides can show pictures, named by their fingerprint; the
//!   pictures themselves are read from the shared database (ADR-0023).
//! - 7: Phase 8. Slides can show circles (ellipses).
//! - 8: Phase 8. Text boxes can be a theme's import box (ADR-0026).
//! - 9: Phase 8. Autosize can have a smallest and largest size (ADR-0028).
//! - 10: Phase 8. Screens per display ([`Command::SetScreens`]), elements
//!   with class names and text boxes showing another slide's text
//!   (ADR-0035).
//! - 11: Phase 8. A screen can override the fade time (ADR-0036).
//! - 12: Phase 9. Slides can show videos, named by fingerprint; the files
//!   are in the shared media folder (ADR-0037).
//! - 13: Phase 9. [`Command::MediaChanged`]: a video finished converting
//!   (ADR-0039).
//! - 14: Phase 9. [`Command::SetDebugOverlay`] (ADR-0040).
//! - 15: Phase 9. Videos have a brightness (ADR-0041).
//! - 16: Phase 9. Videos have a start and an end (ADR-0042).
//! - 17: Phase 9. Videos have skips (ADR-0044).
//! - 18: Phase 9. Videos have a volume (ADR-0045).
//! - 19: Phase 9. [`Command::SetAudioOutput`] (ADR-0046).
//! - 20: Phase 9. Sounds on slides (`model::Element::Audio`, ADR-0055).
//! - 21: Phase 10. Elements can be turned (`model::Frame::rotation`,
//!   ADR-0060).
//! - 22: Phase 10. Triangles, stars and hearts (`model::Element::Shape`,
//!   ADR-0061).
//! - 23: Phase 10. Elements can be hidden (`hidden`, ADR-0063).
//! - 24: Phase 11. [`Command::SetDisplayBlack`], for macros (ADR-0068).
//! - 25: Phase 11. Props on screen: [`Command::ShowProp`],
//!   [`Command::HideProp`] and [`Command::HideAllProps`] (ADR-0069).
//! - 26: Phase 11. [`Command::SetClassText`] and
//!   [`Command::SetClassHidden`] (ADR-0070).
//! - 27: Phase 11. [`Event::PropsChanged`] and [`OutputState::props`]:
//!   which props are on screen, for macros' conditions (ADR-0071).
//! - 28: Phase 11. Screens choose which kinds of the slide's elements Hide
//!   slide content leaves out (`model::Design::hidden_kinds`, ADR-0072).
//! - 29: Phase 11. Slides can show a camera (`model::Element::LiveInput`,
//!   ADR-0073).
//! - 30: Phase 11. A live input is a camera, a sound input or a display
//!   (`model::LiveInputBox`, ADR-0076).
//! - 31: Phase 11. Pictures, videos and live pictures can be cropped
//!   (`model::Crop`, ADR-0077).
//! - 32: Phase 11. [`DisplayInfo::capture`], for the editor's preview of
//!   a display capture (ADR-0079).
//! - 33: Phase 11. [`Command::SetOutputLevel`]: Audio Output's volume
//!   (ADR-0080).
//! - 34: Phase 11. [`Command::SetSlideLevel`], and macro blocks that set
//!   volumes (`model::Block::SetOutputVolume` and the others, ADR-0081).

use model::Presentation;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// How long a display added with [`Command::AddDisplay`] stays without
/// being confirmed before the output engine removes it again.
pub const DISPLAY_TRIAL_SECONDS: u64 = 15;

/// Version of this protocol. Both sides must match exactly. Bump it on any
/// change to a message type (including `model` types sent inside them).
pub const PROTOCOL_VERSION: u32 = 34;

/// Messages from a client (the operator, later a remote) to the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Must be the first message on a connection.
    Hello {
        /// The client's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// Who is connecting, for logs (for example "operator").
        client: String,
    },
    /// Something to do. Only valid after a [`ServerMessage::Welcome`].
    Command(Command),
}

/// Things a client can ask the output engine to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Replace the presentation. Nothing goes live until a slide is chosen.
    LoadPresentation {
        /// Name to show for it, such as the file name.
        name: String,
        /// The presentation.
        presentation: Presentation,
    },
    /// Replace the presentation with an edited version of the same one (for
    /// example after importing more slides). The live slide stays up if it
    /// still exists, so the projector doesn't flicker.
    UpdatePresentation {
        /// Name to show for it, such as the file name.
        name: String,
        /// The edited presentation.
        presentation: Presentation,
    },
    /// Show a slide, counting across all items in running order. Also turns
    /// clear and black off. Out-of-range indexes are ignored.
    GoToSlide {
        /// Slide number, starting at 0.
        index: usize,
    },
    /// Show the next slide (the first one if none is live yet). Also turns
    /// clear and black off.
    Next,
    /// Show the previous slide. Also turns clear and black off.
    Previous,
    /// Hide (or bring back) the slide text.
    SetClear {
        /// True to clear.
        on: bool,
    },
    /// Black out (or bring back) every output. Clears any one display's
    /// own black ([`Command::SetDisplayBlack`]).
    SetBlack {
        /// True for black.
        on: bool,
    },
    /// Black out (or bring back) one display only (ADR-0068), whatever the
    /// others show. Moving to a slide brings it back, as with
    /// [`Command::SetBlack`].
    SetDisplayBlack {
        /// Display label, as in [`DisplayInfo::label`].
        display: String,
        /// True for black.
        on: bool,
    },
    /// Lays a prop over whatever shows (ADR-0069), on one display or on
    /// every display (`display` `None`, displays added later included). It
    /// fades on over its own fade time and stays, through slide changes,
    /// until taken off; a blacked-out display hides it. Sent whole, as the
    /// output engine doesn't open the library; sending it again with an
    /// edited design updates it.
    ShowProp {
        /// Which prop (its id in the library).
        prop: i64,
        /// The prop.
        design: Box<model::Design>,
        /// Display label, as in [`DisplayInfo::label`]; `None` for every
        /// display.
        display: Option<String>,
    },
    /// Takes a prop off one display, or off every display (`None`), fading
    /// out over its fade time.
    HideProp {
        /// Which prop.
        prop: i64,
        /// Display label; `None` for every display.
        display: Option<String>,
    },
    /// Takes every prop off every display.
    HideAllProps,
    /// Screens' text boxes of class `class` show `text` instead of their
    /// own (ADR-0070). Not saved: gone when the output engine restarts.
    SetClassText {
        /// The class name (as set in the Overlays tab).
        class: String,
        /// What they show.
        text: String,
    },
    /// Hides (or shows again) screens' elements of class `class`
    /// (ADR-0070). Not saved: gone when the output engine restarts.
    SetClassHidden {
        /// The class name.
        class: String,
        /// True to hide.
        hidden: bool,
    },
    /// Start showing the output on a display, **on trial**: unless
    /// [`Command::ConfirmDisplay`] arrives within [`DISPLAY_TRIAL_SECONDS`],
    /// the output engine removes it again by itself. This way a display
    /// that covers the operator's own screen can't lock anyone out
    /// (ADR-0007). Not saved until confirmed.
    AddDisplay {
        /// Display label, as in [`DisplayInfo::label`].
        display: String,
    },
    /// Keep a display added with [`Command::AddDisplay`]. Saved in the
    /// output engine's local database (ADR-0008).
    ConfirmDisplay {
        /// Display label.
        display: String,
    },
    /// Stop showing the output on a display (confirmed or on trial). Saved.
    RemoveDisplay {
        /// Display label.
        display: String,
    },
    /// Draw a red ring along the edges of a display, so the user can see
    /// which one they're choosing, or remove the ring with `None`.
    HighlightDisplay {
        /// Display label, or `None` for no ring.
        display: Option<String>,
    },
    /// The screen each display uses (ADR-0035): displays not listed show
    /// the default look. Replaces the previous list. The operator sends it
    /// after connecting and whenever a screen or a display's choice
    /// changes. Pictures on screens are read from the shared database, as
    /// for slides.
    SetScreens {
        /// Each display that has a screen, by display label.
        screens: Vec<DisplayScreen>,
    },
    /// A video's file changed (ADR-0039): it finished converting, so slides
    /// showing it now play the converted file. The output engine reads the
    /// video's new file from the database and draws again.
    MediaChanged {
        /// The video.
        media: model::MediaId,
    },
    /// Shows or hides the frame-time overlay (draw time and frames per
    /// second) in a corner of every output window (Settings → Debug,
    /// ADR-0040), as `--debug` does.
    SetDebugOverlay {
        /// Shown.
        on: bool,
    },
    /// The sound device slides play their sound through (Settings → Audio
    /// → Audio Output, ADR-0046). Sent after connecting and whenever it
    /// changes; a playing video moves to it at once.
    SetAudioOutput {
        /// The device's id as GStreamer's device monitor gives it (on
        /// macOS its Core Audio unique id), or `None` for the computer's
        /// default output. A device that isn't plugged in plays nothing
        /// until it is.
        device: Option<String>,
    },
    /// How loud everything the output engine plays is (Settings → Audio →
    /// Audio Output's volume, ADR-0080): `percent` of each sound's own
    /// volume, 100 (the default) as it is. Sent after connecting and
    /// whenever it changes.
    SetOutputLevel {
        /// From 0 (silent) to 100.
        percent: u32,
    },
    /// How loud the live slide's sound is (a macro's "set this slide's
    /// volume", ADR-0081): `percent` of its videos', sounds' and live
    /// sound inputs' own volumes, until another slide goes live (then 100
    /// again). Never saved.
    SetSlideLevel {
        /// From 0 (silent) to 100.
        percent: u32,
    },
    /// Close the output engine. Sent when the operator quits normally.
    Shutdown,
}

/// A display and the screen it uses (ADR-0035).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayScreen {
    /// The display's label (see [`DisplayInfo::label`]).
    pub display: String,
    /// The screen.
    pub screen: model::Screen,
}

/// Messages from the output engine to clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Reply to [`ClientMessage::Hello`]: versions match, here's the state.
    Welcome {
        /// The output's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// Everything the client needs to show the current state.
        state: Box<OutputState>,
    },
    /// Reply to [`ClientMessage::Hello`]: versions differ. The connection
    /// closes after this.
    Rejected {
        /// Why, for showing to the user.
        reason: String,
        /// The output's [`PROTOCOL_VERSION`].
        server_version: u32,
    },
    /// Something changed. Sent to every client.
    Event(Event),
}

/// Changes reported by the output engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// A presentation was loaded.
    PresentationChanged {
        /// Its name.
        name: String,
        /// The presentation.
        presentation: Presentation,
    },
    /// The live slide, clear or black changed.
    LiveChanged(LiveState),
    /// The props on screen changed (ADR-0071): every prop put on screen,
    /// and where it shows.
    PropsChanged {
        /// The props.
        props: Vec<PropShown>,
    },
    /// Displays were connected, disconnected or (un)assigned.
    DisplaysChanged {
        /// Every connected display, then assigned ones that aren't connected.
        displays: Vec<DisplayInfo>,
    },
}

/// Everything the output engine knows, sent in [`ServerMessage::Welcome`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OutputState {
    /// Name of the loaded presentation (empty if none).
    pub name: String,
    /// The loaded presentation (empty if none).
    pub presentation: Presentation,
    /// What is live.
    pub live: LiveState,
    /// The displays.
    pub displays: Vec<DisplayInfo>,
    /// The props put on screen (ADR-0071).
    #[serde(default)]
    pub props: Vec<PropShown>,
}

/// Where a prop shows (ADR-0069, ADR-0071).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropPlace {
    /// On every display except these (by label).
    Every {
        /// The displays it was taken off.
        except: Vec<String>,
    },
    /// On these displays only (none: off screen).
    Only(Vec<String>),
}

impl PropPlace {
    /// Whether it shows on display `label` (blacking out aside).
    pub fn on(&self, label: &str) -> bool {
        match self {
            Self::Every { except } => !except.iter().any(|known| known == label),
            Self::Only(displays) => displays.iter().any(|known| known == label),
        }
    }
}

/// A prop put on screen, and where it shows (ADR-0071).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropShown {
    /// Its id in the library.
    pub prop: i64,
    /// Where it shows.
    pub place: PropPlace,
}

/// What is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LiveState {
    /// The live slide (across all items), or `None` if none chosen yet.
    pub slide: Option<usize>,
    /// The slide text is hidden.
    pub clear: bool,
    /// Every output is black.
    pub black: bool,
}

impl LiveState {
    /// The slide the audience actually sees, if any.
    pub fn visible_slide(&self) -> Option<usize> {
        if self.clear || self.black {
            None
        } else {
            self.slide
        }
    }
}

/// One display, as the output engine sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayInfo {
    /// Unique name, used to assign it (see ADR-0004).
    pub label: String,
    /// Width in pixels (0 if not connected).
    pub width: u32,
    /// Height in pixels (0 if not connected).
    pub height: u32,
    /// Refresh rate in Hz, if known.
    pub refresh_hz: Option<u32>,
    /// The OS's main display.
    pub primary: bool,
    /// Connected right now.
    pub connected: bool,
    /// Added: the output shows on it whenever it's connected.
    pub added: bool,
    /// Added on trial and not confirmed yet (see [`Command::AddDisplay`]).
    pub on_trial: bool,
    /// An output window is open on it right now.
    pub has_output: bool,
    /// How this computer's display capture finds it (ADR-0079), for the
    /// editor's preview of a display capture; `None` if it isn't
    /// connected (or can't be captured).
    #[serde(default)]
    pub capture: Option<CaptureSpot>,
}

/// Where a connected display is for display capture (ADR-0079): what each
/// system's capture source finds it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSpot {
    /// Its place in AppKit's screen list (macOS), its `HMONITOR`
    /// (Windows), or 0 (Linux).
    pub index: u64,
    /// Left edge, in physical pixels (Linux under X11).
    pub x: i32,
    /// Top edge, in physical pixels.
    pub y: i32,
    /// Width, in physical pixels.
    pub width: u32,
    /// Height, in physical pixels.
    pub height: u32,
}

/// A message that couldn't be encoded or decoded.
#[derive(Debug, thiserror::Error)]
#[error("invalid protocol message: {0}")]
pub struct ProtocolError(#[from] serde_json::Error);

/// Encodes a message as one line of JSON, ending in `\n`. JSON escapes line
/// breaks inside strings, so a message never spans two lines.
pub fn encode_line<T: Serialize>(message: &T) -> Result<String, ProtocolError> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// Decodes one line of JSON (with or without its line break).
pub fn decode_line<T: DeserializeOwned>(line: &str) -> Result<T, ProtocolError> {
    Ok(serde_json::from_str(line.trim_end_matches(['\r', '\n']))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Item, Slide};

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
            protocol_version: PROTOCOL_VERSION,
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
                        ..model::Screen::new("Back")
                    },
                }],
            },
            Command::MediaChanged {
                media: model::MediaId::from_hex(&"ab".repeat(16)).expect("hex"),
            },
            Command::SetDebugOverlay { on: true },
            Command::SetAudioOutput {
                device: Some("BuiltInSpeakerDevice".into()),
            },
            Command::SetAudioOutput { device: None },
            Command::SetOutputLevel { percent: 80 },
            Command::SetSlideLevel { percent: 40 },
            Command::Shutdown,
        ] {
            round_trip(ClientMessage::Command(command));
        }
        round_trip(ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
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
            }),
        });
        round_trip(ServerMessage::Rejected {
            reason: "version".into(),
            server_version: 2,
        });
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
    fn visible_slide_respects_clear_and_black() {
        let live = LiveState {
            slide: Some(1),
            clear: false,
            black: false,
        };
        assert_eq!(live.visible_slide(), Some(1));
        assert_eq!(
            LiveState {
                clear: true,
                ..live
            }
            .visible_slide(),
            None
        );
        assert_eq!(
            LiveState {
                black: true,
                ..live
            }
            .visible_slide(),
            None
        );
        assert_eq!(LiveState::default().visible_slide(), None);
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(decode_line::<ClientMessage>("not json").is_err());
        assert!(decode_line::<ClientMessage>("{\"Command\":\"Explode\"}").is_err());
        assert!(decode_line::<ClientMessage>("").is_err());
    }
}
