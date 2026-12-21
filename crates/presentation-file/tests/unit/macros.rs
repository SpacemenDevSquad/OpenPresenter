use super::{decode_macro, encode_macro};
use crate::decks::decode_deck;
use crate::error::FileError;
use model::{Block, BlockStack, Macro, MacroSymbol, TextValue};
use std::path::Path;

fn sample_macro() -> Macro {
    Macro {
        name: "Walk-in".into(),
        symbol: MacroSymbol::Bell,
        stacks: vec![BlockStack {
            x: 40,
            y: 20,
            blocks: vec![
                Block::WhenMacroRuns,
                Block::SetClassText {
                    class: "Welcome".into(),
                    text: TextValue::Join {
                        join: Box::new((
                            "Doors open in ".into(),
                            TextValue::Timer {
                                timer: "Walk-in".into(),
                            },
                        )),
                    },
                },
                Block::ShowProp { prop: Some(3) },
            ],
        }],
        pinned: true,
        hotkey: Some("F5".into()),
    }
}

#[test]
fn a_macro_round_trips_without_its_pin_and_hotkey() {
    let bytes = encode_macro(&sample_macro()).expect("encodes");
    assert_eq!(&bytes[..8], b"OPENPMAC");
    let read = decode_macro(&bytes).expect("decodes");
    assert_eq!(
        read,
        Macro {
            pinned: false,
            hotkey: None,
            ..sample_macro()
        }
    );
    assert!(matches!(decode_deck(&bytes), Err(FileError::NotADeck)));
    assert!(matches!(
        decode_macro(b"OPENPDCK"),
        Err(FileError::NotAMacro)
    ));
}

/// Macro files exported by 1.0 must import in every later version.
#[test]
fn opens_the_version_3_macro_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/walk-in-v3.opm");
    let bytes = std::fs::read(path).expect("fixture is committed");
    assert_eq!(
        decode_macro(&bytes).expect("decodes").stacks,
        sample_macro().stacks
    );
}

#[test]
#[ignore = "writes tests/fixtures; run by hand for a new format version"]
fn write_version_3_macro_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/walk-in-v3.opm");
    assert!(!path.exists(), "fixtures must never be overwritten");
    std::fs::write(path, encode_macro(&sample_macro()).expect("encodes")).expect("writes");
}
