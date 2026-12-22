use crate::reference::{Reference, VerseAt, look_up, parse_reference};
use crate::test_support::sample_bible;

fn parsed(text: &str) -> Option<Reference> {
    parse_reference(text, &[])
}

fn reference(book: Option<&str>, chapter: Option<u16>, verses: Option<(u16, u16)>) -> Reference {
    Reference {
        book: book.map(str::to_owned),
        chapter,
        verses,
    }
}

#[test]
fn a_book_chapter_and_verses_are_read_in_every_form() {
    let john = Some("JHN");
    assert_eq!(parsed("John"), Some(reference(john, None, None)));
    assert_eq!(parsed("John 3"), Some(reference(john, Some(3), None)));
    assert_eq!(
        parsed("John 3:16"),
        Some(reference(john, Some(3), Some((16, 16))))
    );
    assert_eq!(
        parsed("jn 3.16–18"),
        Some(reference(john, Some(3), Some((16, 18))))
    );
    assert_eq!(
        parsed("3:16"),
        Some(reference(None, Some(3), Some((16, 16))))
    );
    assert_eq!(parsed("3"), Some(reference(None, Some(3), None)));
}

#[test]
fn numbered_books_and_long_names_are_found() {
    let book = |text| parsed(text).and_then(|found| found.book);
    assert_eq!(book("1 John 3"), Some("1JN".into()));
    assert_eq!(book("1Jn. 3:1"), Some("1JN".into()));
    assert_eq!(book("3 John"), Some("3JN".into()));
    assert_eq!(book("Song of Songs 2"), Some("SNG".into()));
    assert_eq!(book("ps 23"), Some("PSA".into()));
}

#[test]
fn the_start_of_a_name_picks_the_first_book_it_fits() {
    let book = |text| parsed(text).and_then(|found| found.book);
    assert_eq!(book("Jo 1"), Some("JOS".into()));
    assert_eq!(book("Joh 1"), Some("JHN".into()));
    assert_eq!(book("Phile"), Some("PHM".into()));
}

#[test]
fn the_translations_own_book_names_are_found() {
    let found = parse_reference("Juan 3:16", &[("JHN", "Juan")]).and_then(|found| found.book);
    assert_eq!(found, Some("JHN".into()));
}

#[test]
fn words_and_backward_ranges_are_not_references() {
    assert_eq!(parsed("living water"), None);
    assert_eq!(parsed("John 3:18-16"), None);
    assert_eq!(parsed(""), None);
}

#[test]
fn numbers_alone_are_in_the_book_shown() {
    let found = parsed("4").map(|found| found.in_book("JHN"));
    assert_eq!(found, Some(reference(Some("JHN"), Some(4), None)));
}

#[test]
fn a_reference_looks_up_its_verses() {
    let bible = sample_bible();
    let at = |book, chapter, verse| VerseAt {
        book,
        chapter,
        verse,
    };
    let john = |chapter, verses| reference(Some("JHN"), chapter, verses);
    assert_eq!(look_up(&bible, &john(None, None)).len(), 4);
    assert_eq!(
        look_up(&bible, &john(Some(3), None)),
        vec![at(1, 0, 0), at(1, 0, 1), at(1, 0, 2)]
    );
    assert_eq!(
        look_up(&bible, &john(Some(3), Some((17, 40)))),
        vec![at(1, 0, 1), at(1, 0, 2)]
    );
    assert!(look_up(&bible, &john(Some(9), None)).is_empty());
    assert!(look_up(&bible, &reference(Some("REV"), None, None)).is_empty());
    assert!(look_up(&bible, &reference(None, Some(3), None)).is_empty());
}
