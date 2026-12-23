use crate::controller::library::verses::passage::{passage, select, with_words};
use scripture::{Bible, Book, Chapter, Translation, Verse, VerseAt};

fn bible() -> Bible {
    let chapter = |number, verses: &[u16]| Chapter {
        number,
        verses: verses
            .iter()
            .map(|number| Verse {
                number: *number,
                text: format!("Words of verse {number}."),
            })
            .collect(),
    };
    Bible {
        translation: Translation {
            id: "TST".into(),
            name: "Test Bible".into(),
            english_name: "Test Bible".into(),
            short_name: "TST".into(),
            language: "eng".into(),
            language_name: "English".into(),
            right_to_left: false,
            website: String::new(),
            license_url: String::new(),
        },
        books: vec![Book {
            id: "JHN".into(),
            name: "Juan".into(),
            chapters: vec![chapter(3, &[35, 36]), chapter(4, &[1, 2])],
        }],
    }
}

fn at(chapter: usize, verse: usize) -> VerseAt {
    VerseAt {
        book: 0,
        chapter,
        verse,
    }
}

#[test]
fn a_click_chooses_one_row_and_shift_extends_from_the_first() {
    assert_eq!(select(None, 3, false), (3, 3));
    assert_eq!(select(None, 3, true), (3, 3));
    assert_eq!(select(Some((3, 3)), 6, true), (3, 6));
    assert_eq!(select(Some((3, 6)), 1, true), (3, 1));
    assert_eq!(select(Some((3, 6)), 1, false), (1, 1));
}

#[test]
fn the_title_names_the_verses_and_the_translation() {
    let bible = bible();
    let title = |verses: &[VerseAt]| passage(&bible, verses).map(|found| found.title);
    assert_eq!(title(&[at(0, 0)]), Some("Juan 3:35 (TST)".into()));
    assert_eq!(
        title(&[at(0, 0), at(0, 1)]),
        Some("Juan 3:35–36 (TST)".into())
    );
    assert_eq!(
        title(&[at(0, 1), at(1, 0), at(1, 1)]),
        Some("Juan 3:36–4:2 (TST)".into())
    );
    assert_eq!(title(&[]), None);
}

#[test]
fn a_new_chapter_is_numbered_with_its_chapter() {
    let bible = bible();
    let found = passage(&bible, &[at(0, 1), at(1, 0), at(1, 1)]).expect("verses");
    let numbers: Vec<&str> = found
        .verses
        .iter()
        .map(|verse| verse.number.as_str())
        .collect();
    assert_eq!(numbers, ["36", "4:1", "2"]);
    assert_eq!(found.verses[1].text, "Words of verse 1.");
    assert!(found.notice.contains("Test Bible"));
}

#[test]
fn verses_with_no_words_are_left_out() {
    // A translation that keeps John 5:4 as an empty verse.
    let mut bible = bible();
    bible.books[0].chapters[1].verses[0].text = " ".into();
    let looked_up = scripture::look_up(
        &bible,
        &scripture::Reference {
            book: Some("JHN".into()),
            chapter: None,
            verses: None,
        },
    );
    assert_eq!(looked_up.len(), 4);
    assert_eq!(
        with_words(&bible, looked_up),
        [at(0, 0), at(0, 1), at(1, 1)]
    );
}
