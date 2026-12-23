use crate::reference::VerseAt;
use crate::search::WordIndex;
use crate::test_support::sample_bible;

fn genesis(verse: usize) -> VerseAt {
    VerseAt {
        book: 0,
        chapter: 0,
        verse,
    }
}

#[test]
fn verses_with_the_words_together_come_before_the_rest() {
    let index = WordIndex::new(&sample_bible());
    assert_eq!(
        index.search("the room was warm", 10),
        vec![genesis(1), genesis(2)]
    );
}

#[test]
fn case_and_punctuation_do_not_matter_but_whole_words_do() {
    let index = WordIndex::new(&sample_bible());
    assert_eq!(
        index.search("BRIGHT, warm", 10),
        vec![genesis(1), genesis(2)]
    );
    assert_eq!(index.search("hill's", 10).len(), 1);
    assert!(index.search("brig", 10).is_empty());
}

#[test]
fn no_more_than_the_limit_are_found() {
    let index = WordIndex::new(&sample_bible());
    assert_eq!(index.search("the", 2).len(), 2);
    assert!(index.search("  ,  ", 10).is_empty());
}
