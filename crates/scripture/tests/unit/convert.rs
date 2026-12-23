use crate::convert::convert;

const SERVED: &[u8] = include_bytes!("../fixtures/complete.simple.json");

#[test]
fn only_the_verses_words_are_kept() {
    let bible = convert(SERVED).expect("converts");
    assert_eq!(bible.translation.id, "TST");
    assert_eq!(bible.translation.short_name, "TST");
    assert_eq!(bible.translation.language_name, "English");
    assert!(!bible.translation.right_to_left);
    let books: Vec<&str> = bible.books.iter().map(|book| book.id.as_str()).collect();
    assert_eq!(books, ["GEN", "JHN"]);
    let genesis = &bible.books[0];
    assert_eq!(genesis.chapters.len(), 2);
    let first: Vec<(u16, &str)> = genesis.chapters[0]
        .verses
        .iter()
        .map(|verse| (verse.number, verse.text.as_str()))
        .collect();
    assert_eq!(
        first,
        [(1, "First made-up verse."), (2, "Second made-up verse.")],
        "no heading, footnote or extra spaces"
    );
    let john = &bible.books[1].chapters[0];
    assert_eq!((john.number, john.verses[0].number), (3, 16));
}

#[test]
fn something_without_verses_is_damaged() {
    let empty = br#"{"translation":{"id":"X","name":"X"},"books":[]}"#;
    assert!(convert(empty).is_err());
    assert!(convert(b"<html>Not found</html>").is_err());
}
