//! A small made-up Bible for the reference and search tests.

use crate::bible::{Bible, Book, Chapter, Translation, Verse};

/// Genesis 1 (three verses), John 3 (verses 16 to 18) and John 4 (one).
pub(crate) fn sample_bible() -> Bible {
    let chapter = |number, verses: &[(u16, &str)]| Chapter {
        number,
        verses: verses
            .iter()
            .map(|(number, text)| Verse {
                number: *number,
                text: (*text).to_owned(),
            })
            .collect(),
    };
    Bible {
        translation: Translation {
            id: "TST".into(),
            name: "Test".into(),
            english_name: "Test".into(),
            short_name: "TST".into(),
            language: "eng".into(),
            language_name: "English".into(),
            right_to_left: false,
            website: String::new(),
            license_url: String::new(),
        },
        books: vec![
            Book {
                id: "GEN".into(),
                name: "Genesis".into(),
                chapters: vec![chapter(
                    1,
                    &[
                        (1, "In the start, the lamp was lit."),
                        (2, "The lamp was bright; the room was warm."),
                        (3, "Warm was the room, and bright."),
                    ],
                )],
            },
            Book {
                id: "JHN".into(),
                name: "Juan".into(),
                chapters: vec![
                    chapter(
                        3,
                        &[
                            (16, "A river ran by the hill."),
                            (17, "The hill's river was cold."),
                            (18, "Cold, cold river."),
                        ],
                    ),
                    chapter(4, &[(1, "A new day came.")]),
                ],
            },
        ],
    }
}
