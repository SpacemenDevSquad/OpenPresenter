//! What the tests beside it share.

use crate::proto;
use model::{Item, Slide};
use std::path::PathBuf;

pub(crate) fn uuid(id: &str) -> Option<proto::Uuid> {
    Some(proto::Uuid { string: id.into() })
}

pub(crate) fn rtf(text: &str) -> Vec<u8> {
    let body = text.replace('\n', "\\\n");
    format!(
        "{{\\rtf1\\ansi\\ansicpg1252\\cocoartf2580{{\\fonttbl\\f0\\fswiss Helvetica;}}\\f0\\fs120 {body}}}"
    )
    .into_bytes()
}

fn text_action(text: &str) -> proto::Action {
    proto::Action {
        media: None,
        slide: Some(proto::SlideType {
            presentation: Some(proto::slide::PresentationSlide {
                base_slide: Some(proto::slide::Slide {
                    elements: vec![proto::slide::SlideElement {
                        element: Some(proto::slide::GraphicsElement {
                            name: "Lyrics".into(),
                            text: Some(proto::text::Text {
                                rtf_data: rtf(text),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                    }],
                    ..Default::default()
                }),
            }),
        }),
    }
}

pub(crate) fn cue(id: &str, text: &str) -> proto::Cue {
    proto::Cue {
        uuid: uuid(id),
        name: String::new(),
        actions: vec![text_action(text)],
        is_enabled: true,
    }
}

pub(crate) fn group(
    id: &str,
    name: &str,
    cues: &[&str],
    color: (f32, f32, f32),
) -> proto::CueGroup {
    proto::CueGroup {
        group: Some(proto::Group {
            uuid: uuid(id),
            name: name.into(),
            color: Some(proto::Color {
                red: color.0,
                green: color.1,
                blue: color.2,
                alpha: 1.0,
            }),
        }),
        cue_identifiers: cues
            .iter()
            .map(|cue| proto::Uuid {
                string: (*cue).into(),
            })
            .collect(),
    }
}

pub(crate) fn arrangement(id: &str, groups: &[&str]) -> proto::Arrangement {
    proto::Arrangement {
        uuid: uuid(id),
        name: id.into(),
        group_identifiers: groups
            .iter()
            .map(|group| proto::Uuid {
                string: (*group).into(),
            })
            .collect(),
    }
}

/// "Amazing Grace": verse 1 (two slides), chorus (one), verse 2 (one); the
/// arrangement "sung" is V1 C V2 C.
pub(crate) fn amazing_grace() -> proto::Presentation {
    proto::Presentation {
        name: "Amazing Grace".into(),
        selected_arrangement: uuid("sung"),
        arrangements: vec![
            arrangement("plain", &["v1", "v2"]),
            arrangement("sung", &["v1", "c", "v2", "c"]),
        ],
        cue_groups: vec![
            group("v1", "Verse 1", &["a", "b"], (0.0, 0.5, 0.0)),
            group("c", "Chorus", &["c1"], (1.0, 0.0, 0.0)),
            group("v2", "Verse 2", &["d"], (0.0, 0.0, 1.0)),
        ],
        cues: vec![
            cue(
                "a",
                "Amazing grace! How sweet the sound\nThat saved a wretch like me!",
            ),
            cue(
                "b",
                "I once was lost, but now am found;\nWas blind, but now I see.",
            ),
            cue("c1", "Chorus line"),
            cue("d", "'Twas grace that taught my heart to fear"),
        ],
        ccli: Some(proto::Ccli {
            author: "John Newton".into(),
            artist_credits: String::new(),
            publisher: "Public Domain".into(),
            copyright_year: 1779,
            song_number: 22025,
        }),
    }
}

pub(crate) fn texts(item: &Item) -> Vec<String> {
    item.slides.iter().map(Slide::text).collect()
}

pub(crate) fn labels(item: &Item) -> Vec<String> {
    item.slides
        .iter()
        .map(|slide| {
            slide
                .label
                .as_ref()
                .map(|label| label.name.clone())
                .unwrap_or_default()
        })
        .collect()
}

pub(crate) fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-import-propresenter-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("creates a folder");
    folder
}
